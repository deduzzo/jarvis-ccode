use super::server_prova::Server;
use super::*;
use std::fs;

// Il simulatore accetta solo il servizio previsto e la scrittura da stdin.
fn simulatore(base: &Path) -> PathBuf {
    let security = base.join("security");
    fs::write(
        &security,
        r#"#!/bin/sh
cd "${0%/*}" || exit 1
if [ "$#" = 6 ] && [ "$1" = find-generic-password ] && [ "$2" = -a ] &&
   [ "$3" = "$(/usr/bin/id -un)" ] && [ "$4" = -s ] &&
   [ "$5" = "Claude Code-credentials" ] && [ "$6" = -w ]; then
    if [ -f conflitto ]; then
        # Simula un logout al controllo successivo alle due chiamate al profilo.
        echo x >> letture
        if [ "$(/usr/bin/wc -l < letture)" -eq 3 ]; then echo '{}' > voce; fi
    fi
    exec /bin/cat voce
fi
[ "$#" = 1 ] && [ "$1" = -i ] || exit 1
echo x >> scritture
IFS= read -r riga || exit 1
prefisso="add-generic-password -U -a \"$(/usr/bin/id -un)\" -s \"Claude Code-credentials\" -X "
dati=${riga#"$prefisso"}
[ "$riga" != "$dati" ] && [ -n "$dati" ] || exit 1
printf '%s' "$dati" | /usr/bin/xxd -r -p > voce
"#,
    )
    .unwrap();
    sistema::file::eseguibile(&security).unwrap();
    security
}

const ACCOUNT: &str = "d690c582-757e-4282-9280-930ce1ba88ab";
const ORGANIZZAZIONE: &str = "2215fb0b-f886-4bfc-a0a1-0dfc27300b2c";

fn voce() -> Value {
    json!({
        "claudeAiOauth": {
            "accessToken": format!("sk-ant-prova1-{}", "a".repeat(32)),
            "refreshToken": format!("sk-ant-prova2-{}", "b".repeat(32)),
            "expiresAt": (adesso() + 120) * 1000,
            "scopes": ["user:inference", "user:profile"],
            "subscriptionType": "max",
            "futuro": "riservato"
        },
        "mcpOAuth": {"altro": "privato"}
    })
}

fn rinnovo() -> Value {
    json!({
        "access_token": format!("sk-ant-prova1-{}", "c".repeat(32)),
        "refresh_token": format!("sk-ant-prova2-{}", "d".repeat(32)),
        "token_type": "Bearer", "expires_in": 3600,
        "scopes": [], "subscriptionType": "altro", "mcpOAuth": {}
    })
}

fn profilo() -> (u16, String) {
    (200, json!({"account":{"uuid":ACCOUNT},"organization":{"uuid":ORGANIZZAZIONE}}).to_string())
}

fn prepara(base: &Path, originale: &Value) -> Login {
    let security = simulatore(base);
    fs::write(base.join("voce"), originale.to_string()).unwrap();
    Login::apri(base, &security).unwrap().unwrap()
}

fn prova(login: &mut Login, server: &Server) -> Esito<()> {
    let (_fine, stop) = mpsc::channel();
    login.rinnova(&oauth::Servizio { base: server.url("") }, &stop)
}

fn leggi_json(file: &Path) -> Value {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

#[test]
fn rinnovo_del_custode_con_doppio_profilo_e_soli_campi_del_token() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let mut attesa = voce();
    let login = prepara(&base, &attesa);
    let originale = &attesa["claudeAiOauth"];
    let mut privata = originale.clone();
    privata.as_object_mut().unwrap().remove("refreshToken");
    privata.as_object_mut().unwrap().remove("futuro");
    assert!(leggi_json(&login.file) == json!({"claudeAiOauth": privata}));
    assert_eq!(sistema::file::bit(&login.file), 0o600);

    let nuovo = rinnovo();
    let server = Server::avvia(vec![profilo(), (200, nuovo.to_string()), profilo()]);
    let inizio = adesso();
    let accesso = login.avvia(oauth::Servizio { base: server.url("") }).unwrap();
    let limite = std::time::Instant::now() + Duration::from_secs(10);
    while leggi_json(&accesso.file)["claudeAiOauth"]["accessToken"] != nuovo["access_token"] {
        assert!(std::time::Instant::now() < limite, "la copia non è stata aggiornata");
        thread::sleep(Duration::from_millis(10));
    }
    let file = accesso.file.clone();
    drop(accesso);
    let richieste = server.richieste();
    assert_eq!(richieste.len(), 3);
    for (i, token) in [(0, &originale["accessToken"]), (2, &nuovo["access_token"])] {
        let r = &richieste[i];
        assert_eq!(r.metodo, "GET");
        assert!(r.percorso == "/api/oauth/profile" && r.corpo.is_empty());
        assert!(r.autorizzazione == Some(format!("Bearer {}", token.as_str().unwrap())));
    }
    let richiesta = &richieste[1];
    assert!(richiesta.metodo == "POST" && richiesta.percorso == "/v1/oauth/token");
    assert!(richiesta.autorizzazione.is_none());
    let corpo: Value = serde_json::from_str(&richiesta.corpo).unwrap();
    assert!(corpo["grant_type"] == "refresh_token" && corpo["refresh_token"] == originale["refreshToken"]);
    assert!(corpo["client_id"].is_string() && corpo.as_object().unwrap().len() == 3);

    let salvata = leggi_json(&base.join("voce"));
    let scadenza = salvata["claudeAiOauth"]["expiresAt"].as_u64().unwrap();
    assert!(((inizio + 3600) * 1000..=(adesso() + 3600) * 1000).contains(&scadenza));
    attesa["claudeAiOauth"]["accessToken"] = nuovo["access_token"].clone();
    attesa["claudeAiOauth"]["refreshToken"] = nuovo["refresh_token"].clone();
    attesa["claudeAiOauth"]["expiresAt"] = scadenza.into();
    assert!(salvata == attesa);
    assert!(fs::read(&file).unwrap() == copia(&attesa));
    assert_eq!(sistema::file::bit(&file), 0o600);
    assert!(!file.with_extension("json.nuovo").exists());
    assert_eq!(fs::read_to_string(base.join("scritture")).unwrap().lines().count(), 1);
}

fn rifiuta(risposte: Vec<(u16, String)>) {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let originale = voce();
    let mut login = prepara(&base, &originale);
    let numero = risposte.len();
    let server = Server::avvia(risposte);
    assert!(prova(&mut login, &server).is_err());
    assert_eq!(server.richieste().len(), numero);
    assert!(!base.join("scritture").exists());
    assert!(leggi_json(&base.join("voce")) == originale);
    assert!(fs::read(login.file).unwrap() == copia(&originale));
}

#[test]
fn entrambi_i_profili_devono_confermare_account_e_organizzazione() {
    for risposta in [
        (401, profilo().1),
        (302, profilo().1),
        (500, String::new()),
        (200, "{".into()),
        (200, "x".repeat(LIMITE as usize + 1)),
        (200, json!({"account":{"uuid":ACCOUNT}}).to_string()),
        (200, json!({"organization":{"uuid":ORGANIZZAZIONE}}).to_string()),
        (200, json!({"account":{"uuid":""},"organization":{"uuid":ORGANIZZAZIONE}}).to_string()),
        (200, json!({"account":{"uuid":ACCOUNT},"organization":{"uuid":uuid::Uuid::nil()}}).to_string()),
    ] {
        rifiuta(vec![risposta.clone()]);
        rifiuta(vec![profilo(), (200, rinnovo().to_string()), risposta]);
    }
    for (account, org) in [(ORGANIZZAZIONE, ORGANIZZAZIONE), (ACCOUNT, ACCOUNT)] {
        let diverso = json!({"account":{"uuid":account}, "organization":{"uuid":org}});
        rifiuta(vec![profilo(), (200, rinnovo().to_string()), (200, diverso.to_string())]);
    }
}

#[test]
fn nessun_reinvio_o_scrittura_per_token_o_durate_non_validi() {
    for stato in [307, 400, 503] {
        rifiuta(vec![profilo(), (stato, rinnovo().to_string())]);
    }
    for (campo, valore) in [
        ("access_token", json!("")),
        ("refresh_token", Value::Null),
        ("access_token", voce()["claudeAiOauth"]["accessToken"].clone()),
        ("refresh_token", rinnovo()["access_token"].clone()),
        ("token_type", json!("altro")),
        ("expires_in", json!(-1)),
        ("expires_in", json!(599)),
        ("expires_in", json!(86401)),
        ("expires_in", json!(u64::MAX)),
        ("expires_in", json!("3600")),
    ] {
        let mut risposta = rinnovo();
        risposta[campo] = valore;
        rifiuta(vec![profilo(), (200, risposta.to_string())]);
    }
}

#[test]
fn non_importa_mai_token_dalla_sessione_neppure_alla_chiusura() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let mut originale = voce();
    originale["claudeAiOauth"]["expiresAt"] = ((adesso() + 3600) * 1000).into();
    let mut login = prepara(&base, &originale);
    let server = Server::avvia(vec![]);
    let mut falsa = leggi_json(&login.file);
    falsa["claudeAiOauth"]["accessToken"] = rinnovo()["access_token"].clone();
    falsa["claudeAiOauth"]["refreshToken"] = rinnovo()["refresh_token"].clone();
    falsa["claudeAiOauth"]["expiresAt"] = ((adesso() + 7200) * 1000).into();
    fs::write(&login.file, falsa.to_string()).unwrap();
    assert!(prova(&mut login, &server).is_err());
    fs::remove_file(&login.file).unwrap();
    std::os::unix::fs::symlink(base.join("voce"), &login.file).unwrap();
    assert!(prova(&mut login, &server).is_err());
    drop(login.avvia(oauth::Servizio { base: server.url("") }).unwrap());
    assert!(server.richieste().is_empty());
    assert!(!base.join("scritture").exists());
    assert!(leggi_json(&base.join("voce")) == originale);
}

