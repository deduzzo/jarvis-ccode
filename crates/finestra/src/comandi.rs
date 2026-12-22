//! I comandi nello schermo di una sessione che hanno bisogno di un terminale vero: chiedono una
//! password, un accesso o i tasti dell'utente, quindi non si possono lanciare con `!`.

use std::ops::Range;

use protocollo::Linea;

use crate::link::Link;

/// Quante colonne può lasciare vuote a destra un programma quando manda a capo.
const MARGINE: usize = 3;

/// Programmi che vogliono la tastiera, comunque si lancino.
const INTERATTIVI: [&str; 27] = [
    "ssh", "sftp", "telnet", "mosh", "ssh-copy-id", "ssh-keygen", "passwd", "chsh", "visudo", "doas", "htop", "btop", "vim", "vi", "nvim",
    "nano", "emacs", "tmux", "mysql", "psql", "redis-cli", "mongosh", "lazygit", "fzf", "gdb", "lldb", "ftp",
];
/// Come sopra, ma sono anche parole comuni: valgono solo dove si vede che è un comando.
const AMBIGUI: [&str; 7] = ["su", "less", "more", "man", "top", "screen", "login"];
/// Programmi con un accesso da fare a mano (`gh auth login`, `npm login`…).
const CON_ACCESSO: [&str; 34] = [
    "gcloud", "gh", "glab", "aws", "az", "docker", "podman", "npm", "pnpm", "yarn", "vercel", "firebase", "heroku", "fly", "flyctl",
    "wrangler", "netlify", "supabase", "railway", "claude", "codex", "doctl", "oc", "tsh", "vault", "hf", "huggingface-cli", "eas",
    "shopify", "stripe", "terraform", "pulumi", "tailscale", "databricks",
];

/// Le parti di un comando fra `&&`, `||`, `;` e `|`, fuori dagli apici. `None` se è incompleto.
fn parti(comando: &str) -> Option<Vec<String>> {
    let mut v = vec![String::new()];
    let mut apice = None;
    for c in comando.chars() {
        match apice {
            Some(a) if a == c => apice = None,
            None if matches!(c, '\'' | '"' | '`') => apice = Some(c),
            None if matches!(c, '&' | '|' | ';') => {
                v.push(String::new());
                continue;
            }
            _ => {}
        }
        v.last_mut()?.push(c);
    }
    let in_sospeso = comando.ends_with(['\\', '|', '&']) || comando.contains("<<") || comando.contains('…');
    (apice.is_none() && !in_sospeso).then_some(v)
}

/// Il comando ha bisogno di un terminale? `certo`: si vede da come è scritto che è un comando.
fn serve_un_terminale(comando: &str, certo: bool) -> bool {
    parti(comando).is_some_and(|p| p.iter().any(|p| parte_interattiva(p, certo)))
}

fn parte_interattiva(parte: &str, certo: bool) -> bool {
    let assegna = |p: &&str| p.split_once('=').is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    let p: Vec<&str> = parte.split_whitespace().skip_while(assegna).collect();
    let Some((&primo, resto)) = p.split_first() else { return false };
    let ha = |v: &[&str]| resto.iter().any(|a| v.contains(a));
    // `-it`, `-ti`, `-t`: una console dentro il contenitore.
    let console = || ha(&["--tty"]) || resto.iter().any(|a| a.strip_prefix('-').is_some_and(|a| a.contains('t') && a.chars().all(|c| "itd".contains(c))));
    match primo {
        "sudo" => !resto.is_empty() && !ha(&["-n", "--non-interactive"]),
        "git" => match resto.first() {
            Some(&"rebase" | &"clean") => ha(&["-i", "--interactive"]),
            Some(&"add") => ha(&["-i", "-p", "--interactive", "--patch"]),
            Some(&"checkout" | &"reset" | &"stash") => ha(&["-p", "--patch"]),
            _ => false,
        },
        "docker" | "podman" | "kubectl" if ha(&["run", "exec"]) => console(),
        "gcloud" if resto == ["init"] => true,
        "aws" if resto == ["configure"] => true,
        p if CON_ACCESSO.contains(&p) => resto.iter().take(3).any(|a| matches!(*a, "login" | "setup-token")),
        p if AMBIGUI.contains(&p) => certo,
        // Da solo, in mezzo a un testo, può essere il soggetto di una frase.
        p => INTERATTIVI.contains(&p) && (certo || !resto.is_empty()),
    }
}

