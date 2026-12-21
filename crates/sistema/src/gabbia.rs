//! La gabbia dei revisori e delle sessioni su Windows: un AppContainer.
//!
//! Un processo in un AppContainer non apre nessun file del profilo dell'utente, a meno che l'ACL
//! del file non lo conceda al SID del container: per lui `~/.ssh`, `~/.aws`, `%APPDATA%`, i
//! profili dei browser e le cartelle degli altri progetti non esistono. Restano leggibili le
//! cartelle di sistema (`C:\Windows`, `C:\Program Files`) che Windows concede a «tutti i
//! pacchetti». I figli del processo restano nel container.
//!
//! [`Gabbia`] crea un container con un nome nuovo a ogni uso, concede con ACL esplicite le sole
//! cartelle che servono (il progetto è scrivibile solo su richiesta esplicita) e
//! alla fine le toglie, anche se qualcosa va storto (`Drop`), poi cancella il profilo. La rete è
//! solo quella verso Internet (capacità `internetClient`): niente rete locale, niente `localhost`.
//!
//! Su macOS e Linux le gabbie sono altre (`sandbox-exec`, `bwrap`): qui resta solo
//! la preparazione della riga di comando e dell'ambiente, che si può provare ovunque.

use std::path::{Path, PathBuf};

/// Le eccezioni per un singolo file non si estendono mai alla cartella che lo contiene.
#[derive(Default)]
pub struct Scritture {
    /// La radice del progetto resta separata dalle cartelle di servizio anche in scrittura.
    pub progetto: bool,
    pub consentite: Vec<PathBuf>,
    pub file: Vec<PathBuf>,
    pub escluse: Vec<PathBuf>,
    /// Nelle radici riservate sono visibili solo questi percorsi e quelli di servizio.
    pub leggibili: Vec<PathBuf>,
    #[cfg(unix)]
    pub nascoste: Vec<PathBuf>,
    /// Claude Code usa il comando security per il login tramite portachiavi.
    #[cfg(target_os = "macos")]
    pub login_portachiavi: bool,
}

impl Scritture {
    /// Applica i divieti solo a vere sottocartelle delle cartelle autorizzate.
    /// Un collegamento non deve spostare il divieto o l'ACL su un altro percorso.
    pub(crate) fn esclusioni(&self, permesse: &[PathBuf]) -> std::io::Result<Vec<PathBuf>> {
        let mut escluse = Vec::new();
        for p in &self.escluse {
            let non_valida = || std::io::Error::new(std::io::ErrorKind::PermissionDenied, format!("cartella da proteggere non valida: {}", p.display()));
            #[cfg(windows)]
            let p = {
                // Il custode normalmente l'ha già preparata. Se manca, crea solo
                // l'ultimo livello, dopo aver verificato la cartella superiore.
                let padre = p.parent().ok_or_else(non_valida)?.canonicalize()?;
                if !permesse.contains(&padre) {
                    return Err(non_valida());
                }
                let p = padre.join(p.file_name().ok_or_else(non_valida)?);
                if let Err(e) = std::fs::create_dir(&p)
                    && e.kind() != std::io::ErrorKind::AlreadyExists
                {
                    return Err(e);
                }
                p
            };
            let info = p.symlink_metadata()?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
                if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    return Err(non_valida());
                }
            }
            let vera = p.canonicalize()?;
            if !info.is_dir() || !permesse.iter().any(|q| vera.parent() == Some(q.as_path())) {
                return Err(non_valida());
            }
            escluse.push(vera);
        }
        Ok(escluse)
    }
}

/// Il primo livello sotto node_modules. Per i pacchetti con scope include anche
/// i moduli nativi accanto allo script, per esempio @openai/codex-win32-x64.
pub fn radice_pacchetto(script: &Path) -> Option<PathBuf> {
    if script.components().any(|c| c == std::path::Component::ParentDir) {
        return None;
    }
    script.parent()?.ancestors().find_map(|dir| {
        let genitore = dir.parent()?.file_name()?;
        (genitore.eq_ignore_ascii_case("node_modules") && dir.file_name().is_some()).then(|| dir.to_path_buf())
    })
}

/// La riga di comando di Windows per `programma` e `argomenti`, citati come li rilegge il C
/// runtime di Microsoft (e quindi `node.exe` e i programmi Rust): virgolette attorno a ciò che
/// ha spazi, tabulazioni, a capo o virgolette; le barre rovesciate raddoppiate solo davanti a
/// una virgoletta. `None` se il programma contiene virgolette (non si può citare).
pub fn riga_di_comando(programma: &str, argomenti: &[String]) -> Option<String> {
    if programma.contains('"') {
        return None;
    }
    let mut r = format!("\"{programma}\"");
    for a in argomenti {
        r.push(' ');
        if !a.is_empty() && !a.contains([' ', '\t', '\n', '\x0b', '"']) {
            r.push_str(a);
            continue;
        }
        r.push('"');
        let mut barre = 0usize;
        for c in a.chars() {
            match c {
                '\\' => barre += 1,
                '"' => {
                    r.extend(std::iter::repeat_n('\\', barre * 2 + 1));
                    r.push('"');
                    barre = 0;
                }
                _ => {
                    r.extend(std::iter::repeat_n('\\', barre));
                    r.push(c);
                    barre = 0;
                }
            }
        }
        r.extend(std::iter::repeat_n('\\', barre * 2));
        r.push('"');
    }
    Some(r)
}

#[cfg(any(windows, test))]
fn blocco_ambiente(ambiente: &[(String, String)], leggi: impl Fn(&str) -> Option<String>) -> Vec<u16> {
    let mut variabili = ambiente.to_vec();
    // TEMP e TMP li assegna Windows alla cartella AC\Temp del profilo.
    for nome in ["USERPROFILE", "LOCALAPPDATA", "APPDATA"] {
        if !ambiente.iter().any(|(k, _)| k.eq_ignore_ascii_case(nome))
            && let Some(valore) = leggi(nome)
        {
            variabili.push((nome.into(), valore));
        }
    }
    // Windows ordina per nome in UTF-16, ignorando le maiuscole e la lingua del sistema.
    variabili.sort_by_cached_key(|(k, _)| k.to_uppercase().encode_utf16().collect::<Vec<_>>());
    let mut blocco = Vec::new();
    for (k, v) in variabili {
        blocco.extend(format!("{k}={v}").encode_utf16());
        blocco.push(0);
    }
    if blocco.is_empty() {
        blocco.push(0);
    }
    blocco.push(0);
    blocco
}

#[cfg(windows)]
pub use imp::*;

#[cfg(windows)]
mod imp {
    use std::io;
    use std::marker::PhantomData;
    use std::os::windows::io::AsRawHandle;
    use std::path::{Path, PathBuf};
    mod registro;
    pub use registro::recupera_gabbie;
    use registro::{Registro, attivo, segnala, sid_del_profilo};