#[test]
fn non_sovrascrive_un_logout_prima_o_durante_il_rinnovo() {
    for durante in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let mut login = prepara(&base, &voce());
        if durante {
            fs::write(base.join("conflitto"), "").unwrap();
        } else {
            fs::write(base.join("voce"), "{}").unwrap();
        }
        let server = Server::avvia(vec![profilo(), (200, rinnovo().to_string()), profilo()]);
        assert!(prova(&mut login, &server).is_err());
        assert_eq!(server.richieste().len(), if durante { 3 } else { 0 });
        assert!(!base.join("scritture").exists());
        assert!(leggi_json(&base.join("voce")) == json!({}));
    }
}

#[test]
fn voce_assente_malformata_o_troppo_lunga() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let security = simulatore(&base);
    assert!(Accesso::prepara(&base, &security).unwrap().is_none());
    for testo in ["{", "{}", r#"{"claudeAiOauth":{}}"#] {
        fs::write(base.join("voce"), testo).unwrap();
        assert!(Accesso::prepara(&base, &security).unwrap().is_none());
    }
    assert!(!base.join(".credentials.json").exists());
    let mut grande = voce();
    grande["mcpOAuth"]["altro"] = "x".repeat(4096).into();
    let mut login = prepara(&base, &grande);
    let server = Server::avvia(vec![]);
    assert!(prova(&mut login, &server).is_err());
    assert!(server.richieste().is_empty());
    assert!(leggi_json(&base.join("voce")) == grande);
    assert!(!base.join("scritture").exists());
}

