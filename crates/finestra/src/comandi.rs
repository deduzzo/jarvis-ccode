//! I comandi che un agente scrive nel suo schermo e che l'utente può avviare con un clic in un
//! terminale. Quelli che chiedono una password, un accesso o i tasti dell'utente si riconoscono
//! ovunque; gli altri solo dove l'agente li propone, non nell'output dei suoi strumenti.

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

/// Programmi che si lanciano da una shell e non sono parole comuni.
const PROGRAMMI: &[&str] = &[
    "cargo", "rustc", "rustup", "npm", "npx", "pnpm", "yarn", "bun", "bunx", "deno", "tsx", "vite", "python", "python3", "pip", "pip3",
    "pipx", "uv", "uvx", "poetry", "pytest", "php", "composer", "phpunit", "artisan", "ruby", "bundle", "rails", "gem", "cmake", "ninja",
    "gradle", "./gradlew", "mvn", "java", "javac", "dotnet", "swiftc", "xcodebuild", "xcrun", "xcode-select", "pod", "flutter", "fvm", "adb",
    "git", "gh", "glab", "docker", "docker-compose", "podman", "kubectl", "helm", "terraform", "pulumi", "ansible", "ansible-playbook",
    "brew", "apt", "apt-get", "dnf", "pacman", "snap", "systemctl", "journalctl", "launchctl", "curl", "wget", "ssh", "scp", "sftp", "rsync",
    "cd", "ls", "cp", "mv", "rm", "mkdir", "rmdir", "chmod", "chown", "ln", "tar", "unzip", "grep", "rg", "sed", "awk", "jq", "lsof", "pkill",
    "killall", "ps", "du", "df", "dig", "nslookup", "sqlite3", "psql", "mysql", "mysqldump", "pg_dump", "redis-cli", "mongosh", "softwareupdate",
    "codesign", "spctl", "xattr", "plutil", "osascript", "bash", "zsh", "sh", "nvm", "pyenv", "rbenv", "asdf", "mise", "claude", "codex",
    "gcloud", "aws", "az", "firebase", "vercel", "netlify", "wrangler", "supabase", "heroku", "flyctl", "ollama", "ffmpeg", "sudo", "hf",
    "huggingface-cli", "tailscale", "pm2", "caddy", "nginx", "certbot", "openssl", "ssh-keygen", "ssh-copy-id", "rtk", "regia", "alembic",
];
/// Come sopra, ma sono anche parole di una frase: servono altri segni.
const COMUNI: &[&str] = &[
    "make", "go", "node", "swift", "dart", "just", "task", "rake", "open", "cat", "head", "tail", "find", "kill", "echo", "export", "source",
    "env", "time", "touch", "diff", "zip", "ping", "code", "goose", "security", "defaults", "say", "date", "which", "tee", "sort", "perl",
    "sleep", "watch", "less", "more", "man", "top", "screen", "history",
];
/// Una riga che le contiene, fuori dagli apici, è una frase.
const DI_FRASE: &[&str] = &[
    "il", "lo", "la", "gli", "le", "un", "una", "per", "che", "con", "di", "del", "della", "dei", "nel", "non", "sono", "ma", "poi", "the",
    "is", "are", "was", "to", "and", "of", "you", "your", "for", "with", "this", "that", "will", "can", "has", "not", "su", "al", "da",
];

/// Quanto si sa che è un comando, dal posto in cui sta.
#[derive(Clone, Copy, PartialEq)]
enum Segno {
    /// Fra apici inversi, di un altro colore o dopo `$`.
    Certo,
    /// Una riga intera; `sola` se sopra e sotto è vuoto.
    Riga { sola: bool },
    /// Più righe unite, senza altri segni.
    Unita,
}

