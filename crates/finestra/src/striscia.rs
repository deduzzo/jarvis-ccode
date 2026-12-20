//! Il testo della striscia delle risorse in fondo alla finestra: memoria, processore, quante
//! sessioni e dove, residui Docker. Solo dati già arrivati: nessuna misura in più.

/// Le ultime risorse mandate dal custode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Risorse {
    pub memoria_gb: u32,
    pub libera_pct: u8,
    pub sessioni_mb: u32,
    pub mcp_mb: u32,
    pub fuori: Vec<(u32, u32)>,
    pub liberati_mb: u32,
    pub residui_docker: u32,
}

/// Quello che la finestra sa già delle sessioni.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Conti {
    /// CPU sommata delle sessioni, in % di un core (come nelle tessere).
    pub cpu: f32,
    /// I core del Mac.
    pub core: usize,
    pub mosaico: usize,
    pub pila: usize,
    pub standby: usize,
}

/// Le parti della riga, il suggerimento con il dettaglio e il testo dei residui Docker (a parte:
/// ha un colore suo e un clic che apre la pulizia).
pub struct Testo {
    pub parti: Vec<String>,
    pub residui: Option<String>,
    pub dettaglio: String,
}

fn gb(mb: u32) -> String {
    format!("{:.1} GB", mb as f32 / 1024.).replace('.', ",")
}

/// La CPU delle sessioni in % di tutto il Mac.
pub fn cpu_del_mac(c: &Conti) -> u32 {
    (c.cpu.max(0.) / c.core.max(1) as f32).round() as u32
}

pub fn testo(r: &Risorse, c: &Conti) -> Testo {
    let fuori_mb: u32 = r.fuori.iter().map(|f| f.1).sum();
    let mut parti = vec![format!("Jarvis CCode {}", gb(r.sessioni_mb)), format!("MCP {}", gb(r.mcp_mb)), format!("CPU {} %", cpu_del_mac(c))];
    let mut sessioni = format!("mosaico {}", c.mosaico);
    if c.pila > 0 {
        sessioni.push_str(&format!(" · pila {}", c.pila));
    }
    match (c.standby, r.liberati_mb) {
        (0, 0) => {}
        (n, 0) => sessioni.push_str(&format!(" · standby {n}")),
        (n, mb) => sessioni.push_str(&format!(" · standby {n} (−{})", gb(mb))),
    }
    parti.push(sessioni);
    if !r.fuori.is_empty() {
        parti.push(format!("fuori {} ({})", r.fuori.len(), gb(fuori_mb)));
    }
    let residui = (r.residui_docker > 0).then(|| format!("Docker: {} da pulire", r.residui_docker));
    let dettaglio = format!(
        "Memoria del Mac: {} GB, libera {} %\nSessioni di Jarvis CCode: {} (di cui server MCP {})\nProcessore delle sessioni: {} % del Mac ({:.0} % di un core, {} core)\nSessioni: {} nel mosaico, {} nella pila, {} in standby\nSessioni claude fuori da Jarvis CCode: {} ({})\nLiberata dallo standby: {}\nResidui Docker con container attivi: {}{}",
        r.memoria_gb,
        r.libera_pct,
        gb(r.sessioni_mb),
        gb(r.mcp_mb),
        cpu_del_mac(c),
        c.cpu.max(0.),
        c.core.max(1),
        c.mosaico,
        c.pila,
        c.standby,
        r.fuori.len(),
        gb(fuori_mb),
        gb(r.liberati_mb),
        r.residui_docker,
        if r.residui_docker > 0 { " (un clic apre la pulizia Docker)" } else { "" },
    );
    Testo { parti, residui, dettaglio }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn risorse() -> Risorse {
        Risorse { memoria_gb: 32, libera_pct: 41, sessioni_mb: 3277, mcp_mb: 512, fuori: vec![], liberati_mb: 0, residui_docker: 0 }
    }

    #[test]
    fn cpu_e_sessioni() {
        let c = Conti { cpu: 150., core: 10, mosaico: 8, pila: 0, standby: 0 };
        let t = testo(&risorse(), &c);
        assert_eq!(t.parti, vec!["Jarvis CCode 3,2 GB", "MCP 0,5 GB", "CPU 15 %", "mosaico 8"]);
        assert!(t.residui.is_none());
        assert!(t.dettaglio.contains("Processore delle sessioni: 15 % del Mac (150 % di un core, 10 core)"), "{}", t.dettaglio);
        assert!(t.dettaglio.contains("Sessioni: 8 nel mosaico, 0 nella pila, 0 in standby"));
    }

    #[test]
    fn pila_standby_e_residui() {
        let r = Risorse { liberati_mb: 2253, fuori: vec![(10, 400)], residui_docker: 2, ..risorse() };
        let c = Conti { cpu: 7., core: 8, mosaico: 5, pila: 2, standby: 3 };
        let t = testo(&r, &c);
        assert_eq!(t.parti[2], "CPU 1 %");
        assert_eq!(t.parti[3], "mosaico 5 · pila 2 · standby 3 (−2,2 GB)");
        assert_eq!(t.parti[4], "fuori 1 (0,4 GB)");
        assert_eq!(t.residui.as_deref(), Some("Docker: 2 da pulire"));
        assert!(t.dettaglio.contains("Residui Docker con container attivi: 2 (un clic"));
        // Standby senza memoria misurata: solo il numero.
        let t = testo(&risorse(), &Conti { standby: 1, ..c });
        assert_eq!(t.parti[3], "mosaico 5 · pila 2 · standby 1");
    }

    #[test]
    fn cpu_mai_negativa_ne_divisa_per_zero() {
        assert_eq!(cpu_del_mac(&Conti { cpu: -3., core: 0, ..Default::default() }), 0);
        assert_eq!(cpu_del_mac(&Conti { cpu: 250., core: 0, ..Default::default() }), 250);
    }
}