#[test]
fn due_sessioni_non_ripetono_il_rinnovo_anche_in_caso_di_esito_incerto() {
    for successo in [true, false] {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let originale = voce();
        let mut prima = prepara(&base, &originale);
        let altra = base.join("altra");
        fs::create_dir(&altra).unwrap();
        let mut seconda = Login::apri(&altra, &base.join("security")).unwrap().unwrap();
        let esito = if successo { profilo() } else { (401, String::new()) };
        let server = Server::avvia(vec![profilo(), (200, rinnovo().to_string()), esito]);
        assert_eq!(prova(&mut prima, &server).is_ok(), successo);
        assert_eq!(prova(&mut seconda, &server).is_ok(), successo);
        assert_eq!(server.richieste().len(), 3);
        assert!(fs::read(prima.file).unwrap() == fs::read(seconda.file).unwrap());
        if successo {
            assert_eq!(fs::read_to_string(base.join("scritture")).unwrap().lines().count(), 1);
        } else {
            assert!(!base.join("scritture").exists());
            assert!(leggi_json(&base.join("voce")) == originale);
        }
    }
}

#[test]
fn il_diario_segnala_il_rifiuto_senza_contenuti_del_server_o_credenziali() {
    // Il diario è globale al processo. Isolalo anche dagli altri test in corso.
    const FIGLIO: &str = "REGIA_PROVA_DIARIO_RINNOVO";
    let d = tempfile::tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    if std::env::var_os(FIGLIO).is_none() {
        let nome = thread::current().name().unwrap().to_string();
        let esito =
            Command::new(std::env::current_exe().unwrap()).args(["--exact", &nome]).env(FIGLIO, "1").output().unwrap();
        assert!(esito.status.success() && String::from_utf8_lossy(&esito.stdout).contains("1 passed"));
        return;
    }
    protocollo::diario::avvia_in(&base, "prova", true);
    let login = prepara(&base, &voce());
    let server = Server::avvia(vec![profilo(), (200, rinnovo().to_string()), (401, voce().to_string())]);
    let accesso = login.avvia(oauth::Servizio { base: server.url("") }).unwrap();
    let limite = std::time::Instant::now() + Duration::from_secs(10);
    while !fs::read_to_string(base.join("prova.log")).unwrap_or_default().contains("WARN") {
        assert!(std::time::Instant::now() < limite, "il rinnovo non si è fermato");
        thread::sleep(Duration::from_millis(10));
    }
    // Continua a guardare il portachiavi, ma non ripete né un POST incerto né l'avviso.
    thread::sleep(Duration::from_millis(200));
    drop(accesso);
    let diario = fs::read_to_string(base.join("prova.log")).unwrap();
    assert!(diario.contains("WARN") && diario.contains("nuovo profilo non verificabile"));
    assert!(diario.matches("WARN").count() <= 2, "{diario}");
    assert!(!diario.contains("sk-ant-") && !diario.contains("riservato") && !diario.contains(ACCOUNT));
    assert!(!base.join("scritture").exists());
    assert_eq!(server.richieste().len(), 3);
}

