#!/usr/bin/env python3
"""Il lato Mac della prova completa: parla con un custode di prova (mai quello dell'utente).

Accende il telefono, chiede un QR e scrive l'indirizzo in OUT/url; quando il telefono chiede di
abbinarsi conferma il codice (come farebbe l'utente sulla finestra). All'apertura della sessione
scrive la trascrizione di Claude e chiede il permesso per l'ultimo comando come farebbe l'hook.
La risposta va in OUT/decisione. Quando compare OUT/sfondo (l'app è in sottofondo)
aspetta che il ponte veda il telefono scollegato e apre un secondo permesso, che arriva al
telefono come notifica; la risposta va in OUT/decisione2. Dopo il primo permesso la sessione
mostra un mockup (come `regia mcp`) con due varianti servite da un piccolo server su
127.0.0.1: il telefono le guarda attraverso il ponte e risponde; la risposta va in OUT/mockup.

uso: banco_mac.py DATI OUT CONVERSAZIONI
"""

import http.server
import json
import os
import re
import socket
import sys
import threading
import time

dati, out, conversazioni = sys.argv[1:]
COMANDO = "npm test"


def scrivi(nome, testo):
    with open(os.path.join(out, nome), "w") as f:
        f.write(testo)


def collega(porta):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.connect(os.path.join(dati, porta))
    if porta == "custode.sock":
        with open(os.path.join(dati, "comandi.chiave"), "rb") as chiave:
            s.sendall(chiave.read())
    return s, s.makefile("r", encoding="utf-8")


def manda(s, r):
    s.sendall((json.dumps(r) + "\n").encode())


def segreto_di(id_):
    # Il comando di prova scrive «id segreto» in OUT/segreti all'avvio della sessione.
    p = os.path.join(out, "segreti")
    for _ in range(100):
        if os.path.exists(p):
            for riga in open(p):
                a = riga.split()
                if len(a) == 2 and a[0] == str(id_):
                    return a[1]
        time.sleep(0.1)
    raise SystemExit(f"segreto della sessione {id_} mai arrivato")


def trascrizione(info):
    """Un file per UUID nella cartella del progetto, come in ~/.claude/projects."""
    progetto = os.path.join(conversazioni, re.sub(r"[^a-zA-Z0-9]", "-", info["cartella"]))
    os.makedirs(progetto, exist_ok=True)
    risposta = f"**Controlli sulla home**\n- Titolo della pagina\n- Menu su telefono\n```sh\n{COMANDO}\n```"
    righe = [
        ("user", "Prepariamo il sito per il lancio."),
        ("assistant", [{"type": "text", "text": "Partiamo dalla home.\nPoi controlliamo il modulo di contatto."}]),
        ("user", "Come verifico la home?"),
        ("assistant", [
            {"type": "tool_use", "id": "lettura", "name": "Read", "input": {"file_path": "jarvis-demo/package.json"}},
        ]),
        ("user", [
            {"type": "tool_result", "tool_use_id": "lettura", "content": '"dev": "vite",\n"test": "vitest run"'},
        ]),
        ("assistant", [
            {"type": "text", "text": risposta},
            {"type": "tool_use", "id": "test", "name": "Bash", "input": {"command": COMANDO}},
        ]),
    ]
    with open(os.path.join(progetto, info["uuid"] + ".jsonl"), "w", encoding="utf-8") as f:
        for ruolo, contenuto in righe:
            messaggio = {"role": ruolo, "content": contenuto}
            print(json.dumps({"type": ruolo, "message": messaggio}, ensure_ascii=False), file=f)


def permesso(id_, comando=COMANDO, file="decisione"):
    s, f = collega("segnali.sock")
    evento = {
        "hook_event_name": "PermissionRequest",
        "tool_name": "Bash",
        "tool_input": {"command": comando},
    }
    manda(s, {"op": "attendi", "id": id_, "segreto": segreto_di(id_), "evento": evento})
    for riga in f:
        e = json.loads(riga)
        if e.get("ev") == "decisione":
            scrivi(file, json.dumps(e.get("esito")))
            print("banco: decisione", e.get("esito"), flush=True)
            if file == "decisione":
                threading.Thread(target=mockup, args=(id_,), daemon=True).start()
            return
        if e.get("ev") == "errore":
            scrivi(file, "errore: " + e.get("messaggio", ""))
            return