/// Toglie spazi, pallini e segni del prompt attorno al comando. `true` se un segno dice che è
/// proprio un comando.
fn ripulisci(c: &[char], mut r: Range<usize>) -> (Range<usize>, bool) {
    let mut certo = false;
    let bordi = |r: &mut Range<usize>| {
        while r.start < r.end && c[r.start].is_whitespace() {
            r.start += 1;
        }
        while r.start < r.end && c[r.end - 1].is_whitespace() {
            r.end -= 1;
        }
    };
    bordi(&mut r);
    while r.len() > 2 && c[r.start + 1].is_whitespace() && matches!(c[r.start], '⏺' | '●' | '⎿' | '❯' | '>' | '-' | '•' | '$' | '%' | '!') {
        certo |= matches!(c[r.start], '$' | '%' | '!');
        r.start += 1;
        bordi(&mut r);
    }
    let bash = ['B', 'a', 's', 'h', '('];
    if c[r.clone()].starts_with(&bash) && c[r.end - 1] == ')' {
        certo = true;
        r = r.start + bash.len()..r.end - 1;
        bordi(&mut r);
    }
    (r, certo)
}

/// Il comando nei caratteri `r`, se ha bisogno di un terminale.
fn comando(c: &[char], r: Range<usize>, certo: bool) -> Option<(Range<usize>, String)> {
    let (r, segno) = ripulisci(c, r);
    let testo: String = c[r.clone()].iter().map(|c| if *c == '\u{a0}' { ' ' } else { *c }).collect();
    // Si scrive solo ciò che si legge: niente caratteri invisibili né comandi tagliati.
    let intero = crate::bersaglio::comando(&testo).as_deref() == Some(testo.as_str());
    (intero && serve_un_terminale(&testo, certo || segno)).then_some((r, testo))
}

/// Una riga senza segni attorno somiglia a una frase?
fn sembra_una_frase(testo: &str) -> bool {
    !testo.is_ascii() || testo.ends_with(['.', ':', ',', '?', '!', ')'])
}