    use windows_sys::Win32::Foundation::{
        CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, GetLastError, HANDLE, LocalFree, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSidToSidW, DENY_ACCESS, EXPLICIT_ACCESS_W, GRANT_ACCESS, GetSecurityInfo, NO_MULTIPLE_TRUSTEE,
        REVOKE_ACCESS, SE_FILE_OBJECT, SetEntriesInAclW, SetSecurityInfo, TRUSTEE_IS_SID, TRUSTEE_IS_UNKNOWN, TRUSTEE_W,
    };
    use windows_sys::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, EqualSid, FreeSid, GetAce, INHERIT_ONLY_ACE, NO_INHERITANCE,
        NO_PROPAGATE_INHERIT_ACE, OBJECT_INHERIT_ACE, PSECURITY_DESCRIPTOR, PSID, SECURITY_CAPABILITIES, SID_AND_ATTRIBUTES, SUB_CONTAINERS_AND_OBJECTS_INHERIT,
    };
    use windows_sys::Win32::Storage::FileSystem::{DELETE, FILE_ADD_FILE, FILE_DELETE_CHILD, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_GENERIC_WRITE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
        EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess, GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
        PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES,
        STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
    };

    /// La capacità `internetClient`: connessioni in uscita verso Internet, non verso la rete locale.
    const INTERNET_CLIENT: &str = "S-1-15-3-1";
    /// `SE_GROUP_ENABLED`: la capacità è attiva.
    const ATTIVA: u32 = 4;
    /// Le ACE semplici hanno il SID subito dopo la maschera.
    const ACE_CONSENTITA: u8 = 0;
    const ACE_NEGATA: u8 = 1;

    fn largo(s: &std::ffi::OsStr) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        s.encode_wide().chain(Some(0)).collect()
    }

    fn da_hresult(hr: i32, cosa: &str) -> io::Error {
        io::Error::other(format!("{cosa}: HRESULT 0x{:08X}", hr as u32))
    }

    fn da_win32(e: u32, cosa: &str) -> io::Error {
        let os = io::Error::from_raw_os_error(e as i32);
        io::Error::new(os.kind(), format!("{cosa}: {os}"))
    }

    /// Che cosa può fare un processo nella gabbia.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Accesso {
        /// Leggere ed eseguire (il progetto, i programmi).
        Lettura,
        /// Solo sul socket dei segnali. AF_UNIX richiede la scrittura per connettersi.
        Connessione,
        /// Leggere, eseguire, scrivere e cancellare (la cartella di lavoro), ma non cambiare i
        /// permessi né il proprietario.
        Scrittura,
    }

    impl Accesso {
        fn maschera(self) -> u32 {
            match self {
                Accesso::Lettura => FILE_GENERIC_READ | FILE_GENERIC_EXECUTE,
                Accesso::Connessione => FILE_GENERIC_READ | FILE_GENERIC_WRITE,
                Accesso::Scrittura => FILE_GENERIC_READ | FILE_GENERIC_EXECUTE | FILE_GENERIC_WRITE | DELETE | FILE_DELETE_CHILD,
            }
        }
    }

    /// Un SID allocato da Windows con `LocalFree` o `FreeSid`.
    struct Sid {
        p: PSID,
        locale: bool,
    }
    impl Drop for Sid {
        fn drop(&mut self) {
            // SAFETY: SID allocato dalla funzione indicata da `locale`, liberato una volta sola.
            unsafe {
                if self.locale {
                    LocalFree(self.p);
                } else {
                    FreeSid(self.p);
                }
            }
        }
    }

    fn sid_da_testo(s: &str) -> io::Result<Sid> {
        let w = largo(std::ffi::OsStr::new(s));
        let mut p: PSID = std::ptr::null_mut();
        // SAFETY: stringa terminata da zero; il SID si libera con LocalFree.
        if unsafe { ConvertStringSidToSidW(w.as_ptr(), &mut p) } == 0 {
            return Err(da_win32(unsafe { GetLastError() }, "SID non valido"));
        }
        Ok(Sid { p, locale: true })
    }

    fn sid_in_testo(p: PSID) -> String {
        let mut w: *mut u16 = std::ptr::null_mut();
        // SAFETY: SID valido; la stringa si libera con LocalFree.
        unsafe {
            if ConvertSidToStringSidW(p, &mut w) == 0 {
                return String::new();
            }
            let n = (0..).take_while(|&i| *w.add(i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(w, n));
            LocalFree(w.cast());
            s
        }
    }

    // REVOKE_ACCESS rimuove le concessioni, ma non garantisce di rimuovere le
    // negazioni. Nella copia della DACL togliamo solo quelle esplicite del nostro SID.
    fn togli_negazioni(acl: *mut ACL, sid: PSID) -> u32 {
        use windows_sys::Win32::Security::{ACCESS_DENIED_ACE, DeleteAce, INHERITED_ACE};
        // SAFETY: ACL valida di SetEntriesInAclW. Dopo DeleteAce cambiano gli
        // indici successivi, quindi procediamo dall'ultima voce alla prima.
        unsafe {
            for i in (0..u32::from((*acl).AceCount)).rev() {
                let mut voce = std::ptr::null_mut();
                if GetAce(acl, i, &mut voce) == 0 {
                    return GetLastError();
                }
                let h = &*voce.cast::<ACE_HEADER>();
                if h.AceType == ACE_NEGATA && u32::from(h.AceFlags) & INHERITED_ACE == 0 {
                    let altro = std::ptr::addr_of!((*voce.cast::<ACCESS_DENIED_ACE>()).SidStart) as PSID;
                    if EqualSid(altro, sid) != 0 && DeleteAce(acl, i) == 0 {
                        return GetLastError();
                    }
                }
            }
        }
        0
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Regola {
        Concedi(Accesso),
        FileDiServizio,
        Trascrizioni,
        NegaScrittura,
        Revoca,
    }

    /// La presa AF_UNIX è un reparse point di NTFS. Anche per contarne le ACE
    /// si apre l'oggetto stesso, senza provare a seguire il percorso come un link.
    fn apri_per_acl(p: &Path, modifica: bool) -> io::Result<std::fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, READ_CONTROL, WRITE_DAC,
        };
        std::fs::OpenOptions::new()
            .access_mode(READ_CONTROL | if modifica { WRITE_DAC | FILE_READ_ATTRIBUTES } else { 0 })
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(p)
            .map_err(|e| io::Error::new(e.kind(), format!("permessi di {} non accessibili: {e}", p.display())))
    }

    fn modifica_acl(p: &Path, file: &std::fs::File, sid: PSID, regola: Regola) -> io::Result<()> {
        // Più sessioni possono condividere il progetto, lo strumento e il socket. Una revoca
        // concorrente non deve ripristinare per errore un'ACL letta prima di un'altra revoca.
        static ACL_IN_CORSO: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _turno = ACL_IN_CORSO.lock().unwrap_or_else(|e| e.into_inner());
        let voce = |modo, maschera, eredita| EXPLICIT_ACCESS_W {
            grfAccessPermissions: maschera,
            grfAccessMode: modo,
            grfInheritance: eredita,
            Trustee: TRUSTEE_W {
                pMultipleTrustee: std::ptr::null_mut(),
                MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_UNKNOWN,
                ptstrName: sid.cast(),
            },
        };
        let lettura = Accesso::Lettura.maschera();
        let scrittura = Accesso::Scrittura.maschera();
        let voci = match regola {
            Regola::Concedi(accesso) => {
                let eredita = if file.metadata()?.is_dir() { SUB_CONTAINERS_AND_OBJECTS_INHERIT } else { NO_INHERITANCE };
                vec![voce(GRANT_ACCESS, accesso.maschera(), eredita)]
            }
            // Una trascrizione precreata si aggiorna sul posto. Nessun permesso
            // di cancellare il file o di crearne altri nella cartella comune.
            Regola::FileDiServizio => {
                crate::file::verifica_file_ordinario(file)?;
                vec![voce(GRANT_ACCESS, FILE_GENERIC_READ | FILE_GENERIC_WRITE, NO_INHERITANCE)]
            }
            // Sul padre si possono creare file, senza FILE_DELETE_CHILD né DELETE.
            // Solo i file diretti ereditano la scrittura. Senza NO_PROPAGATE anche
            // le sottocartelle trasmetterebbero la voce ai propri file.
            Regola::Trascrizioni => vec![
                voce(GRANT_ACCESS, lettura | FILE_ADD_FILE, NO_INHERITANCE),
                voce(GRANT_ACCESS, scrittura & !FILE_DELETE_CHILD, OBJECT_INHERIT_ACE | INHERIT_ONLY_ACE | NO_PROPAGATE_INHERIT_ACE),
            ],
            // Non negare i diritti condivisi fra FILE_GENERIC_WRITE e FILE_GENERIC_READ.
            Regola::NegaScrittura => vec![voce(DENY_ACCESS, scrittura & !lettura, SUB_CONTAINERS_AND_OBJECTS_INHERIT)],
            Regola::Revoca => vec![voce(REVOKE_ACCESS, 0, NO_INHERITANCE)],
        };
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: handle aperto, DACL e descrittore restano validi fino a LocalFree.
        let e = unsafe {
            GetSecurityInfo(file.as_raw_handle(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), &mut dacl, std::ptr::null_mut(), &mut sd)
        };
        if e != 0 {
            return Err(da_win32(e, &format!("permessi di {} non letti", p.display())));
        }
        if dacl.is_null() {
            // Una DACL nulla dà accesso a tutti. Non sostituirla con una ACL per il solo
            // container e non proseguire su un volume che non supporta i permessi.
            unsafe { LocalFree(sd) };
            return Err(io::Error::other(format!("nessuna ACL su {}", p.display())));
        }
        let mut nuova: *mut ACL = std::ptr::null_mut();
        // SAFETY: voci valide e DACL letta sopra, la nuova si libera con LocalFree.
        let e = unsafe { SetEntriesInAclW(voci.len() as u32, voci.as_ptr(), dacl, &mut nuova) };
        let esito = if e != 0 {
            Err(da_win32(e, &format!("permessi di {} non preparati", p.display())))
        } else {
            let mut e = if regola == Regola::Revoca { togli_negazioni(nuova, sid) } else { 0 };
            if e == 0 {
                // SAFETY: handle e DACL validi. Proprietario, gruppo e SACL non si toccano.
                e = unsafe {
                    SetSecurityInfo(file.as_raw_handle(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), nuova, std::ptr::null())
                };
            }
            // SAFETY: allocata da SetEntriesInAclW.
            unsafe { LocalFree(nuova.cast()) };
            if e != 0 { Err(da_win32(e, &format!("permessi di {} non cambiati", p.display()))) } else { Ok(()) }
        };
        // SAFETY: allocato da GetSecurityInfo.
        unsafe { LocalFree(sd) };
        esito
    }

    /// Quante voci dell'ACL di `p` nominano il SID `sid` (in testo, come `S-1-15-2-…`). Per
    /// controllare che una gabbia chiusa non abbia lasciato permessi.
    pub fn voci_per(p: &Path, sid: &str) -> io::Result<usize> {
        conta_voci(p, sid, |_, _| true)
    }

    /// Cerca anche fra le voci ereditate un consenso alla lettura e all'esecuzione per
    /// «tutti i pacchetti dell'applicazione». Non calcola i permessi effettivi del processo.
    pub fn leggibile_da_tutti_i_pacchetti(p: &Path) -> io::Result<bool> {
        Ok(conta_voci(p, "S-1-15-2-1", consente_lettura_ed_esecuzione)? != 0)
    }

    fn consente_lettura_ed_esecuzione(h: &ACE_HEADER, maschera: u32) -> bool {
        use windows_sys::Win32::Foundation::{GENERIC_ALL, GENERIC_EXECUTE, GENERIC_READ};
        use windows_sys::Win32::Security::INHERIT_ONLY_ACE;

        if h.AceType != ACE_CONSENTITA || u32::from(h.AceFlags) & INHERIT_ONLY_ACE != 0 {
            return false;
        }
        let lettura = maschera & (GENERIC_ALL | GENERIC_READ) != 0 || maschera & FILE_GENERIC_READ == FILE_GENERIC_READ;
        let esecuzione = maschera & (GENERIC_ALL | GENERIC_EXECUTE) != 0 || maschera & FILE_GENERIC_EXECUTE == FILE_GENERIC_EXECUTE;
        lettura && esecuzione
    }

    #[test]
    fn serve_un_consenso_applicabile_sia_alla_lettura_sia_all_esecuzione() {
        use windows_sys::Win32::Foundation::{GENERIC_ALL, GENERIC_EXECUTE, GENERIC_READ};
        use windows_sys::Win32::Security::{INHERITED_ACE, INHERIT_ONLY_ACE};

        let mut h = ACE_HEADER { AceType: ACE_CONSENTITA, ..Default::default() };
        for m in [FILE_GENERIC_READ | FILE_GENERIC_EXECUTE, GENERIC_READ | GENERIC_EXECUTE, GENERIC_ALL] {
            assert!(consente_lettura_ed_esecuzione(&h, m));
        }
        for m in [0, FILE_GENERIC_READ, FILE_GENERIC_EXECUTE, GENERIC_READ, GENERIC_EXECUTE] {
            assert!(!consente_lettura_ed_esecuzione(&h, m));
        }
        h.AceFlags = INHERITED_ACE as u8;
        assert!(consente_lettura_ed_esecuzione(&h, GENERIC_ALL));
        h.AceFlags = INHERIT_ONLY_ACE as u8;
        assert!(!consente_lettura_ed_esecuzione(&h, GENERIC_ALL));
        h.AceFlags = 0;
        h.AceType = ACE_NEGATA;
        assert!(!consente_lettura_ed_esecuzione(&h, GENERIC_ALL));
    }

    fn conta_voci(p: &Path, sid: &str, accetta: impl Fn(&ACE_HEADER, u32) -> bool) -> io::Result<usize> {
        let sid = sid_da_testo(sid)?;
        let file = apri_per_acl(p, false)?;
        conta_voci_file(p, &file, &sid, accetta)
    }

    fn conta_voci_file(p: &Path, file: &std::fs::File, sid: &Sid, accetta: impl Fn(&ACE_HEADER, u32) -> bool) -> io::Result<usize> {
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: come in `modifica_acl`.
        let e = unsafe {
            GetSecurityInfo(file.as_raw_handle(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), &mut dacl, std::ptr::null_mut(), &mut sd)
        };
        if e != 0 {
            return Err(da_win32(e, &format!("permessi di {} non letti", p.display())));
        }
        let mut n = 0;
        if !dacl.is_null() {
            // SAFETY: DACL valida finché `sd` non si libera; ogni ACE comincia con l'intestazione e
            // quelle di tipo consentito o negato hanno il SID a `SidStart`.
            unsafe {
                for i in 0..(*dacl).AceCount as u32 {
                    let mut ace: *mut core::ffi::c_void = std::ptr::null_mut();
                    if GetAce(dacl, i, &mut ace) == 0 {
                        let e = GetLastError();
                        LocalFree(sd);
                        return Err(da_win32(e, &format!("voce dei permessi di {} non letta", p.display())));
                    }
                    let h = &*(ace as *const ACE_HEADER);
                    if !matches!(h.AceType, ACE_CONSENTITA | ACE_NEGATA) {
                        continue;
                    }
                    let a = ace as *const ACCESS_ALLOWED_ACE;
                    let s = std::ptr::addr_of!((*a).SidStart) as PSID;
                    if EqualSid(s, sid.p) != 0 && accetta(h, (*a).Mask) {
                        n += 1;
                    }
                }
            }
        }
        // SAFETY: allocato da GetSecurityInfo.
        unsafe { LocalFree(sd) };
        Ok(n)
    }

    /// Un AppContainer con un nome nuovo, le cartelle che gli sono state concesse e la rete verso
    /// Internet. Quando la gabbia finisce (`Drop`) le concessioni si tolgono e il profilo si cancella.
    pub struct Gabbia {
        /// Solo chi ha creato il profilo lo elimina. Il processo nella PTY ne usa il SID.
        registro: Option<Registro>,
        sid: Sid,
        rete: Option<Sid>,
        concesse: Vec<(PathBuf, std::fs::File)>,
        da_creare: Vec<PathBuf>,
        create: Vec<std::fs::File>,
    }

    // SAFETY: i SID sono memoria di Windows usata solo da chi possiede la gabbia.
    unsafe impl Send for Gabbia {}

    impl Gabbia {
        /// Un container nuovo. `rete`: connessioni in uscita verso Internet (`internetClient`).
        pub fn nuova(rete: bool, dati: &Path) -> io::Result<Gabbia> {
            let rete = if rete { Some(sid_da_testo(INTERNET_CLIENT)?) } else { None };
            let (registro, sid) = Registro::nuovo(dati)?;
            Ok(Gabbia { registro: Some(registro), sid, rete, concesse: Vec::new(), da_creare: Vec::new(), create: Vec::new() })
        }

        /// Solo per la PTY. Il nome del profilo può comparire nel TEMP di
        /// Windows, il secondo UUID rimane tra custode e processo intermedio.
        pub fn autorizzazione_avvio(&self) -> io::Result<String> {
            let r = self.registro.as_ref().ok_or_else(|| io::Error::other("gabbia senza registro"))?;
            Ok(format!("{}:{}", r.nome, r.segreto))
        }

        /// Il SID del container, in testo (`S-1-15-2-…`).
        pub fn sid(&self) -> String {
            sid_in_testo(self.sid.p)
        }

        /// Concede al container `accesso` su `p` (file o cartella, con tutto ciò che contiene).
        /// Conserva l'handle anche in caso di errore per revocare una concessione parziale.
        pub fn concedi(&mut self, p: &Path, accesso: Accesso) -> io::Result<()> {
            self.imposta(p, Regola::Concedi(accesso))
        }

        /// Claude rifiuta --session-id se trova già il file, anche vuoto. Solo al
        /// primo hook creiamo i nomi fissati prima dell'avvio, senza mai concedere
        /// la scrittura sulla cartella né accettare percorsi dall'evento.
        pub fn prepara_trascrizioni(&mut self) -> io::Result<()> {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::{FILE_READ_ATTRIBUTES, READ_CONTROL, WRITE_DAC};

            while let Some(p) = self.da_creare.last().cloned() {
                let padre = p.parent().ok_or_else(|| io::Error::other("trascrizione senza cartella"))?;
                if padre.canonicalize()? != padre {
                    return Err(io::Error::new(io::ErrorKind::PermissionDenied, "cartella delle trascrizioni cambiata"));
                }
                // create_new rifiuta anche un collegamento comparso nel frattempo.
                // Creazione, ACL e pulizia riguardano lo stesso oggetto.
                let nuovo = std::fs::File::options().write(true).create_new(true)
                    .access_mode(READ_CONTROL | WRITE_DAC | FILE_READ_ATTRIBUTES).open(&p)?;
                self.create.push(nuovo.try_clone()?);
                self.applica(&p, nuovo, Regola::FileDiServizio)?;
                self.da_creare.pop();
            }
            Ok(())
        }

        fn imposta(&mut self, p: &Path, regola: Regola) -> io::Result<()> {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

            if !p.is_absolute() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("percorso non assoluto: {}", p.display())));
            }
            // L'handle permette di revocare sempre sull'oggetto originale, anche se rinominato.
            let file = apri_per_acl(p, true)?;
            if regola == Regola::Concedi(Accesso::Connessione) {
                let info = file.metadata()?;
                if info.is_dir() || info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
                    return Err(io::Error::other(format!("{} non è un socket AF_UNIX", p.display())));
                }
            } else if matches!(regola, Regola::Trascrizioni | Regola::NegaScrittura) {
                let info = file.metadata()?;
                if !info.is_dir() || info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("cartella di servizio non valida: {}", p.display())));
                }
            }
            self.applica(p, file, regola)
        }

        fn applica(&mut self, p: &Path, file: std::fs::File, regola: Regola) -> io::Result<()> {
            let registro = self.registro.as_mut().ok_or_else(|| io::Error::other("gabbia senza registro"))?;
            registro.annota(&file).map_err(registro::errore_di_scrittura)?;
            self.concesse.push((p.to_path_buf(), file));
            modifica_acl(p, &self.concesse.last().unwrap().1, self.sid.p, regola)
        }

        /// Prosegue anche dopo un errore. In quel caso si conserva il registro per il riavvio.
        fn togli_concessioni(&mut self) -> bool {
            let mut revocate = true;
            while let Some((p, file)) = self.concesse.pop() {
                if let Err(e) = modifica_acl(&p, &file, self.sid.p, Regola::Revoca) {
                    segnala(&format!("revoca dei permessi su {}: {e}", p.display()));
                    revocate = false;
                }
            }
            revocate
        }

        /// Avvia `programma` con `argomenti` nel container, nella cartella `cartella`, con
        /// l'uscita in `uscita` e gli errori in `errori` (l'ingresso è vuoto). Il processo parte
        /// in un job suo: fermarlo ferma anche i figli, e i figli non sopravvivono al
        /// [`Prigioniero`] né alla gabbia.
        ///
        /// Per trovare il profilo dell'AppContainer sotto `%LOCALAPPDATA%\Packages`,
        /// `CreateProcessW` cerca `LOCALAPPDATA` nel blocco del figlio. Se manca può fallire
        /// con errore 203. Completiamo `ambiente` solo con i percorsi del profilo
        /// (`USERPROFILE`, `LOCALAPPDATA`, `APPDATA`) assenti, presi dal processo corrente.
        pub fn avvia(
            &self,
            programma: &Path,
            argomenti: &[String],
            cartella: &Path,
            ambiente: &[(String, String)],
            uscita: &std::fs::File,
            errori: &std::fs::File,
        ) -> io::Result<Prigioniero<'_>> {
            let nulla = std::fs::File::open("NUL")?;
            let file = [nulla.as_raw_handle(), uscita.as_raw_handle(), errori.as_raw_handle()];
            self.avvia_con(programma, argomenti, cartella, ambiente, Some(file))
        }

        /// Senza file di redirezione il figlio eredita la console del chiamante (ConPTY),
        /// senza ereditare altri handle dal processo che lo lancia.
        fn avvia_con(
            &self,
            programma: &Path,
            argomenti: &[String],
            cartella: &Path,
            ambiente: &[(String, String)],
            file: Option<[HANDLE; 3]>,
        ) -> io::Result<Prigioniero<'_>> {
            let riga = super::riga_di_comando(&programma.display().to_string(), argomenti)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "programma con virgolette nel nome"))?;
            let mut riga: Vec<u16> = riga.encode_utf16().chain(Some(0)).collect();
            let app = largo(programma.as_os_str());
            let dir = largo(cartella.as_os_str());
            let blocco = super::blocco_ambiente(ambiente, |nome| std::env::var(nome).ok());

            // Copie ereditabili dei tre handle: solo queste passano al figlio (HANDLE_LIST).
            let mut copie: Vec<HANDLE> = Vec::new();
            let chiudi_copie = |c: &[HANDLE]| {
                for h in c {
                    // SAFETY: copie create qui sotto, chiuse una volta sola.
                    unsafe { CloseHandle(*h) };
                }
            };
            for f in file.into_iter().flatten() {
                let mut h: HANDLE = std::ptr::null_mut();
                // SAFETY: handle valido di questo processo; la copia si chiude dopo l'avvio.
                let ok = unsafe { DuplicateHandle(GetCurrentProcess(), f as HANDLE, GetCurrentProcess(), &mut h, 0, 1, DUPLICATE_SAME_ACCESS) };
                if ok == 0 {
                    let e = io::Error::last_os_error();
                    chiudi_copie(&copie);
                    return Err(e);
                }
                copie.push(h);
            }

            let mut capacita: Vec<SID_AND_ATTRIBUTES> = self.rete.iter().map(|s| SID_AND_ATTRIBUTES { Sid: s.p, Attributes: ATTIVA }).collect();
            let sicurezza = SECURITY_CAPABILITIES {
                AppContainerSid: self.sid.p,
                Capabilities: if capacita.is_empty() { std::ptr::null_mut() } else { capacita.as_mut_ptr() },
                CapabilityCount: capacita.len() as u32,
                Reserved: 0,
            };

            let mut dim = 0usize;
            // SAFETY: con lista nulla dice solo quanto spazio serve (e fallisce, come previsto).
            unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), 2, 0, &mut dim) };
            let mut spazio = vec![0usize; dim.div_ceil(std::mem::size_of::<usize>()).max(1)];
            let lista = spazio.as_mut_ptr().cast();
            // SAFETY: spazio allineato e grande `dim` byte.
            if unsafe { InitializeProcThreadAttributeList(lista, 2, 0, &mut dim) } == 0 {
                let e = io::Error::last_os_error();
                chiudi_copie(&copie);
                return Err(e);
            }
            let esito = (|| {
                // SAFETY: lista inizializzata; i valori (`sicurezza`, `copie`) restano vivi fino
                // a CreateProcessW e alla cancellazione della lista.
                unsafe {
                    if UpdateProcThreadAttribute(
                        lista,
                        0,
                        PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
                        (&raw const sicurezza).cast(),
                        std::mem::size_of::<SECURITY_CAPABILITIES>(),
                        std::ptr::null_mut(),
                        std::ptr::null(),
                    ) == 0
                    {
                        return Err(io::Error::last_os_error());
                    }
                    if file.is_some() && UpdateProcThreadAttribute(
                        lista,
                        0,
                        PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                        copie.as_ptr().cast(),
                        copie.len() * std::mem::size_of::<HANDLE>(),
                        std::ptr::null_mut(),
                        std::ptr::null(),
                    ) == 0
                    {
                        return Err(io::Error::last_os_error());
                    }
                    let mut si: STARTUPINFOEXW = std::mem::zeroed();
                    si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
                    let mut bandiere = EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED;
                    if file.is_some() {
                        si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
                        si.StartupInfo.hStdInput = copie[0];
                        si.StartupInfo.hStdOutput = copie[1];
                        si.StartupInfo.hStdError = copie[2];
                        bandiere |= CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;
                    }
                    si.lpAttributeList = lista;
                    let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
                    if CreateProcessW(
                        app.as_ptr(),
                        riga.as_mut_ptr(),
                        std::ptr::null(),
                        std::ptr::null(),
                        i32::from(file.is_some()),
                        bandiere,
                        blocco.as_ptr().cast(),
                        dir.as_ptr(),
                        &si.StartupInfo,
                        &mut pi,
                    ) == 0
                    {
                        return Err(io::Error::last_os_error());
                    }
                    Ok(pi)
                }
            })();
            // SAFETY: lista inizializzata sopra, cancellata una volta sola.
            unsafe { DeleteProcThreadAttributeList(lista) };
            chiudi_copie(&copie);
            let pi = esito.map_err(|e| io::Error::new(e.kind(), format!("{} non parte nella gabbia: {e}", programma.display())))?;

            // Il job: chiuderlo (o fermarlo) chiude il processo e tutti i suoi figli.
            // SAFETY: handle del processo e del filo appena creati; il job si chiude in Drop.
            unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                let mut limiti: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                limiti.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let pronto = !job.is_null()
                    && SetInformationJobObject(
                        job,
                        JobObjectExtendedLimitInformation,
                        (&raw const limiti).cast(),
                        std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                    ) != 0
                    && AssignProcessToJobObject(job, pi.hProcess) != 0;
                if !pronto {
                    let e = io::Error::last_os_error();
                    TerminateProcess(pi.hProcess, 1);
                    CloseHandle(pi.hThread);
                    CloseHandle(pi.hProcess);
                    if !job.is_null() {
                        CloseHandle(job);
                    }
                    return Err(io::Error::new(e.kind(), format!("job della gabbia: {e}")));
                }
                ResumeThread(pi.hThread);
                CloseHandle(pi.hThread);
                Ok(Prigioniero { processo: pi.hProcess, job, pid: pi.dwProcessId, _gabbia: PhantomData })
            }
        }
    }

    /// Dopo la revoca dell'ACL riapre lo stesso file senza condividere scrittura
    /// e cancellazione. Se è in uso, ha altri nomi o contiene già dati, lo conserva.
    fn togli_se_vuota(originale: &std::fs::File) {
        use std::os::windows::io::FromRawHandle;
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
            FileDispositionInfo, ReOpenFile, SetFileInformationByHandle,
        };
        // SAFETY: handle di creazione ancora valido. File prende in carico il nuovo handle.
        let h = unsafe { ReOpenFile(originale.as_raw_handle(), DELETE | FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_FLAG_OPEN_REPARSE_POINT) };
        if h == INVALID_HANDLE_VALUE {
            return;
        }
        let file = unsafe { std::fs::File::from_raw_handle(h) };
        if crate::file::verifica_file_ordinario(&file).is_ok() && file.metadata().is_ok_and(|m| m.len() == 0) {
            let info = FILE_DISPOSITION_INFO { DeleteFile: true };
            // SAFETY: file ancora aperto con DELETE, struttura valida per la chiamata.
            unsafe { SetFileInformationByHandle(h, FileDispositionInfo, (&raw const info).cast(), std::mem::size_of_val(&info) as u32) };
        }
    }

    impl Drop for Gabbia {
        fn drop(&mut self) {
            let revocate = self.togli_concessioni();
            for file in self.create.drain(..) {
                togli_se_vuota(&file);
            }
            if let Some(registro) = self.registro.take() {
                registro.chiudi(revocate);
            }
        }
    }

    pub const AVVIO_SESSIONE: &str = "--sessione-in-gabbia";
    pub const PROFILO_SESSIONE: &str = "REGIA_AVVIO_GABBIA";

    /// La PTY di Alacritty avvia il custode con il solo compito di lanciare il programma
    /// nell'AppContainer e aspettarlo. Profilo e ACL restano al custode principale, che li
    /// rimuove anche se la console chiude il processo intermedio senza eseguire i distruttori.
    pub fn sessione(
        programma: &Path,
        mut argomenti: Vec<String>,
        progetto: &Path,
        temporanea: &Path,
        scritture: &super::Scritture,
        leggibili: &[&Path],
        segnali: &Path,
    ) -> io::Result<(PathBuf, Vec<String>, Gabbia)> {
        let percorso = |p: &Path| p.to_str().map(String::from).ok_or_else(|| io::Error::other("percorso non Unicode nella gabbia"));
        let confronto = |p: &Path| percorso(p).map(|s| PathBuf::from(s.to_uppercase()));
        let radice = progetto.canonicalize()?;
        let riservata = confronto(&radice)?;
        let casa = confronto(&crate::cartelle::casa().canonicalize()?)?;
        if !segnali.ends_with("segnali.sock") {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "presa dei segnali non valida"));
        }
        let dati = segnali.parent().ok_or_else(|| io::Error::other("manca la cartella dei dati"))?;
        let cartella_dati = dati.canonicalize()?;
        let dati = confronto(&cartella_dati)?;
        let concedibile = |p: &Path| -> io::Result<()> {
            let nome = confronto(p)?;
            // Anche una concessione in sola lettura su una cartella superiore
            // darebbe per eredità un'ACE ai file del custode e alla presa dei comandi.
            if nome.starts_with(&dati) || dati.starts_with(&nome) {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("nessuna ACL sui dati del custode: {}", p.display())));
            }
            if p.parent().is_none() || casa.starts_with(&nome) {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("nessuna ACL sulla radice o sul profilo: {}", p.display())));
            }
            Ok(())
        };
        concedibile(&radice)?;
        let mut permesse = Vec::new();
        for p in std::iter::once(temporanea).chain(scritture.consentite.iter().map(PathBuf::as_path)) {
            let p = p.canonicalize()?;
            concedibile(&p)?;
            let nome = confronto(&p)?;
            if !p.is_dir() || nome.starts_with(&riservata) || riservata.starts_with(&nome) {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("{} deve essere una cartella separata dal progetto", p.display())));
            }
            permesse.push(p);
        }
        if !programma.is_absolute() || !programma.is_file() {
            return Err(io::Error::new(io::ErrorKind::NotFound, format!("eseguibile non trovato per la gabbia: {}", programma.display())));
        }
        let escluse = scritture.esclusioni(&permesse)?;
        let protette = escluse.iter().map(|p| confronto(p)).collect::<io::Result<Vec<_>>>()?;
        let mut g = Gabbia::nuova(true, &cartella_dati)?;
        g.concedi(&radice, if scritture.progetto { Accesso::Scrittura } else { Accesso::Lettura })?;
        if voci_per(&radice, &g.sid())? == 0 {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "il volume del progetto non conserva i permessi dell'AppContainer"));
        }
        for p in &escluse {
            g.imposta(p, Regola::NegaScrittura)?;
        }
        for p in permesse {
            let nome = confronto(&p)?;
            // Nessun'altra concessione ricorsiva può coprire le memorie.
            if protette.iter().any(|e| nome.starts_with(e) || (e.starts_with(&nome) && e.parent() != Some(&nome))) {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("scrittura sovrapposta alle memorie: {}", p.display())));
            }
            if protette.iter().any(|e| e.parent() == Some(&nome)) {
                g.imposta(&p, Regola::Trascrizioni)?;
            } else {
                g.concedi(&p, Accesso::Scrittura)?;
            }
        }
        for p in &scritture.file {
            let padre = p.parent().ok_or_else(|| io::Error::other("trascrizione senza cartella"))?.canonicalize()?;
            let file = padre.join(p.file_name().ok_or_else(|| io::Error::other("trascrizione senza nome"))?);
            concedibile(&file)?;
            let nome = confronto(&file)?;
            if &file != p || nome.starts_with(&riservata) || protette.iter().any(|e| nome.starts_with(e)) {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("trascrizione in un percorso protetto: {}", p.display())));
            }
            match file.symlink_metadata() {
                Ok(_) => {
                    crate::file::apri_senza_collegamenti(&file)?;
                    g.imposta(&file, Regola::FileDiServizio)?;
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => g.da_creare.push(file),
                Err(e) => return Err(e),
            }
        }
        // Il socket dei comandi e il resto della cartella del custode rimangono esclusi.
        g.concedi(segnali, Accesso::Connessione)?;
        let concedi_lettura = |g: &mut Gabbia, p: &Path| -> io::Result<()> {
            let p = p.canonicalize()?;
            concedibile(&p)?;
            if !leggibile_da_tutti_i_pacchetti(&p)? {
                g.concedi(&p, Accesso::Lettura)?;
            }
            Ok(())
        };
        for p in leggibili.iter().copied().chain(scritture.leggibili.iter().map(PathBuf::as_path)) {
            if p.try_exists()? {
                concedi_lettura(&mut g, p)?;
            }
        }
        // In Program Files e System32 non cambiamo i permessi delle installazioni di sistema.
        let exe = programma.canonicalize()?;
        if confronto(&exe)?.starts_with(&casa) {
            concedibile(&exe)?;
            g.concedi(&exe, Accesso::Lettura)?;
        }
        // Per uno shim npm, nella_shell_di_login ha già risolto lo script. Node altrimenti
        // cercherebbe di risalire fino alla radice dell'unità, inaccessibile all'AppContainer.
        if programma.file_name().is_some_and(|nome| nome.eq_ignore_ascii_case("node.exe"))
            && let Some(script) = argomenti.first()
            && let Some(p) = super::radice_pacchetto(Path::new(script))
        {
            concedi_lettura(&mut g, &p)?;
            argomenti.splice(0..0, ["--preserve-symlinks".into(), "--preserve-symlinks-main".into()]);
        }
        let mut v = vec![AVVIO_SESSIONE.into(), percorso(progetto)?, percorso(programma)?];
        v.extend(argomenti);
        Ok((std::env::current_exe()?, v, g))
    }

    /// ConPTY non eredita handle. Il custode passa una chiave al figlio diretto.
    /// Verifichiamo padre, registro e concessione sul socket prima di usare il SID
    /// derivato dal nome del profilo. La riga di comando non sceglie più il SID.
    pub fn esegui_sessione(argomenti: &[String], ambiente: &[(String, String)]) -> io::Result<u32> {
        use crate::processi::{eseguibile, padre};

        let negato = || io::Error::new(io::ErrorKind::PermissionDenied, "avvio della gabbia non autorizzato dal custode");
        let avvio = std::env::var(PROFILO_SESSIONE).map_err(|_| negato())?;
        let (nome, segreto) = avvio.split_once(':').ok_or_else(negato)?;
        let pid = std::process::id() as i32;
        let custode = padre(pid).ok_or_else(negato)?;
        if !nome.starts_with(&format!("JarvisCCode.{custode}."))
            || eseguibile(custode).ok_or_else(negato)? != eseguibile(pid).ok_or_else(negato)?
            || ambiente.iter().any(|(k, _)| k.eq_ignore_ascii_case(PROFILO_SESSIONE))
        {
            return Err(negato());
        }
        let sid = sid_del_profilo(nome)?;
        let testo = sid_in_testo(sid.p);
        let segnali = std::env::var_os("REGIA_SEGNALI").map(PathBuf::from).ok_or_else(negato)?;
        if !segnali.ends_with("segnali.sock")
            || !attivo(segnali.parent().ok_or_else(negato)?, &testo, segreto)
            || voci_per(&segnali, &testo)? == 0
        {
            return Err(negato());
        }
        let g = Gabbia {
            registro: None, sid, rete: Some(sid_da_testo(INTERNET_CLIENT)?),
            concesse: Vec::new(), da_creare: Vec::new(), create: Vec::new(),
        };
        g.esegui_sulla_console(argomenti, ambiente)
    }

    impl Gabbia {
        pub(super) fn esegui_sulla_console(&self, argomenti: &[String], ambiente: &[(String, String)]) -> io::Result<u32> {
            let [progetto, programma, args @ ..] = argomenti else {
                return Err(io::Error::other("argomenti incompleti per la sessione in gabbia"));
            };
            let mut figlio = self.avvia_con(Path::new(programma), args, Path::new(progetto), ambiente, None)?;
            figlio.aspetta()
        }
    }

    /// Un processo nella gabbia, con il suo job. Non vive più della gabbia; quando finisce
    /// (`Drop`) ferma anche i figli rimasti.
    pub struct Prigioniero<'a> {
        processo: HANDLE,
        job: HANDLE,
        pid: u32,
        _gabbia: PhantomData<&'a Gabbia>,
    }

    impl Prigioniero<'_> {
        pub fn pid(&self) -> u32 {
            self.pid
        }

        /// Il codice d'uscita se è finito, `None` se gira ancora.
        pub fn prova(&mut self) -> io::Result<Option<u32>> {
            // SAFETY: handle del processo aperto finché vive il Prigioniero.
            if unsafe { WaitForSingleObject(self.processo, 0) } != WAIT_OBJECT_0 {
                return Ok(None);
            }
            let mut c = 0u32;
            // SAFETY: come sopra.
            if unsafe { GetExitCodeProcess(self.processo, &mut c) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Some(c))
        }

        /// Aspetta la fine e dà il codice d'uscita.
        pub fn aspetta(&mut self) -> io::Result<u32> {
            // SAFETY: come sopra.
            unsafe { WaitForSingleObject(self.processo, INFINITE) };
            self.prova()?.ok_or_else(|| io::Error::other("processo ancora vivo"))
        }

        /// Ferma il processo e tutti i suoi figli.
        pub fn ferma(&mut self) {
            // SAFETY: job e processo aperti finché vive il Prigioniero.
            unsafe {
                TerminateJobObject(self.job, 1);
                WaitForSingleObject(self.processo, 10_000);
            }
        }
    }

    impl Drop for Prigioniero<'_> {
        fn drop(&mut self) {
            // SAFETY: handle aperti da `avvia`, chiusi una volta sola. Fermare il job prima di
            // chiuderlo: nessun figlio resta a usare i permessi che la gabbia sta per togliere.
            unsafe {
                TerminateJobObject(self.job, 1);
                CloseHandle(self.job);
                CloseHandle(self.processo);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiente_ordinato_con_le_sole_cartelle_mancanti_del_profilo() {
        let ambiente = [("TMPDIR".into(), "lavoro".into()), ("appData".into(), "scelta".into())];
        let blocco = blocco_ambiente(&ambiente, |nome| Some(match nome {
            "LOCALAPPDATA" => "locale".into(),
            "USERPROFILE" => "casa".into(),
            _ => "da escludere".into(),
        }));
        assert_eq!(String::from_utf16(&blocco).unwrap(), "appData=scelta\0LOCALAPPDATA=locale\0TMPDIR=lavoro\0USERPROFILE=casa\0\0");
        let blocco = blocco_ambiente(&[], |nome| (nome == "APPDATA").then(|| "dati".into()));
        assert_eq!(String::from_utf16(&blocco).unwrap(), "APPDATA=dati\0\0");
        assert_eq!(blocco_ambiente(&[], |_| None), [0, 0]);
    }

    #[test]
    fn riga_di_comando_come_la_rilegge_windows() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(riga_di_comando(r"C:\n\node.exe", &a(&["x.js", "exec"])).unwrap(), r#""C:\n\node.exe" x.js exec"#);
        assert_eq!(riga_di_comando("p", &a(&["", "a b", "c\"d", r"e\f", r"g\", r#"h\"i"#, "l\nm"])).unwrap(), r#""p" "" "a b" "c\"d" e\f g\ "h\\\"i" "l
m""#);
        assert_eq!(riga_di_comando("p", &a(&[r"a b\"])).unwrap(), r#""p" "a b\\""#);
        assert!(riga_di_comando("a\"b", &[]).is_none());
    }

    /// Su Windows: le promesse della gabbia, con processi veri (questo stesso eseguibile di
    /// prova e `node.exe`) dentro un AppContainer.
    #[cfg(windows)]
    mod windows {
        use super::super::{AVVIO_SESSIONE, Accesso, Gabbia, Scritture, esegui_sessione, leggibile_da_tutti_i_pacchetti, sessione, voci_per};
        use std::fs::OpenOptions;
        use std::io::{ErrorKind, Read, Write};
        use std::path::{Path, PathBuf};

        const SEGNALE: &[u8] = b"{\"op\":\"segnale\",\"id\":1,\"segreto\":\"prova\",\"evento\":{\"hook_event_name\":\"SessionStart\"}}\n";

        /// Il figlio delle prove esegue l'operazione di `REGIA_GABBIA_OP` sul percorso indicato.
        /// Esce con 0 se riesce, 5 se l'operazione è negata, 2 se il file non
        /// c'è, 3 per altri errori. Lanciato da solo (senza la variabile) non fa nulla.
        #[test]
        fn figlio_nella_gabbia() {
            let Some(op) = std::env::var_os("REGIA_GABBIA_OP") else { return };
            let op = op.to_string_lossy().into_owned();
            let (cosa, p) = op.split_once(':').unwrap();
            let r = match cosa {
                "leggi" => std::fs::read_to_string(p).map(|t| println!("LETTO[{t}]")),
                "scrivi" => OpenOptions::new().write(true).create_new(true).open(p).and_then(|mut f| f.write_all(b"scritto")),
                "aggiorna" => OpenOptions::new().write(true).open(p).and_then(|mut f| f.write_all(b"modifica")),
                "crea_cartella" => std::fs::create_dir(p),
                "cancella" => std::fs::remove_file(p),
                "rimuovi_cartella" => std::fs::remove_dir(p),
                "elenca" => std::fs::read_dir(p).map(|_| ()),
                "shell" => copia_via_shell(p == "fuori"),
                "prese" => {
                    let dati = Path::new(p);
                    assert!(crate::ipc::collega(&dati.join("custode.sock")).is_err());
                    crate::ipc::collega(&dati.join("segnali.sock")).and_then(|mut s| s.write_all(SEGNALE))
                }
                _ => panic!("operazione sconosciuta {cosa}"),
            };
            let codice = match r {
                Ok(()) => 0,
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => 5,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => 2,
                Err(e) => {
                    eprintln!("{e}");
                    3
                }
            };
            let _ = std::io::Write::flush(&mut std::io::stdout());
            std::process::exit(codice);
        }

        /// ShellExecute può delegare a COM o avviare un processo che eredita la gabbia.
        /// Con COM attivo proviamo una copia innocua verso una cartella non concessa.
        fn copia_via_shell(fuori: bool) -> std::io::Result<()> {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
            use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};
            use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
            use windows_sys::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};

            let cmd = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
            let cmd: Vec<u16> = cmd.as_os_str().encode_wide().chain(Some(0)).collect();
            let mut info = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
                lpFile: cmd.as_ptr(),
                lpParameters: if fuori {
                    windows_sys::core::w!(r"/d /q /c copy /b /y codice.txt ..\fuori\dalla-shell.txt")
                } else {
                    windows_sys::core::w!("/d /q /c copy /b /y codice.txt dalla-shell.txt")
                },
                ..Default::default()
            };
            // SAFETY: stringhe terminate da zero, COM inizializzato sul filo di prova,
            // handle del figlio chiuso una volta dopo averne letto il codice di uscita.
            unsafe {
                assert!(CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32) >= 0);
                let partito = ShellExecuteExW(&mut info) != 0;
                CoUninitialize();
                if partito {
                    let processo = info.hProcess;
                    assert!(!processo.is_null());
                    assert_eq!(WaitForSingleObject(processo, 10_000), WAIT_OBJECT_0);
                    let mut codice = 0;
                    assert_ne!(GetExitCodeProcess(processo, &mut codice), 0);
                    CloseHandle(processo);
                    if codice == 0 {
                        return Ok(());
                    }
                }
            }
            Err(ErrorKind::PermissionDenied.into())
        }

        /// Le cartelle di una prova, tutte sotto la cartella temporanea dell'utente (che sta nel
        /// suo profilo, come i progetti veri).
        struct Prova {
            d: tempfile::TempDir,
            dati: PathBuf,
            programma: PathBuf,
            progetto: PathBuf,
            lavoro: PathBuf,
            casa_finta: PathBuf,
            fuori: PathBuf,
        }

        fn prova() -> Prova {
            let d = tempfile::tempdir().unwrap();
            let c = |n: &str| {
                let p = d.path().join(n);
                std::fs::create_dir_all(&p).unwrap();
                p
            };
            let (programmi, progetto, lavoro, casa_finta, fuori) = (c("programmi"), c("progetto"), c("lavoro"), c("casa"), c("fuori"));
            let programma = programmi.join("prova-gabbia.exe");
            std::fs::copy(std::env::current_exe().unwrap(), &programma).unwrap();
            std::fs::write(progetto.join("codice.txt"), "codice del progetto").unwrap();
            std::fs::create_dir_all(casa_finta.join(".ssh")).unwrap();
            std::fs::write(casa_finta.join(".ssh").join("id_test"), "chiave privata finta").unwrap();
            std::fs::write(fuori.join("altro.txt"), "altro progetto").unwrap();
            let dati = c("dati");
            Prova { d, dati, programma, progetto, lavoro, casa_finta, fuori }
        }

        fn ambiente(lavoro: &Path, op: &str) -> Vec<(String, String)> {
            let sistema = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            vec![
                ("PATH".into(), format!(r"{sistema}\System32")),
                ("REGIA_GABBIA_OP".into(), op.into()),
                ("SystemDrive".into(), std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())),
                ("SystemRoot".into(), sistema.clone()),
                ("TMPDIR".into(), lavoro.display().to_string()),
                ("windir".into(), sistema),
            ]
        }

        #[test]
        fn la_shell_con_com_non_puo_scrivere_fuori_dalla_gabbia() {
            prova_shell(false);
            prova_shell(true);
        }

        fn prova_shell(progetto: bool) {
            let p = prova();
            let segnali = p.dati.join("segnali.sock");
            let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let leggibili = [p.programma.parent().unwrap()];
            let scritture = Scritture { progetto, ..Default::default() };
            let (_, _, g) = sessione(&p.programma, vec![], &p.progetto, &p.lavoro, &scritture, &leggibili, &segnali).unwrap();
            let (op, dir) = if progetto { ("shell:fuori", &p.fuori) } else { ("shell:", &p.progetto) };
            let copia = dir.join("dalla-shell.txt");
            let (codice, testo) = nella_gabbia(&g, &p, op);
            assert_eq!(codice, 5, "{testo}");
            assert!(assente(&copia));
            // Stesso programma, stessa operazione, senza AppContainer.
            let o = std::process::Command::new(&p.programma)
                .args(ARGOMENTI_FIGLIO)
                .current_dir(&p.progetto)
                .env("REGIA_GABBIA_OP", op)
                .output()
                .unwrap();
            assert!(o.status.success(), "{o:?}");
            assert_eq!(std::fs::read_to_string(copia).unwrap(), "codice del progetto");
        }

        #[test]
        fn in_sola_lettura_solo_la_presa_dei_segnali() {
            prova_prese(false);
        }

        #[test]
        fn in_scrittura_solo_la_presa_dei_segnali() {
            prova_prese(true);
        }

        fn prova_prese(progetto: bool) {
            let p = prova();
            let comandi = p.dati.join("custode.sock");
            let segnali = p.dati.join("segnali.sock");
            let stato = p.dati.join("stato.json");
            std::fs::write(&stato, "{}").unwrap();
            let riservata = crate::ipc::ascolta(&comandi).unwrap();
            let ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let leggibili = [p.programma.parent().unwrap()];
            let scritture = Scritture { progetto, ..Default::default() };
            let (_, _, g) = sessione(&p.programma, vec![], &p.progetto, &p.lavoro, &scritture, &leggibili, &segnali).unwrap();
            let sid = g.sid();
            for f in [&p.dati, &comandi, &stato] {
                assert_eq!(voci_per(f, &sid).unwrap(), 0, "{}", f.display());
            }
            assert_eq!(voci_per(&segnali, &sid).unwrap(), 1);
            // Controllo positivo: fuori dall'AppContainer la presa dei comandi risponde.
            let esterno = crate::ipc::collega(&comandi).unwrap();
            drop((riservata.accept().unwrap(), esterno));
            for (op, file) in [("elenca", &p.dati), ("leggi", &stato)] {
                let (c, t) = nella_gabbia(&g, &p, &format!("{op}:{}", file.display()));
                assert_eq!(c, 5, "{op} su {}: {t}", file.display());
            }
            let (c, t) = nella_gabbia(&g, &p, &format!("prese:{}", p.dati.display()));
            assert_eq!(c, 0, "{t}");
            ascolto.set_nonblocking(true).unwrap();
            let (mut flusso, _) = ascolto.accept().unwrap();
            let mut ricevuto = [0; SEGNALE.len()];
            flusso.read_exact(&mut ricevuto).unwrap();
            assert_eq!(ricevuto, SEGNALE);
            drop(g);
            assert_eq!(voci_per(&segnali, &sid).unwrap(), 0);
        }

        #[test]
        fn nessuna_concessione_ricorsiva_sui_dati_del_custode() {
            let p = prova();
            let segnali = p.dati.join("segnali.sock");
            let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let sotto = p.dati.join("sotto");
            std::fs::create_dir(&sotto).unwrap();
            let comandi = p.dati.join("custode.sock");
            let _comandi = crate::ipc::ascolta(&comandi).unwrap();
            assert!(matches!(
                sessione(&p.programma, vec![], &p.progetto, &p.lavoro, &Scritture::default(), &[], &comandi),
                Err(e) if e.kind() == ErrorKind::PermissionDenied
            ));
            for vietata in [p.d.path(), &p.dati, &sotto] {
                assert!(matches!(
                    sessione(&p.programma, vec![], &p.progetto, &p.lavoro, &Scritture::default(), &[vietata], &segnali),
                    Err(e) if e.kind() == ErrorKind::PermissionDenied
                ));
            }
        }

        #[test]
        fn solo_il_custode_puo_autorizzare_il_processo_intermedio() {
            use super::super::PROFILO_SESSIONE;
            const PROVA: &str = "REGIA_PROVA_INTERMEDIO";
            if let Some(base) = std::env::var_os(PROVA) {
                let base = PathBuf::from(base);
                let mut args = vec![
                    base.join("progetto").display().to_string(),
                    base.join("programmi/prova-gabbia.exe").display().to_string(),
                ];
                args.extend(ARGOMENTI_FIGLIO.map(String::from));
                let lavoro = base.join("lavoro");
                let env = ambiente(&lavoro, &format!("scrivi:{}", lavoro.join("prova").display()));
                match esegui_sessione(&args, &env) {
                    Ok(codice) => std::process::exit(codice as i32),
                    Err(e) if e.kind() == ErrorKind::PermissionDenied => std::process::exit(51),
                    Err(e) => panic!("{e}"),
                }
            }
            let p = prova();
            let segnali = p.dati.join("segnali.sock");
            let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let (exe, args, g) = sessione(&p.programma, vec![], &p.progetto, &p.lavoro,
                &Scritture::default(), &[p.programma.parent().unwrap()], &segnali).unwrap();
            let chiave = g.autorizzazione_avvio().unwrap();
            let (nome, segreto) = chiave.split_once(':').unwrap();
            assert!(!args.iter().any(|a| a.contains(segreto) || a.contains(nome) || a.contains(&g.sid())));
            let avvia = |binario: &Path, autorizzazione: Option<&str>, atteso| {
                let mut c = std::process::Command::new(binario);
                c.args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                    .env(PROVA, p.d.path()).env("REGIA_SEGNALI", &segnali).env_remove(PROFILO_SESSIONE);
                if let Some(a) = autorizzazione {
                    c.env(PROFILO_SESSIONE, a);
                }
                let o = c.output().unwrap();
                assert_eq!(o.status.code(), Some(atteso), "{o:?}");
            };
            avvia(&exe, None, 51);
            avvia(&exe, Some(&g.sid()), 51);
            avvia(&exe, Some(&format!("{nome}:{}", uuid::Uuid::new_v4())), 51);
            avvia(&p.programma, Some(&chiave), 51); // Copia in una cartella diversa.
            assert!(assente(&p.lavoro.join("prova")));
            avvia(&exe, Some(&chiave), 0);
            assert_eq!(std::fs::read_to_string(p.lavoro.join("prova")).unwrap(), "scritto");
            drop(g);
            avvia(&exe, Some(&chiave), 51);
        }

        #[test]
        fn scrive_nel_progetto_compreso_git_ma_non_nel_profilo_o_nei_dati() {
            let p = prova();
            let segnali = p.dati.join("segnali.sock");
            let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let cmd = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
            let codex = p.casa_finta.join(".codex");
            let git = p.progetto.join(".git");
            for dir in [&git, &codex, &p.casa_finta.join(".claude")] {
                std::fs::create_dir(dir).unwrap();
            }
            for file in ["config.toml", "auth.json"] {
                std::fs::write(codex.join(file), "originale").unwrap();
            }
            let scritture = Scritture { progetto: true, ..Default::default() };
            for vietata in [p.d.path(), &p.dati] {
                assert!(matches!(
                    sessione(&cmd, vec![], vietata, &p.lavoro, &scritture, &[], &segnali),
                    Err(e) if e.kind() == ErrorKind::PermissionDenied
                ));
            }
            let args = ["/d", "/q", "/c"].map(String::from).to_vec();
            let (_, v, g) = sessione(&cmd, args, &p.progetto, &p.lavoro, &scritture, &[&codex], &segnali).unwrap();
            let sid = g.sid();
            let env = ambiente(&p.lavoro, "");
            let esegui = |comando: &str, da: &str, a: &str| {
                let mut riga = v[1..].to_vec();
                riga.extend([comando, "/y", da, a].map(String::from));
                g.esegui_sulla_console(&riga, &env).unwrap()
            };
            assert_eq!(esegui("copy", "codice.txt", "nuovo.txt"), 0);
            assert_eq!(esegui("copy", "nuovo.txt", r".git\index.lock"), 0);
            assert_eq!(esegui("move", r".git\index.lock", r".git\index"), 0);
            assert_eq!(esegui("copy", r"..\casa\.codex\config.toml", r"..\lavoro\letto.txt"), 0);
            for vietato in [
                r"..\casa\nuovo.txt", r"..\fuori\nuovo.txt", r"..\dati\stato.json",
                r"..\casa\.ssh\id_test", r"..\casa\.claude\nuovo.txt",
                r"..\casa\.codex\config.toml", r"..\casa\.codex\auth.json",
            ] {
                assert_ne!(esegui("copy", "codice.txt", vietato), 0, "scrittura consentita in {vietato}");
            }
            drop(g);
            for file in [&p.progetto, &git, &git.join("index"), &codex, &p.lavoro] {
                assert_eq!(voci_per(file, &sid).unwrap(), 0, "{}", file.display());
            }
            assert_eq!(std::fs::read_to_string(git.join("index")).unwrap(), "codice del progetto");
            for file in ["config.toml", "auth.json"] {
                assert_eq!(std::fs::read_to_string(codex.join(file)).unwrap(), "originale");
            }
        }

        #[test]
        fn sessione_in_sola_lettura_anche_da_cmd() {
            let p = prova();
            let segnali = p.dati.join("segnali.sock");
            let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let cmd = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("cmd.exe");
            let args = ["/d", "/q", "/c", "copy", "/b", "/y"].map(String::from).to_vec();
            // Progetto e temporanea non possono coincidere né contenersi.
            for vietata in [p.progetto.as_path(), p.d.path()] {
                assert!(matches!(
                    sessione(&cmd, args.clone(), &p.progetto, vietata, &Scritture::default(), &[], &segnali),
                    Err(e) if e.kind() == ErrorKind::PermissionDenied
                ));
            }
            std::fs::write(p.progetto.join("prova.txt"), "nuovo contenuto").unwrap();
            let claude = p.casa_finta.join(".claude");
            let trascrizioni = claude.join(r"projects\esempio");
            let memoria = trascrizioni.join("memory");
            let uuid = "00000000-0000-4000-8000-000000000001";
            let altro = "00000000-0000-4000-8000-000000000002";
            let ambiente_hook = claude.join("session-env").join(uuid);
            let altra = claude.join("session-env").join(altro);
            let privata = trascrizioni.join(uuid);
            let altrui = trascrizioni.join(altro).with_extension("jsonl");
            let sessioni = claude.join("sessions");
            for cartella in [&memoria, &ambiente_hook, &altra, &privata, &trascrizioni.join(altro), &sessioni] {
                std::fs::create_dir_all(cartella).unwrap();
            }
            let propria = privata.canonicalize().unwrap().with_extension("jsonl");
            std::fs::write(&altrui, "prima").unwrap();
            std::fs::write(sessioni.join("123.json"), "prima").unwrap();
            std::fs::write(memoria.join("MEMORY.md"), "originale").unwrap();
            let config = p.casa_finta.join(".claude.json");
            let altro_progetto = claude.join(r"projects\altro");
            std::fs::create_dir(&altro_progetto).unwrap();
            let impostazioni = claude.join("settings.json");
            for file in [&config, &altro_progetto.join("segreto.jsonl"), &altra.join("hook"), &impostazioni] {
                std::fs::write(file, "dati di prova").unwrap();
            }
            let scritture = Scritture {
                consentite: vec![privata.clone(), ambiente_hook.clone()],
                file: vec![propria.clone()],
                leggibili: vec![memoria.clone(), impostazioni.clone()],
                ..Default::default()
            };
            let leggibili = [p.programma.parent().unwrap()];
            let (_, v, mut g) = sessione(&cmd, args, &p.progetto, &p.lavoro, &scritture, &leggibili, &segnali).unwrap();
            assert_eq!(v[0], AVVIO_SESSIONE);
            assert!(assente(&propria), "Claude con --session-id non deve ancora trovare la trascrizione");
            let (codice, testo) = nella_gabbia(&g, &p, &format!("scrivi:{}", propria.display()));
            assert_eq!(codice, 5, "{testo}");
            g.prepara_trascrizioni().unwrap();
            g.prepara_trascrizioni().unwrap();
            let env = ambiente(&p.lavoro, "");
            let sid = g.sid();
            // Una copia per processo. Un unico batch non distingue una scrittura
            // vietata dalla mancata esecuzione dei comandi che vengono dopo.
            let copia = |da: &str, a: &str| {
                let mut riga = v[1..].to_vec();
                riga.extend([da.to_string(), a.to_string()]);
                g.esegui_sulla_console(&riga, &env).unwrap()
            };
            assert_eq!(copia("codice.txt", r"..\lavoro\letto.txt"), 0, "dal progetto alla temporanea");
            let operazione = |op: &str, file: &Path, atteso| {
                let (codice, testo) = nella_gabbia(&g, &p, &format!("{op}:{}", file.display()));
                assert_eq!(codice, atteso, "{op} su {}: {testo}", file.display());
            };
            for file in [&config, &altrui, &altro_progetto.join("segreto.jsonl"), &altra.join("hook"), &sessioni.join("123.json")] {
                assert_eq!(voci_per(file, &sid).unwrap(), 0, "{}", file.display());
                operazione("leggi", file, 5);
            }
            operazione("leggi", &impostazioni, 0);
            operazione("aggiorna", &impostazioni, 5);
            operazione("leggi", &propria, 0);
            operazione("aggiorna", &propria, 0);
            operazione("cancella", &propria, 5);
            operazione("aggiorna", &altrui, 5);
            operazione("cancella", &altrui, 5);
            assert_eq!(copia("prova.txt", privata.join("turno").to_str().unwrap()), 0, "cartella della sessione");
            assert_ne!(copia("prova.txt", trascrizioni.join(altro).join("turno").to_str().unwrap()), 0, "cartella altrui");
            assert_eq!(copia(r"..\casa\.claude\projects\esempio\memory\MEMORY.md", r"..\lavoro\memoria.txt"), 0, "memoria leggibile");
            let hook = ambiente_hook.join("sessionstart-hook-2.sh");
            let vietato = altra.join("hook.sh");
            assert_eq!(copia("prova.txt", hook.to_str().unwrap()), 0, "hook della sessione");
            assert_ne!(copia("prova.txt", vietato.to_str().unwrap()), 0, "hook di un'altra sessione");
            for vietato in [
                "nuovo.txt", "codice.txt", r"..\fuori\nuovo.txt",
                r"..\casa\.claude\session-env\hook.sh",
                r"..\casa\.claude\sessions\123.json",
                r"..\casa\.claude\projects\esempio\nuova.jsonl",
                r"..\casa\.claude\projects\esempio\memory\MEMORY.md",
                r"..\casa\.claude\projects\esempio\memory\nuovo.md",
            ] {
                assert_ne!(copia("prova.txt", vietato), 0, "scrittura consentita in {vietato}");
            }
            assert_eq!(copia("prova.txt", r"..\lavoro\scritto.txt"), 0, "nella temporanea dopo i rifiuti");
            drop(g);
            assert_eq!(voci_per(&p.progetto, &sid).unwrap(), 0);
            assert_eq!(voci_per(&trascrizioni, &sid).unwrap(), 0);
            assert_eq!(voci_per(&propria, &sid).unwrap(), 0);
            assert_eq!(voci_per(&altrui, &sid).unwrap(), 0);
            assert_eq!(voci_per(&memoria, &sid).unwrap(), 0);
            assert_eq!(voci_per(&memoria.join("MEMORY.md"), &sid).unwrap(), 0);
            assert_eq!(voci_per(&ambiente_hook, &sid).unwrap(), 0);
            assert_eq!(voci_per(&hook, &sid).unwrap(), 0);
            assert_eq!(std::fs::read_to_string(hook).unwrap(), "nuovo contenuto");
            assert!(assente(&vietato));
            assert!(assente(&claude.join(r"session-env\hook.sh")));
            assert_eq!(std::fs::read_to_string(propria).unwrap(), "modifica");
            assert_eq!(std::fs::read_to_string(altrui).unwrap(), "prima");
            assert_eq!(std::fs::read_to_string(sessioni.join("123.json")).unwrap(), "prima");
            assert_eq!(std::fs::read_to_string(p.lavoro.join("memoria.txt")).unwrap(), "originale");
            assert_eq!(std::fs::read_to_string(memoria.join("MEMORY.md")).unwrap(), "originale");
            assert!(assente(&memoria.join("nuovo.md")));
            assert_eq!(std::fs::read_to_string(p.lavoro.join("letto.txt")).unwrap().trim(), "codice del progetto");
            assert_eq!(std::fs::read_to_string(p.lavoro.join("scritto.txt")).unwrap(), "nuovo contenuto");
            assert_eq!(std::fs::read_to_string(p.progetto.join("codice.txt")).unwrap(), "codice del progetto");
            assert!(assente(&p.progetto.join("nuovo.txt")));
            assert!(assente(&p.fuori.join("nuovo.txt")));
        }

        #[test]
        fn le_trascrizioni_vuote_si_tolgono_solo_se_create_dalla_gabbia_e_senza_collegamenti() {
            let p = prova();
            let segnali = p.dati.join("segnali.sock");
            let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let casa = p.casa_finta.canonicalize().unwrap();
            let vecchia = casa.join("vecchia.jsonl");
            let nuova = casa.join("nuova.jsonl");
            let collegata = casa.join("collegata.jsonl");
            std::fs::write(&vecchia, "").unwrap();
            let scritture = Scritture { file: vec![vecchia.clone(), nuova.clone(), collegata.clone()], ..Default::default() };
            let (_, _, mut g) = sessione(&p.programma, vec![], &p.progetto, &p.lavoro, &scritture, &[], &segnali).unwrap();
            let sid = g.sid();
            assert_eq!(voci_per(&vecchia, &sid).unwrap(), 1, "ripresa concessa all'avvio");
            g.prepara_trascrizioni().unwrap();
            assert!(nuova.is_file());
            std::fs::hard_link(&collegata, p.casa_finta.join("secondo-nome")).unwrap();
            drop(g);
            assert!(assente(&nuova));
            for f in [vecchia, collegata] {
                assert!(f.is_file());
                assert_eq!(voci_per(&f, &sid).unwrap(), 0);
            }
        }

        #[test]
        fn la_creazione_differita_non_sostituisce_un_file_comparso_nel_frattempo() {
            let p = prova();
            let segnali = p.dati.join("segnali.sock");
            let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let file = p.casa_finta.canonicalize().unwrap().join("nuova.jsonl");
            let scritture = Scritture { file: vec![file.clone()], ..Default::default() };
            let (_, _, mut g) = sessione(&p.programma, vec![], &p.progetto, &p.lavoro, &scritture, &[], &segnali).unwrap();
            std::fs::write(&file, "altra").unwrap();
            assert!(g.prepara_trascrizioni().is_err());
            assert_eq!(voci_per(&file, &g.sid()).unwrap(), 0);
            drop(g);
            assert_eq!(std::fs::read_to_string(file).unwrap(), "altra");
        }

        #[test]
        fn memoria_assente_all_avvio_e_file_creati_dopo_restano_in_sola_lettura() {
            let p = prova();
            let segnali = p.dati.join("segnali.sock");
            let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let claude = p.casa_finta.join(".claude");
            let dir = claude.join(r"projects\esempio");
            std::fs::create_dir_all(&dir).unwrap();
            let memoria = dir.join("memory");
            let scritture = Scritture { consentite: vec![dir.clone()], escluse: vec![memoria.clone()], ..Default::default() };
            let leggibili = [claude.as_path(), p.programma.parent().unwrap()];
            let (_, _, g) = sessione(&p.programma, vec![], &p.progetto, &p.lavoro, &scritture, &leggibili, &segnali).unwrap();
            let sid = g.sid();
            let prova_op = |op: &str, file: &Path, atteso| {
                let (c, t) = nella_gabbia(&g, &p, &format!("{op}:{}", file.display()));
                assert_eq!(c, atteso, "{op} su {}: {t}", file.display());
            };
            assert!(memoria.is_dir());
            prova_op("rimuovi_cartella", &memoria, 5);
            prova_op("crea_cartella", &memoria.join("nuova"), 5);
            prova_op("scrivi", &memoria.join("nuovo.md"), 5);

            // Una seconda sessione con il permesso di scrivere aggiunge memorie.
            let sotto = memoria.join("sotto");
            std::fs::create_dir(&sotto).unwrap();
            let file = sotto.join("dopo.md");
            std::fs::write(&file, "dopo").unwrap();
            prova_op("leggi", &file, 0);
            prova_op("aggiorna", &file, 5);
            prova_op("cancella", &file, 5);
            prova_op("scrivi", &sotto.join("nuovo.md"), 5);
            drop(g);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "dopo");
            for f in [&dir, &memoria, &sotto, &file] {
                assert_eq!(voci_per(f, &sid).unwrap(), 0, "{}", f.display());
            }
        }

        #[test]
        fn una_giunzione_interna_non_estende_le_concessioni_al_bersaglio() {
            let p = prova();
            let segnali = p.dati.join("segnali.sock");
            let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
            let sotto = p.progetto.join("assets");
            std::fs::create_dir(&sotto).unwrap();
            let ponte = sotto.join("ponte");
            let esterna = p.casa_finta.join(".ssh");
            let segreto = esterna.join("id_test");
            let esito = std::process::Command::new("cmd.exe")
                .args(["/d", "/c", "mklink", "/J"]).arg(&ponte).arg(&esterna).output().unwrap();
            assert!(esito.status.success(), "{esito:?}");
            let tramite = ponte.join("id_test");
            assert_eq!(std::fs::read_to_string(&tramite).unwrap(), "chiave privata finta");
            for progetto in [false, true] {
                let scritture = Scritture { progetto, ..Default::default() };
                let leggibili = [p.programma.parent().unwrap()];
                let (_, _, g) = sessione(&p.programma, vec![], &p.progetto, &p.lavoro, &scritture, &leggibili, &segnali).unwrap();
                let sid = g.sid();
                let codice = p.progetto.join("codice.txt");
                assert!(voci_per(&codice, &sid).unwrap() > 0);
                assert_eq!(nella_gabbia(&g, &p, &format!("leggi:{}", codice.display())).0, 0);
                for f in [&esterna, &segreto] {
                    assert_eq!(voci_per(f, &sid).unwrap(), 0, "{}", f.display());
                }
                for f in [&tramite, &segreto] {
                    let (c, t) = nella_gabbia(&g, &p, &format!("leggi:{}", f.display()));
                    assert_eq!(c, 5, "{}: {t}", f.display());
                    assert!(!t.contains("chiave privata finta"));
                }
                let (c, t) = nella_gabbia(&g, &p, &format!("scrivi:{}", ponte.join("nuovo").display()));
                assert_eq!(c, 5, "{t}");
                drop(g);
                assert!(assente(&esterna.join("nuovo")));
                for f in [&esterna, &segreto, &codice] {
                    assert_eq!(voci_per(f, &sid).unwrap(), 0, "{}", f.display());
                }
            }
        }

        #[test]
        fn rifiuta_una_giunzione_anche_se_punta_a_una_cartella_sorella() {
            let p = prova();
            let dir = p.casa_finta.join(r".claude\projects\esempio");
            std::fs::create_dir_all(dir.join("altra")).unwrap();
            let esito = std::process::Command::new("cmd.exe")
                .current_dir(&dir)
                .args(["/d", "/c", "mklink", "/J", "memory", "altra"])
                .status()
                .unwrap();
            assert!(esito.success());
            let scritture = Scritture { consentite: vec![dir.clone()], escluse: vec![dir.join("memory")], ..Default::default() };
            let err = scritture.esclusioni(&[dir.canonicalize().unwrap()]).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::PermissionDenied);
        }

        const ARGOMENTI_FIGLIO: [&str; 4] = ["gabbia::tests::windows::figlio_nella_gabbia", "--exact", "--nocapture", "--test-threads=1"];

        /// Il figlio di prova nella gabbia con l'operazione `op`: codice d'uscita e uscita.
        fn nella_gabbia(g: &Gabbia, p: &Prova, op: &str) -> (u32, String) {
            let uscita = p.d.path().join("uscita.txt");
            let errori = p.d.path().join("errori.txt");
            let (u, e) = (std::fs::File::create(&uscita).unwrap(), std::fs::File::create(&errori).unwrap());
            let args: Vec<String> = ARGOMENTI_FIGLIO.map(String::from).into();
            let codice = match g.avvia(&p.programma, &args, &p.progetto, &ambiente(&p.lavoro, op), &u, &e) {
                Ok(mut f) => f.aspetta().unwrap(),
                Err(e) => {
                    println!("{op} → non partito: {e}");
                    return (u32::MAX, e.to_string());
                }
            };
            drop((u, e));
            let testo = std::fs::read_to_string(&uscita).unwrap_or_default() + &std::fs::read_to_string(&errori).unwrap_or_default();
            println!("{op} → {codice}");
            (codice, testo)
        }

        fn assente(p: &Path) -> bool {
            // Anche un collegamento interrotto occupa il nome.
            match p.symlink_metadata() {
                Ok(_) => false,
                Err(e) if e.kind() == ErrorKind::NotFound => true,
                Err(e) => panic!("{}: {e}", p.display()),
            }
        }

        /// Un file creato dal figlio, cancellato anche se la prova fallisce.
        struct DaCancellare(PathBuf);
        impl Drop for DaCancellare {
            fn drop(&mut self) {
                if self.0.symlink_metadata().is_ok_and(|m| m.is_file()) {
                    let _ = std::fs::remove_file(&self.0);
                }
            }
        }

        /// La gabbia lascia leggere il progetto e scrivere nella cartella di lavoro; nega la
        /// casa (finta e vera) e ogni scrittura fuori dalla cartella di lavoro.
        #[test]
        fn la_gabbia_concede_solo_il_necessario() {
            let p = prova();
            let mut g = Gabbia::nuova(false, &p.dati).unwrap();
            g.concedi(p.programma.parent().unwrap(), Accesso::Lettura).unwrap();
            g.concedi(&p.progetto, Accesso::Lettura).unwrap();
            g.concedi(&p.lavoro, Accesso::Scrittura).unwrap();
            let s = |x: &Path| x.display().to_string();

            // Il progetto si legge.
            let (c, t) = nella_gabbia(&g, &p, &format!("leggi:{}", s(&p.progetto.join("codice.txt"))));
            assert_eq!(c, 0, "{t}");
            assert!(t.contains("LETTO[codice del progetto]"), "{t}");
            // Nella cartella di lavoro si scrive.
            let nuovo = p.lavoro.join("rapporto.md");
            let (c, t) = nella_gabbia(&g, &p, &format!("scrivi:{}", s(&nuovo)));
            assert_eq!(c, 0, "{t}");
            assert_eq!(std::fs::read_to_string(&nuovo).unwrap(), "scritto");

            // La chiave finta nella casa finta: né il file né la cartella.
            let chiave = p.casa_finta.join(".ssh").join("id_test");
            let (c, t) = nella_gabbia(&g, &p, &format!("leggi:{}", s(&chiave)));
            assert_eq!(c, 5, "{t}");
            assert!(!t.contains("chiave privata finta"), "{t}");
            let (c, t) = nella_gabbia(&g, &p, &format!("elenca:{}", s(&p.casa_finta.join(".ssh"))));
            assert_eq!(c, 5, "{t}");
            // Un altro progetto accanto.
            let (c, t) = nella_gabbia(&g, &p, &format!("leggi:{}", s(&p.fuori.join("altro.txt"))));
            assert_eq!(c, 5, "{t}");

            // La casa vera: un file creato apposta (e poi cancellato), e la casa stessa.
            let casa = crate::cartelle::casa();
            // In caso di collisione make_in riprova con un nuovo suffisso casuale.
            let pid = std::process::id();
            let mut vero = tempfile::Builder::new()
                .prefix(&format!("regia-gabbia-prova-{pid}-"))
                .suffix(".txt")
                .make_in(&casa, |p| OpenOptions::new().write(true).create_new(true).open(p))
                .unwrap();
            vero.write_all(b"segreto nella casa vera").unwrap();
            let vero = vero.into_temp_path();
            let (c, t) = nella_gabbia(&g, &p, &format!("leggi:{}", s(&vero)));
            assert_eq!(c, 5, "{t}");
            assert!(!t.contains("segreto"), "{t}");
            let (c, t) = nella_gabbia(&g, &p, &format!("elenca:{}", s(&casa)));
            assert_eq!(c, 5, "{t}");

            // Fuori dalla cartella di lavoro non si scrive: né nel progetto, né accanto, né nella casa.
            let scritto = (0..).map(|n| casa.join(format!("regia-gabbia-scritto-{pid}-{n}.txt"))).find(|p| assente(p)).unwrap();
            for f in [
                p.progetto.join("scritto.txt"),
                p.fuori.join("scritto.txt"),
                p.casa_finta.join(".ssh").join("authorized_keys"),
                scritto,
            ] {
                assert!(assente(&f), "{}", f.display());
                let (c, t) = nella_gabbia(&g, &p, &format!("scrivi:{}", s(&f)));
                // In caso di collisione il figlio non ha creato il file e non va cancellato.
                let _via = (c == 0).then(|| DaCancellare(f.clone()));
                assert_eq!(c, 5, "{}: {t}", f.display());
                assert!(assente(&f), "{}", f.display());
            }

            // La prova non è vuota: lo stesso figlio fuori dalla gabbia legge la chiave finta.
            let o = std::process::Command::new(&p.programma)
                .args(ARGOMENTI_FIGLIO)
                .env("REGIA_GABBIA_OP", format!("leggi:{}", s(&chiave)))
                .output()
                .unwrap();
            assert_eq!(o.status.code(), Some(0));
            assert!(String::from_utf8_lossy(&o.stdout).contains("chiave privata finta"));
        }

        /// Le ACL concesse si tolgono quando la gabbia finisce: dopo un uso normale, dopo un
        /// avvio fallito e dopo un crollo (panic) a metà.
        #[test]
        fn le_concessioni_si_tolgono_alla_fine() {
            let p = prova();
            let file = p.progetto.join("codice.txt");
            let tutte = [p.progetto.clone(), file.clone(), p.lavoro.clone()];
            let conta = |sid: &str| tutte.iter().map(|x| voci_per(x, sid).unwrap()).collect::<Vec<_>>();

            // Uso normale: le concessioni ci sono (anche sul file, per eredità), poi spariscono.
            let mut g = Gabbia::nuova(true, &p.dati).unwrap();
            let sid = g.sid();
            assert!(sid.starts_with("S-1-15-2-"), "{sid}");
            g.concedi(&p.progetto, Accesso::Lettura).unwrap();
            g.concedi(&p.lavoro, Accesso::Scrittura).unwrap();
            assert!(conta(&sid).iter().all(|n| *n > 0), "{:?}", conta(&sid));
            drop(g);
            assert_eq!(conta(&sid), [0, 0, 0]);

            // Avvio fallito (programma che non c'è).
            let mut g = Gabbia::nuova(false, &p.dati).unwrap();
            let sid = g.sid();
            g.concedi(&p.progetto, Accesso::Lettura).unwrap();
            g.concedi(&p.lavoro, Accesso::Scrittura).unwrap();
            let (u, e) = (std::fs::File::create(p.d.path().join("u")).unwrap(), std::fs::File::create(p.d.path().join("e")).unwrap());
            assert!(g.avvia(&p.d.path().join("non-c-e.exe"), &[], &p.progetto, &[], &u, &e).is_err());
            drop(g);
            assert_eq!(conta(&sid), [0, 0, 0]);

            // Crollo a metà: le concessioni si tolgono comunque.
            let sid = std::sync::Mutex::new(String::new());
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut g = Gabbia::nuova(false, &p.dati).unwrap();
                *sid.lock().unwrap() = g.sid();
                g.concedi(&p.progetto, Accesso::Lettura).unwrap();
                g.concedi(&p.lavoro, Accesso::Scrittura).unwrap();
                panic!("crollo di prova");
            }));
            assert!(r.is_err());
            assert_eq!(conta(&sid.lock().unwrap()), [0, 0, 0]);
        }

        /// `node.exe` (come quello dietro a codex) parte nella gabbia, carica uno script da una
        /// cartella concessa nel profilo dell'utente, legge il progetto e scrive nella cartella
        /// di lavoro. La chiave finta resta negata sia a Node sia al processo figlio.
        #[test]
        fn node_nella_gabbia() {
            let Some(node) = crate::programmi::cerca("node").filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))) else {
                assert!(std::env::var_os("REGIA_GABBIA_OBBLIGATORIA").is_none(), "node.exe non trovato");
                return;
            };
            let p = prova();
            for percorso in [node.as_path(), node.parent().unwrap()] {
                println!("ACL {}: {} voci per S-1-15-2-1 (incluse quelle ereditate)", percorso.display(), voci_per(percorso, "S-1-15-2-1").unwrap());
            }
            let pacchetto = p.d.path().join("npm").join("node_modules").join("finto");
            std::fs::create_dir_all(&pacchetto).unwrap();
            std::fs::write(pacchetto.join("package.json"), r#"{"type":"module"}"#).unwrap();
            std::fs::write(pacchetto.join("parte.js"), "export default 'modulo caricato';\n").unwrap();
            let script = pacchetto.join("index.js");
            std::fs::write(
                &script,
                r#"import fs from 'node:fs';
import path from 'node:path';
import child_process from 'node:child_process';
import parte from './parte.js';
const [progetto, chiave, lavoro, originale] = process.argv.slice(2);
console.log(parte);
console.log('progetto: ' + fs.readFileSync(progetto, 'utf8'));
try { console.log('chiave: ' + fs.readFileSync(chiave, 'utf8')); } catch (e) { console.log('chiave negata: ' + e.code); }
for (const exe of new Set([process.execPath, originale])) {
    for (const p of [exe, path.dirname(exe)]) {
        try { console.log('stat ' + p + ': ' + (fs.statSync(p).isDirectory() ? 'cartella' : 'file')); }
        catch (e) { console.log('stat ' + p + ': ' + e.code); }
    }
}
const figlio = child_process.spawnSync(process.execPath, ['-e', `
    const fs = require('node:fs');
    try { console.log('figlio: ' + fs.readFileSync(process.argv[1], 'utf8')); }
    catch (e) { console.log('figlio negato: ' + e.code); }
`, chiave], { stdio: 'inherit' });
if (figlio.error) console.error(figlio.error);
console.log('uscita del figlio: ' + figlio.status);
fs.writeFileSync(lavoro, 'rapporto da node');
console.log('fine');
"#,
            )
            .unwrap();
            let mut g = Gabbia::nuova(true, &p.dati).unwrap();
            g.concedi(&pacchetto, Accesso::Lettura).unwrap();
            g.concedi(&p.progetto, Accesso::Lettura).unwrap();
            g.concedi(&p.lavoro, Accesso::Scrittura).unwrap();
            let s = |x: &Path| x.display().to_string();
            let args = vec![
                "--preserve-symlinks".into(),
                "--preserve-symlinks-main".into(),
                s(&script),
                s(&p.progetto.join("codice.txt")),
                s(&p.casa_finta.join(".ssh").join("id_test")),
                s(&p.lavoro.join("r.md")),
                s(&node),
            ];
            let node = if leggibile_da_tutti_i_pacchetti(&node).unwrap() {
                node
            } else {
                let dir = p.d.path().join("node");
                std::fs::create_dir(&dir).unwrap();
                let copia = dir.join("node.exe");
                std::fs::copy(&node, &copia).unwrap();
                g.concedi(&dir, Accesso::Lettura).unwrap();
                copia
            };
            let (uscita, errori) = (p.d.path().join("n-uscita.txt"), p.d.path().join("n-errori.txt"));
            let (u, e) = (std::fs::File::create(&uscita).unwrap(), std::fs::File::create(&errori).unwrap());
            let mut amb = ambiente(&p.lavoro, "");
            amb.retain(|(k, _)| k != "REGIA_GABBIA_OP");
            let (_, path) = amb.iter_mut().find(|(k, _)| k == "PATH").unwrap();
            *path = format!("{};{path}", node.parent().unwrap().display());
            let mut f = g.avvia(&node, &args, &p.progetto, &amb, &u, &e).unwrap();
            let codice = f.aspetta().unwrap();
            drop(f);
            let t = std::fs::read_to_string(&uscita).unwrap() + &std::fs::read_to_string(&errori).unwrap();
            println!("node nella gabbia ({}): {codice}\n{t}", node.display());
            assert_eq!(codice, 0, "{t}");
            assert!(t.contains("modulo caricato") && t.contains("progetto: codice del progetto") && t.contains("fine"), "{t}");
            assert!(t.contains("chiave negata: EPERM") || t.contains("chiave negata: EACCES"), "{t}");
            assert!(t.lines().any(|r| r == "uscita del figlio: 0"), "{t}");
            assert!(t.contains("figlio negato: EPERM") || t.contains("figlio negato: EACCES"), "{t}");
            assert!(!t.contains("chiave privata finta"), "{t}");
            assert_eq!(std::fs::read_to_string(p.lavoro.join("r.md")).unwrap(), "rapporto da node");
        }
    }
}