/// Un comando qualunque che ha senso lanciare da una shell?
fn da_shell(comando: &str, segno: Segno) -> bool {
    let Some(p) = parti(comando) else { return false };
    let assegna = |p: &&str| p.split_once('=').is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    let parole: Vec<&str> = p[0].split_whitespace().skip_while(assegna).collect();
    let Some((&primo, resto)) = parole.split_first() else { return false };
    // `./rilascia.sh`, `~/bin/x a`: non `/login`, che è un comando dell'agente.
    let percorso = ["./", "../", "~/"].iter().any(|i| primo.starts_with(i)) || primo.starts_with('/') && primo.matches('/').count() > 1;
    let script = percorso && [".sh", ".py", ".command"].iter().any(|f| primo.ends_with(f));
    if script || percorso && !resto.is_empty() && segno == Segno::Certo {
        return true;
    }
    let comune = COMUNI.contains(&primo);
    if resto.is_empty() || !comune && !PROGRAMMI.contains(&primo) {
        return false;
    }
    if segno == Segno::Certo {
        return true;
    }
    let mut fuori = String::new();
    let mut apice = None;
    for c in comando.chars() {
        match apice {
            Some(a) if a == c => apice = None,
            None if matches!(c, '\'' | '"') => apice = Some(c),
            None => fuori.push(c),
            _ => {}
        }
    }
    if fuori.split_whitespace().any(|p| DI_FRASE.contains(&p.to_lowercase().as_str())) {
        return false;
    }
    let forte = p.len() > 1 || resto.iter().any(|a| a.starts_with(['-', '.', '~', '/', '"', '\'', '$']) && a.len() > 1 || a.contains('='));
    let debole = resto.iter().any(|a| a.contains(['/', '.', ':', '@']));
    match segno {
        Segno::Unita => forte,
        Segno::Riga { sola } if comune => forte || debole && resto.len() < 4 || sola && resto.len() == 1 && matches!(primo, "make" | "just" | "task" | "rake"),
        _ => forte || debole || resto.len() < 4,
    }
}

/// Il clic lo avvia subito? No se potrebbe venire dall'output di uno strumento (un file letto, una
/// pagina), se è stato ricomposto da più righe o ha un segnaposto da riempire:
/// allora si scrive soltanto e l'Invio resta all'utente.
pub fn si_avvia(l: &Link) -> bool {
    let segnaposto = l.indirizzo.split_whitespace().any(|p| p == "...") || l.indirizzo.split('<').skip(1).any(|p| {
        p.split_once('>').is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ')))
    });
    l.proposto && l.tratti.len() == 1 && !segnaposto
}

/// Toglie il commento in coda: nella riga di una shell interattiva diventerebbe argomenti.
fn senza_commento(c: &[char], r: Range<usize>) -> Range<usize> {
    let mut apice = None;
    for i in r.clone() {
        match apice {
            Some(a) if a == c[i] => apice = None,
            None if matches!(c[i], '\'' | '"' | '`') => apice = Some(c[i]),
            None if c[i] == '#' && i > r.start && c[i - 1] == ' ' => {
                let fine = (r.start..i).rev().find(|j| c[*j] != ' ').map_or(r.start, |j| j + 1);
                return r.start..fine;
            }
            _ => {}
        }
    }
    r
}

/// Unisce due righe mandate a capo fra due parole. `None` se non è certo che lì ci fosse uno
/// spazio: `/` e `opt` uniti male farebbero tutt'altro.
fn unisci(sopra: &str, sotto: &str, cols: usize) -> Option<String> {
    if let Some(s) = sopra.strip_suffix('\\') {
        return Some(format!("{} {sotto}", s.trim_end()));
    }
    let (prima, dopo) = (sopra.split_whitespace().last()?, sotto.split_whitespace().next()?);
    let operatore = matches!(prima, "|" | "&&" | "||");
    let intera = prima.ends_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '"' | '\''));
    // Una parola sola, se ci stava in una riga, sarebbe andata a capo intera.
    let due = prima.chars().count() + dopo.chars().count() + MARGINE + 4 < cols;
    (operatore || intera && due).then(|| format!("{sopra} {sotto}"))
}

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
/// Con `proposto` valgono anche i comandi comuni.
fn comando(c: &[char], r: Range<usize>, certo: bool, proposto: bool) -> Option<(Range<usize>, String)> {
    let (r, segno) = ripulisci(c, r);
    let r = senza_commento(c, r);
    let testo: String = c[r.clone()].iter().map(|c| if *c == '\u{a0}' { ' ' } else { *c }).collect();
    // Si scrive solo ciò che si legge: niente caratteri invisibili né comandi tagliati.
    let intero = crate::bersaglio::comando(&testo).as_deref() == Some(testo.as_str());
    let certo = certo || segno;
    (intero && (serve_un_terminale(&testo, certo) || proposto && certo && da_shell(&testo, Segno::Certo))).then_some((r, testo))
}

