#!/usr/bin/env python3
"""Il lato Mac della prova completa: parla con un custode di prova (mai quello dell'utente).

Accende il telefono, chiede un QR e scrive l'indirizzo in OUT/url; quando il telefono chiede di
abbinarsi conferma il codice (come farebbe l'utente sulla finestra); quando nel terminale di una
sessione compare «ciao» apre un permesso di prova come farebbe l'hook di Claude e scrive in
OUT/decisione la risposta data dal telefono. Quando compare OUT/sfondo (l'app è in sottofondo)
aspetta che il ponte veda il telefono scollegato e apre un secondo permesso, che arriva al
telefono come notifica; la risposta va in OUT/decisione2.

uso: banco_mac.py DATI OUT
"""

import json
import os
import socket
import sys
import threading
import time

dati, out = sys.argv[1], sys.argv[2]


def scrivi(nome, testo):
    with open(os.path.join(out, nome), "w") as f:
        f.write(testo)


def collega(porta):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.connect(os.path.join(dati, porta))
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


def permesso(id_, comando="touch prova-dal-telefono.txt", file="decisione"):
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
            return
        if e.get("ev") == "errore":
            scrivi(file, "errore: " + e.get("messaggio", ""))
            return


def notifica():
    """L'app è in sottofondo: appena il ponte la vede scollegata, un permesso da notificare."""
    while not os.path.exists(os.path.join(out, "sfondo")):
        time.sleep(0.3)
    s, f = collega("custode.sock")
    for _ in range(120):
        manda(s, {"op": "dispositivi"})
        e = {}
        for riga in f:
            e = json.loads(riga)
            if e.get("ev") == "dispositivi":
                break
        elenco = e.get("dispositivi") or []
        if elenco and not any(d.get("collegato") for d in elenco):
            break
        time.sleep(0.5)
    else:
        print("banco: il telefono risulta ancora collegato", flush=True)
    s.close()
    print("banco: telefono scollegato, apro il permesso da notificare", flush=True)
    permesso(ultima[0], "rm -rf build-di-prova", "decisione2")


s, f = collega("custode.sock")
manda(s, {"op": "iscriviti"})
manda(s, {"op": "telefono", "attivo": True, "relay": ""})
qr_chiesto = False
permesso_aperto = set()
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
        manda(s, {"op": "schermo", "id": id_})
    elif ev == "righe":
        id_ = e["id"]
        testo = [l[1]["t"] for l in e.get("linee", [])]
        # «ciao» come uscita di echo: una riga che è solo «ciao».
        if id_ not in permesso_aperto and any(t.strip() == "ciao" for t in testo):
            permesso_aperto.add(id_)
            print("banco: «ciao» nel terminale, apro un permesso", flush=True)
            threading.Thread(target=permesso, args=(id_,), daemon=True).start()