fn aspetta_accesso(accesso: &Accesso, token: &Value) {
    let limite = std::time::Instant::now() + Duration::from_secs(10);
    while leggi_json(&accesso.file)["claudeAiOauth"]["accessToken"] != *token {
        assert!(std::time::Instant::now() < limite, "la copia non è stata aggiornata");
        thread::sleep(Duration::from_millis(10));
    }
}

/// Un `/login`, o il rinnovo fatto da un'altra sessione, arriva alla sessione già aperta: con la
/// copia scaduta resterebbe su «Please run /login» anche dopo un accesso riuscito.
#[test]
fn un_accesso_nuovo_nel_portachiavi_arriva_alla_sessione_aperta() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let mut vecchia = voce();
    vecchia["claudeAiOauth"]["expiresAt"] = ((adesso() - 60) * 1000).into();
    let login = prepara(&base, &vecchia);
    // Scaduta: il profilo non si verifica e il rinnovo non parte.
    let server = Server::avvia(vec![(401, String::new())]);
    let accesso = login.avvia(oauth::Servizio { base: server.url("") }).unwrap();
    thread::sleep(Duration::from_millis(200));
    // Un'uscita dall'account non tocca la copia e non ferma l'attesa.
    fs::write(base.join("voce"), "{}").unwrap();
    thread::sleep(Duration::from_millis(200));
    assert!(fs::read(&accesso.file).unwrap() == copia(&vecchia));
    let mut nuova = voce();
    nuova["claudeAiOauth"]["accessToken"] = rinnovo()["access_token"].clone();
    nuova["claudeAiOauth"]["refreshToken"] = rinnovo()["refresh_token"].clone();
    nuova["claudeAiOauth"]["expiresAt"] = ((adesso() + 3600) * 1000).into();
    fs::write(base.join("pronta"), nuova.to_string()).unwrap();
    fs::rename(base.join("pronta"), base.join("voce")).unwrap();
    aspetta_accesso(&accesso, &nuova["claudeAiOauth"]["accessToken"]);
    assert!(fs::read(&accesso.file).unwrap() == copia(&nuova), "mai il token di rinnovo");
    assert_eq!(sistema::file::bit(&accesso.file), 0o600);
    drop(accesso);
    assert!(!base.join("scritture").exists());
}

/// Al risveglio del Mac la rete può mancare: il rinnovo si ritenta, se non è mai partito.
#[test]
fn senza_rete_il_rinnovo_si_ritenta() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let login = prepara(&base, &voce());
    let nuovo = rinnovo();
    let server = Server::avvia(vec![(503, String::new()), profilo(), (200, nuovo.to_string()), profilo()]);
    let accesso = login.avvia(oauth::Servizio { base: server.url("") }).unwrap();
    aspetta_accesso(&accesso, &nuovo["access_token"]);
    drop(accesso);
    assert_eq!(server.richieste().len(), 4);
}

/// Il Mac si è addormentato prima del rinnovo e il token è scaduto: l'identità vista finché
/// valeva basta a rinnovarlo.
#[test]
fn un_token_scaduto_si_rinnova_se_l_identita_era_gia_nota() {
    for stesso in [true, false] {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let mut login = prepara(&base, &voce());
        let dopo = if stesso { profilo() } else { (200, json!({"account":{"uuid":ORGANIZZAZIONE},"organization":{"uuid":ORGANIZZAZIONE}}).to_string()) };
        let server = Server::avvia(vec![profilo(), (200, rinnovo().to_string()), dopo]);
        login.riconosci(&oauth::Servizio { base: server.url("") });
        assert_eq!(prova(&mut login, &server).is_ok(), stesso);
        assert_eq!(server.richieste().len(), 3, "l'identità si chiede una volta");
    }
}