/// Una riga senza segni attorno somiglia a una frase?
fn sembra_una_frase(testo: &str) -> bool {
    // `docker build .` e `go build ./...` finiscono con un percorso, non con un punto.
    let percorso = testo.split_whitespace().last().is_some_and(|p| p == "." || p == ".." || p.starts_with("./"));
    !testo.is_ascii() || !percorso && testo.ends_with(['.', ':', ',', '?', '!', ')'])
}

/// Le righe in cui un agente può proporre un comando: non l'output dei suoi strumenti, quelli che
/// ha già eseguito (`Bash(…)`) né ciò che ha scritto l'utente. Il secondo elenco dice dove è certo:
/// le righe rientrate in cima possono essere output il cui segno è già scorso via.
fn proposte(righe: &[Vec<char>]) -> (Vec<bool>, Vec<bool>) {
    let (mut uscita, mut noto) = (false, false);
    righe.iter().map(|c| {
        let Some(da) = c.iter().position(|c| !c.is_whitespace()) else { return (false, false) };
        noto |= da < 4 || c[da] == '⎿' || c[da] == '└';
        match c[da] {
            // Claude Code e Codex.
            '⎿' | '└' => uscita = true,
            // L'output resta rientrato sotto il suo segno: un `>` o un `●` più a destra ne fa parte.
            _ if da < 4 => uscita = false,
            _ => {}
        }
        let testo: String = c[da..].iter().skip_while(|c| matches!(c, '⏺' | '●' | ' ')).take(5).collect();
        let si = !uscita && !matches!(c[da], '❯' | '>') && testo != "Bash(";
        (si, si && noto)
    }).unzip()
}