PAGINE = {
    "/": "<h1 style='color:#3ee8ff'>Variante scura</h1><p>Servita dal Mac attraverso il ponte.</p>",
    "/chiara.html": "<h1 style='color:#a66bff'>Variante chiara</h1><p>Seconda variante.</p>",
}


class Pagine(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        corpo = PAGINE.get(self.path.split("?")[0])
        if corpo is None:
            self.send_response(404)
            self.end_headers()
            return
        html = ("<!doctype html><meta name=viewport content='width=device-width'>"
                "<body style='background:#0a0d14;color:#eee;font-family:sans-serif;padding:24px'>"
                + corpo).encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(html)))
        self.end_headers()
        self.wfile.write(html)

    def log_message(self, *a):
        pass


def mockup(id_):
    """La sessione mostra un mockup: due varianti su un server locale, come un `vite` qualsiasi."""
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Pagine)
    porta = srv.server_address[1]
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    s, f = collega("segnali.sock")
    varianti = [
        {"nome": "Scura", "url": f"http://localhost:{porta}/"},
        {"nome": "Chiara", "url": f"http://localhost:{porta}/chiara.html"},
    ]
    manda(s, {"op": "mockup", "id": id_, "segreto": segreto_di(id_), "varianti": varianti, "domanda": "Quale home per il sito?"})
    print("banco: mockup aperto sulla porta", porta, flush=True)
    for riga in f:
        e = json.loads(riga)
        if e.get("ev") in ("risposta_mockup", "errore"):
            scrivi("mockup", riga)
            print("banco: risposta al mockup", riga.strip(), flush=True)
            return


def notifica():
    """L'app è in sottofondo: appena il ponte la vede scollegata, un permesso da notificare."""
    while not os.path.exists(os.path.join(out, "sfondo")):
        time.sleep(0.3)
    s, f = collega("custode.sock")
    manda(s, {"op": "iscriviti"})
    manda(s, {"op": "dispositivi"})
    # L'elenco arriva a ogni collegamento e scollegamento di un telefono.
    for riga in f:
        e = json.loads(riga)
        if e.get("ev") != "dispositivi":
            continue
        elenco = e.get("dispositivi") or []
        if elenco and not any(d.get("collegato") for d in elenco):
            break
    s.close()
    print("banco: telefono scollegato, apro il permesso da notificare", flush=True)
    permesso(ultima[0], "rm -rf build-di-prova", "decisione2")


s, f = collega("custode.sock")
manda(s, {"op": "iscriviti"})
manda(s, {"op": "telefono", "attivo": True, "relay": ""})
qr_chiesto = False
ultima = [None]
threading.Thread(target=notifica, daemon=True).start()
for riga in f:
    e = json.loads(riga)
    ev = e.get("ev")
    if ev == "stato_telefono":
        if e.get("errore"):
            print("banco: errore del ponte:", e["errore"], flush=True)
        if e.get("acceso") and not qr_chiesto:
            qr_chiesto = True
            manda(s, {"op": "abbina"})
    elif ev == "qr_abbinamento":
        scrivi("url", e["url"])
        print("banco: QR pronto", flush=True)
    elif ev == "da_confermare":
        print(f"banco: {e['nome']} chiede di abbinarsi, codice {e['codice']}", flush=True)
        scrivi("codice", e["codice"])
        n = e["abbinamento"]

        # Il tempo di fotografare il codice sul telefono, poi «Sì» come dalla finestra.
        def conferma(n=n):
            time.sleep(6)
            manda(s, {"op": "conferma_abbinamento", "abbinamento": n, "si": True})

        threading.Thread(target=conferma, daemon=True).start()
    elif ev == "abbinamento_chiuso":
        print("banco: abbinamento", e.get("esito"), flush=True)
    elif ev == "aperta":
        id_ = e["info"]["id"]
        print("banco: sessione aperta", id_, e["info"]["nome"], flush=True)
        ultima[0] = id_
        trascrizione(e["info"])
        threading.Thread(target=permesso, args=(id_,), daemon=True).start()
