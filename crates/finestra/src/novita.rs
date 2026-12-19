//! Le novità (il CHANGELOG.md del repository) dentro l'app: si aprono dalla versione nella barra.

/// Il changelog com'era quando l'app è stata compilata.
pub const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// Il testo da mostrare: senza le regole in cima, senza la sezione «Unreleased» se è vuota (si
/// chiama «In arrivo» se ha voci), con le versioni senza parentesi quadre.
pub fn da_mostrare(testo: &str) -> String {
    let mut fuori = String::from("# Novità di Jarvis CCode\n");
    // Le sezioni di versione: titolo e righe sotto, dalla prima `## [`.
    let mut sezioni: Vec<(String, Vec<&str>)> = Vec::new();
    for riga in testo.lines() {
        if let Some(titolo) = riga.strip_prefix("## [") {
            let (nome, resto) = titolo.split_once(']').unwrap_or((titolo, ""));
            let data = resto.trim_start_matches([' ', '-']).trim();
            let intestazione = match nome {
                "Unreleased" => "In arrivo".to_string(),
                v if data.is_empty() => v.to_string(),
                v => format!("{v} · {data}"),
            };
            sezioni.push((intestazione, Vec::new()));
        } else if let Some((_, righe)) = sezioni.last_mut() {
            righe.push(riga);
        }
    }
    for (titolo, righe) in sezioni {
        // Una sezione senza voci (l'«Unreleased» appena dopo un rilascio) non si mostra.
        if !righe.iter().any(|r| r.trim_start().starts_with("- ")) {
            continue;
        }
        fuori.push_str(&format!("\n## {titolo}\n"));
        for r in righe {
            fuori.push_str(r);
            fuori.push('\n');
        }
    }
    fuori
}

#[cfg(test)]
mod tests {
    use super::da_mostrare;

    const PROVA: &str = "# Changelog\n\nRegole: non rinominare `[Unreleased]`.\n\n## [Unreleased]\n\n## [v0.3.1] - 2026-12-19 17:10\n\n### Correzioni\n\n- Una correzione.\n";

    #[test]
    fn senza_regole_e_senza_unreleased_vuota() {
        let t = da_mostrare(PROVA);
        assert!(t.starts_with("# Novità di Jarvis CCode"), "{t}");
        assert!(!t.contains("Regole") && !t.contains("Unreleased") && !t.contains("In arrivo"), "{t}");
        assert!(t.contains("## v0.3.1 · 2026-12-19 17:10") && t.contains("- Una correzione."), "{t}");
    }

    #[test]
    fn unreleased_con_voci_diventa_in_arrivo() {
        let t = da_mostrare(&PROVA.replace("## [Unreleased]\n", "## [Unreleased]\n\n### Novità\n\n- Una novità.\n"));
        assert!(t.contains("## In arrivo") && t.contains("- Una novità."), "{t}");
        assert!(t.find("In arrivo") < t.find("v0.3.1"));
    }

    #[test]
    fn il_changelog_vero_ha_la_versione_di_questa_app_o_le_novita_in_arrivo() {
        let t = da_mostrare(super::CHANGELOG);
        assert!(t.contains(&format!("## v{}", env!("CARGO_PKG_VERSION"))) || t.contains("## In arrivo"), "{t}");
    }
}