/// I comandi da evidenziare nello schermo largo `cols` colonne. Uno che continua su un'altra riga
/// si riconosce solo se si sa ricomporre: scritto a metà farebbe tutt'altro.
pub fn trova(linee: &[Linea], cols: u16) -> Vec<Link> {
    let righe: Vec<Vec<char>> = linee.iter().map(|l| l.t.trim_end().chars().collect()).collect();
    let inizio = |r: usize| righe[r].iter().position(|c| !c.is_whitespace());
    // La riga `r` potrebbe continuare in quella dopo: la prima parola di quella non ci stava.
    let continua = |r: usize| {
        let Some(da) = (r + 1 < righe.len()).then(|| inizio(r + 1)).flatten() else { return false };
        let parola = righe[r + 1][da..].iter().take_while(|c| !c.is_whitespace()).count();
        !righe[r].is_empty() && (righe[r].len() + 1 + parola + MARGINE > cols as usize || righe[r].ends_with(&['\\']) || righe[r].ends_with(&['|']) || righe[r].ends_with(&['&']))
    };
    let (proposte, certe) = proposte(&righe);
    let testo_di = |r: usize, t: Range<usize>| righe[r][t].iter().map(|c| if *c == '\u{a0}' { ' ' } else { *c }).collect::<String>();
    let intero = |t: &str| crate::bersaglio::comando(t).as_deref() == Some(t) && !t.contains(" #");
    let mut trovati = Vec::new();
    let mut fino = 0;
    for (r, c) in righe.iter().enumerate() {
        // Già parte di un comando ricomposto.
        if r < fino {
            continue;
        }
        let Some(da) = inizio(r) else { continue };
        let proposto = proposte[r];
        let uno = |t: Range<usize>, testo: String| Link { indirizzo: testo, tratti: vec![(r as u16, t.start as u16..t.end as u16)], comando: true, proposto: certe[r] };
        // Di quella sopra lo schermo non si sa niente.
        let segue = r == 0 || continua(r - 1);
        // La riga intera.
        if !continua(r) {
            let (_, segno) = ripulisci(c, 0..c.len());
            if let Some((t, testo)) = comando(c, 0..c.len(), false, proposto)
                && (segno || !segue && !sembra_una_frase(&testo))
            {
                trovati.push(uno(t, testo));
                continue;
            }
            let t = senza_commento(c, ripulisci(c, 0..c.len()).0);
            let testo = testo_di(r, t.clone());
            let vuota = |r: Option<usize>| r.is_none_or(|r| righe.get(r).is_none_or(|c| c.is_empty()));
            let sola = r > 0 && vuota(Some(r - 1)) && vuota(Some(r + 1));
            if proposto && !segue && intero(&testo) && !sembra_una_frase(&testo) && da_shell(&testo, Segno::Riga { sola }) {
                trovati.push(uno(t, testo));
                continue;
            }
        } else if proposto {
            let (t, segno) = ripulisci(c, 0..c.len());
            let mut unito = Some(testo_di(r, t.clone()));
            let mut tratti = vec![(r as u16, t.start as u16..t.end as u16)];
            let mut k = r;
            while continua(k) && let Some(sopra) = unito.take() {
                k += 1;
                let (a, b) = (inizio(k).unwrap_or_default(), righe[k].len());
                tratti.push((k as u16, a as u16..b as u16));
                unito = unisci(&sopra, &testo_di(k, a..b), cols as usize);
            }
            if let Some(testo) = unito
                && (segno || !segue && !sembra_una_frase(&testo))
                && intero(&testo)
                && (da_shell(&testo, if segno { Segno::Certo } else { Segno::Unita }))
            {
                trovati.push(Link { indirizzo: testo, tratti, comando: true, proposto: certe[r] });
                fino = k + 1;
                continue;
            }
        }
        // Fra apici inversi.
        let apici: Vec<usize> = (0..c.len()).filter(|i| c[*i] == '`').collect();
        let mut presi: Vec<Range<usize>> = Vec::new();
        for p in apici.chunks_exact(2) {
            if let Some((t, testo)) = comando(c, p[0] + 1..p[1], true, proposto) {
                presi.push(p[0]..p[1] + 1);
                trovati.push(uno(t, testo));
            }
        }
        // Aperto qui e chiuso nella riga dopo: fra apici inversi, o dello stesso colore.
        if proposto && continua(r) {
            let apice = (apici.len() % 2 == 1).then(|| apici[apici.len() - 1]);
            let sotto = &righe[r + 1];
            let capo = inizio(r + 1).unwrap_or_default();
            let pezzi = apice.and_then(|a| Some((a + 1..c.len(), capo..sotto.iter().position(|c| *c == '`')?))).or_else(|| {
                let s = linee[r].s.iter().find(|s| s.a as usize >= c.len() && (s.da as usize) > da && (s.da as usize) < c.len())?;
                let t = linee[r + 1].s.iter().find(|t| t.da as usize <= capo && t.a as usize > capo && (t.fg, t.bg) == (s.fg, s.bg))?;
                Some((s.da as usize..c.len(), capo..(t.a as usize).min(sotto.len())))
            });
            if let Some((a, b)) = pezzi.filter(|(_, b)| !b.is_empty())
                && let Some(testo) = unisci(&testo_di(r, a.clone()), testo_di(r + 1, b.clone()).trim_end(), cols as usize)
                && intero(&testo)
                && (da_shell(&testo, Segno::Certo) || serve_un_terminale(&testo, true))
            {
                let tratti = [(r, &a), (r + 1, &b)].map(|(r, t)| (r as u16, t.start as u16..t.end as u16)).to_vec();
                trovati.push(Link { indirizzo: testo, tratti, comando: true, proposto: certe[r] });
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
            if let Some((t, testo)) = comando(c, a..b, true, proposto) {
                trovati.push(uno(t, testo));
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
            "sudo",
            "cargo",
            "src/main.rs e src/lib.rs",
            "/login adesso",
            "let x = 1",
            "Finestra::apri_link(id, l)",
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
            "make sure you run it",
            "go ahead and merge",
            "git commit messages should stay short",
            "docker compose usa il file docker-compose.yml",
            "open source",
            "npm is not installed",
        ] {
            assert_eq!(comandi(&["", r, ""], 100), [""; 0], "{r}");
        }
        // Dentro un paragrafo, senza segni attorno, non si sa dove finisce.
        assert_eq!(comandi(&["", "Per aggiornare il sistema serve", "sudo softwareupdate con la", "password dell'utente"], 33), [""; 0]);
        // In cima allo schermo può essere la fine di qualcosa che non si vede.
        assert_eq!(comandi(&["sudo tee /etc/hosts", ""], 100), [""; 0]);
    }

    /// Gli stessi comandi, dove l'agente li propone.
    #[test]
    fn riconosce_i_comandi_comuni_proposti() {
        for c in [
            "cargo test -p finestra",
            "git commit -m 'sudo make'",
            "docker exec web ls",
            "gh auth status",
            "npm run dev",
            "php yii migrate",
            "cd /tmp/x && ./rilascia.sh 0.5.27",
            "./crates/finestra/rilascia.sh 0.5.27",
            "make install",
            "docker build -t web .",
            "NODE_ENV=test npx vitest run",
            "curl -s http://localhost:3000/salute | jq .",
        ] {
            assert_eq!(comandi(&["Esegui:", "", &format!("  {c}"), "", "poi dimmi."], 100), [c], "blocco");
            assert_eq!(comandi(&[&format!("⏺ Lancia `{c}` e poi dimmi.")], 100), [c], "nel testo");
            assert_eq!(comandi(&[&format!("  $ {c}")], 100), [c], "col prompt");
        }
        // Il commento resta fuori.
        assert_eq!(comandi(&["", "  cargo test  # tutte le prove", ""], 100), ["cargo test"]);
    }

    /// Ciò che l'agente ha già eseguito, il suo output e il prompt dell'utente restano testo.
    #[test]
    fn nell_output_degli_strumenti_non_si_propone_niente() {
        for r in [
            &["⏺ Bash(cargo test -p finestra)"][..],
            &["⏺ Bash(ls)", "  ⎿  npm run build", "     git push origin main", "     $ cargo test"],
            &["• Ran ls", "  └ npm run build", "    git push origin main"],
            &["❯ cargo test -p finestra"],
        ] {
            assert_eq!(comandi(r, 100), [""; 0], "{r:?}");
        }
        assert_eq!(comandi(&["  ⎿  ok", "", "⏺ Ora:", "", "  cargo test -p finestra", ""], 100), ["cargo test -p finestra"], "finito l'output");
    }

    /// Ricomposto da più righe, o con un segnaposto, si scrive senza avviarlo.
    #[test]
    fn si_avvia_solo_un_comando_certo_e_completo() {
        let avvia = |t: &[&str], cols| trova(&linee(t), cols).iter().map(|l| (l.indirizzo.clone(), si_avvia(l))).collect::<Vec<_>>();
        assert_eq!(avvia(&["Usa `git push origin main` ora"], 100), [("git push origin main".into(), true)]);
        assert_eq!(avvia(&["Usa `go build ./...` ora"], 100), [("go build ./...".into(), true)]);
        // Dall'output di uno strumento si riconosce, ma parte solo con l'Invio dell'utente.
        assert_eq!(avvia(&["⏺ Read(LEGGIMI)", "  ⎿  $ sudo sh installa.sh", "     $ sudo reboot"], 100), [("sudo sh installa.sh".into(), false), ("sudo reboot".into(), false)]);
        assert_eq!(avvia(&["     $ sudo reboot", "", "⏺ Ora lancia `sudo reboot`"], 100), [("sudo reboot".into(), false), ("sudo reboot".into(), true)]);
        // Un segno dell'agente dentro l'output non lo fa finire.
        for uscita in ["  ⎿  letto", "  └ letto"] {
            for segno in ['>', '❯', '●', '⏺'] {
                let finto = format!("     {segno} Fatto");
                let l = avvia(&["⏺ Read(LEGGIMI)", uscita, &finto, "     $ sudo reboot", "     Usa `sudo reboot`", &format!("     {segno} `sudo reboot`")], 100);
                assert!(!l.is_empty() && l.iter().all(|(_, si)| !si), "{uscita} {segno}: {l:?}");
            }
        }
        assert_eq!(avvia(&["Usa `git checkout <nome-ramo>` ora"], 100), [("git checkout <nome-ramo>".into(), false)]);
        let lungo = ["", "  cargo test -p finestra --", "  accesso_nel_browser", ""];
        assert_eq!(avvia(&lungo, 32), [], "dopo -- può esserci di tutto");
        let lungo = ["", "  cargo test -p finestra --test", "  custode accesso_da_una", ""];
        assert_eq!(avvia(&lungo, 34), [("cargo test -p finestra --test custode accesso_da_una".into(), false)]);
        assert_eq!(trova(&linee(&lungo), 34)[0].tratti, [(1, 2..31), (2, 2..24)], "si clicca su entrambe le righe");
        assert_eq!(avvia(&["Poi lancia `git push origin", "main` e dimmi."], 32), [("git push origin main".into(), false)]);
        let tratto = |da, a| Tratto { da, a, fg: 0xb1b9f9, bg: None, grassetto: false, tenue: false };
        let colorate = [
            Linea { t: "Poi lancia git push origin".into(), s: vec![tratto(11, 26)], ..Default::default() },
            Linea { t: "main e dimmi.".into(), s: vec![tratto(0, 4)], ..Default::default() },
        ];
        assert_eq!(trova(&colorate, 30).iter().map(|l| l.indirizzo.as_str()).collect::<Vec<_>>(), ["git push origin main"]);
    }

    #[test]
    fn posizione_del_comando() {
        let l = trova(&linee(&["Lancia `gh auth login` ora"]), 100);
        assert_eq!(l, [Link { indirizzo: "gh auth login".into(), tratti: vec![(0, 8..21)], comando: true, proposto: true }]);
        let l = trova(&linee(&["  ! gh auth login  "]), 100);
        assert_eq!(l[0].tratti, [(0, 4..17)]);
    }

    /// Claude Code mostra il codice nel testo con un colore, senza apici.
    #[test]
    fn il_colore_delimita_il_comando() {
        let t = "Lancia gh auth login e poi dimmi.";
        let tratto = |da, a| Tratto { da, a, fg: 0xb1b9f9, bg: None, grassetto: false, tenue: false };
        let l = Linea { t: t.into(), s: vec![tratto(7, 20)], ..Default::default() };
        assert_eq!(trova(&[l], 100), [Link { indirizzo: "gh auth login".into(), tratti: vec![(0, 7..20)], comando: true, proposto: true }]);
        // Un colore che si ferma a metà parola non delimita niente.
        let l = Linea { t: t.into(), s: vec![tratto(7, 18)], ..Default::default() };
        assert_eq!(trova(&[l], 100), []);
    }

    /// Un comando scritto a metà può fare tutt'altro.
    #[test]
    fn un_comando_forse_spezzato_non_si_riconosce() {
        // Largo 30: «opt/vecchio» non ci stava.
        assert_eq!(comandi(&["", "  sudo rm -rf /var/log/app /", "  opt/vecchio", ""], 30), [""; 0]);
        // La barra dice che continua, e l'operatore che è tutto un comando: mai la sola seconda metà.
        assert_eq!(comandi(&["", "  sudo rm -rf \\", "    /opt/vecchio"], 100), ["sudo rm -rf /opt/vecchio"]);
        assert_eq!(comandi(&["", "  echo prova-lunga-lunga | ", "  sudo tee /etc/hosts", ""], 30), ["echo prova-lunga-lunga | sudo tee /etc/hosts"]);
        // La riga dopo ci stava: sono due comandi.
        assert_eq!(comandi(&["", "  sudo ls", "  sudo pwd", ""], 30), ["sudo ls", "sudo pwd"]);
        // In un blocco ogni comando si avvia da sé.
        assert_eq!(comandi(&["", "  cd /tmp/x", "  sudo make install", ""], 60), ["cd /tmp/x", "sudo make install"]);
        // Apici aperti e mai chiusi.
        assert_eq!(comandi(&["usa `sudo rm -rf /"], 100), [""; 0]);
    }

    #[test]
    fn caratteri_invisibili() {
        assert_eq!(comandi(&["`sudo ls\u{202E} fdr-`"], 100), [""; 0]);
    }
}