/// I comandi da evidenziare nello schermo largo `cols` colonne. Uno che potrebbe continuare su
/// un'altra riga non si riconosce: scritto a metà farebbe tutt'altro.
pub fn trova(linee: &[Linea], cols: u16) -> Vec<Link> {
    let righe: Vec<Vec<char>> = linee.iter().map(|l| l.t.trim_end().chars().collect()).collect();
    let inizio = |r: usize| righe[r].iter().position(|c| !c.is_whitespace());
    // La riga `r` potrebbe continuare in quella dopo: la prima parola di quella non ci stava.
    let continua = |r: usize| {
        let Some(da) = (r + 1 < righe.len()).then(|| inizio(r + 1)).flatten() else { return false };
        let parola = righe[r + 1][da..].iter().take_while(|c| !c.is_whitespace()).count();
        !righe[r].is_empty() && (righe[r].len() + 1 + parola + MARGINE > cols as usize || righe[r].ends_with(&['\\']) || righe[r].ends_with(&['|']) || righe[r].ends_with(&['&']))
    };
    let mut trovati = Vec::new();
    for (r, c) in righe.iter().enumerate() {
        let Some(da) = inizio(r) else { continue };
        let mut metti = |t: Range<usize>, testo: String| {
            trovati.push(Link { indirizzo: testo, tratti: vec![(r as u16, t.start as u16..t.end as u16)], comando: true });
        };
        // Di quella sopra lo schermo non si sa niente.
        let segue = r == 0 || continua(r - 1);
        // La riga intera.
        if !continua(r) {
            let (_, segno) = ripulisci(c, 0..c.len());
            if let Some((t, testo)) = comando(c, 0..c.len(), false)
                && (segno || !segue && !sembra_una_frase(&testo))
            {
                metti(t, testo);
                continue;
            }
        }
        // Fra apici inversi.
        let apici: Vec<usize> = (0..c.len()).filter(|i| c[*i] == '`').collect();
        let mut presi: Vec<Range<usize>> = Vec::new();
        for p in apici.chunks_exact(2) {
            if let Some((t, testo)) = comando(c, p[0] + 1..p[1], true) {
                presi.push(p[0]..p[1] + 1);
                metti(t, testo);
            }
        }
        // Di un altro colore, come il codice nel testo di Claude Code.
        for s in &linee[r].s {
            let (a, b) = (s.da as usize, (s.a as usize).min(c.len()));
            let intere = a < b && a.checked_sub(1).is_none_or(|i| !c[i].is_alphanumeric()) && c.get(b).is_none_or(|c| !c.is_alphanumeric());
            // All'inizio della riga può essere la seconda metà, o la prima parola colorata.
            let dubbio = a <= da && (segue || b < c.len()) || b == c.len() && continua(r);
            if !intere || dubbio || presi.iter().any(|p| a < p.end && p.start < b) || !c[a..b].contains(&' ') {
                continue;
            }
            if let Some((t, testo)) = comando(c, a..b, true) {
                metti(t, testo);
            }
        }
    }
    trovati
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::Tratto;

    fn linee(t: &[&str]) -> Vec<Linea> {
        t.iter().map(|t| Linea { t: t.to_string(), ..Default::default() }).collect()
    }

    fn comandi(t: &[&str], cols: u16) -> Vec<String> {
        trova(&linee(t), cols).into_iter().map(|l| l.indirizzo).collect()
    }

    #[test]
    fn riconosce_chi_ha_bisogno_di_un_terminale() {
        for c in [
            "sudo softwareupdate -i -a",
            "gcloud auth login",
            "gh auth login --web",
            "npm login",
            "aws sso login --profile asp",
            "ssh utente@server",
            "FOO=1 sudo make install",
            "cd /tmp && sudo ./installa.sh",
            "git rebase -i HEAD~3",
            "docker exec -it web bash",
            "docker run --rm -ti alpine",
            "vim ~/.zshrc",
            "claude setup-token",
        ] {
            assert_eq!(comandi(&["Esegui:", "", &format!("  {c}"), "", "poi dimmi."], 100), [c], "blocco");
            assert_eq!(comandi(&[&format!("Lancia `{c}` e poi dimmi.")], 100), [c], "nel testo");
            assert_eq!(comandi(&[&format!("  $ {c}")], 100), [c], "col prompt");
            assert_eq!(comandi(&[&format!("  ! {c}")], 100), [c], "come lo suggerisce Claude");
            assert_eq!(comandi(&[&format!("⏺ Bash({c})")], 100), [c], "già provato da Claude");
        }
    }

    #[test]
    fn gli_altri_comandi_e_le_frasi_restano_testo() {
        for r in [
            "cargo test -p finestra",
            "git commit -m 'sudo make'",
            "docker exec web ls",
            "sudo -n true",
            "sudo",
            "echo ssh utente@server",
            "gh auth status",
        ] {
            assert_eq!(comandi(&[&format!("Lancia `{r}` ora")], 100), [""; 0], "{r}");
            assert_eq!(comandi(&[&format!("$ {r}")], 100), [""; 0], "{r}");
        }
        for r in [
            "su macOS funziona",
            "less is more",
            "man mano che procedi",
            "ssh è già configurato",
            "sudo chiede la password.",
            "il login non funziona",
            "top di gamma",
        ] {
            assert_eq!(comandi(&["", r, ""], 100), [""; 0], "{r}");
        }
        // Dentro un paragrafo, senza segni attorno, non si sa dove finisce.
        assert_eq!(comandi(&["", "Per aggiornare il sistema serve", "sudo softwareupdate con la", "password dell'utente"], 33), [""; 0]);
        // In cima allo schermo può essere la fine di qualcosa che non si vede.
        assert_eq!(comandi(&["sudo tee /etc/hosts", ""], 100), [""; 0]);
    }

    #[test]
    fn posizione_del_comando() {
        let l = trova(&linee(&["Lancia `gh auth login` ora"]), 100);
        assert_eq!(l, [Link { indirizzo: "gh auth login".into(), tratti: vec![(0, 8..21)], comando: true }]);
        let l = trova(&linee(&["  ! gh auth login  "]), 100);
        assert_eq!(l[0].tratti, [(0, 4..17)]);
    }

    /// Claude Code mostra il codice nel testo con un colore, senza apici.
    #[test]
    fn il_colore_delimita_il_comando() {
        let t = "Lancia gh auth login e poi dimmi.";
        let tratto = |da, a| Tratto { da, a, fg: 0xb1b9f9, bg: None, grassetto: false, tenue: false };
        let l = Linea { t: t.into(), s: vec![tratto(7, 20)], ..Default::default() };
        assert_eq!(trova(&[l], 100), [Link { indirizzo: "gh auth login".into(), tratti: vec![(0, 7..20)], comando: true }]);
        // Un colore che si ferma a metà parola non delimita niente.
        let l = Linea { t: t.into(), s: vec![tratto(7, 18)], ..Default::default() };
        assert_eq!(trova(&[l], 100), []);
    }

    /// Un comando scritto a metà può fare tutt'altro.
    #[test]
    fn un_comando_forse_spezzato_non_si_riconosce() {
        // Largo 30: «opt/vecchio» non ci stava.
        assert_eq!(comandi(&["", "  sudo rm -rf /var/log/app /", "  opt/vecchio", ""], 30), [""; 0]);
        assert_eq!(comandi(&["", "  sudo rm -rf \\", "    /opt/vecchio"], 100), [""; 0]);
        // Nemmeno la seconda metà.
        assert_eq!(comandi(&["", "  echo prova-lunga-lunga | ", "  sudo tee /etc/hosts", ""], 30), [""; 0]);
        // La riga dopo ci stava: sono due comandi.
        assert_eq!(comandi(&["", "  sudo ls", "  sudo pwd", ""], 30), ["sudo ls", "sudo pwd"]);
        // In un blocco di più comandi si evidenzia solo quello che ne ha bisogno.
        assert_eq!(comandi(&["", "  cd /tmp/x", "  sudo make install", ""], 60), ["sudo make install"]);
        // Apici aperti e mai chiusi.
        assert_eq!(comandi(&["usa `sudo rm -rf /"], 100), [""; 0]);
    }

    #[test]
    fn caratteri_invisibili() {
        assert_eq!(comandi(&["`sudo ls\u{202E} fdr-`"], 100), [""; 0]);
    }
}
