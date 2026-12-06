//! Storage in a JSON file (development, tests). Writes atomically via a temporary file,
//! encrypted with [`Tresor`]. An old plain text file is rewritten when opened.
use crate::kern::{Aenderung, ChatZeile, Eintrag};
use crate::tresor::Tresor;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default, Serialize, Deserialize)]
struct Inhalt {
    saetze: BTreeMap<String, BTreeMap<String, Value>>,
    protokoll: Vec<Eintrag>,
    chat: Vec<ChatZeile>,
    #[serde(default)]
    stand: i64,
}

pub struct DateiAblage {
    pfad: String,
    inhalt: Inhalt,
    tresor: Tresor,
}

impl DateiAblage {
    pub fn oeffnen(pfad: &str, tresor: Tresor) -> Result<DateiAblage, String> {
        let (inhalt, verschluesselt) = lesen(pfad, &tresor)?;
        let d = DateiAblage { pfad: pfad.into(), inhalt, tresor };
        if !verschluesselt && std::path::Path::new(pfad).exists() {
            d.ablegen()?;
            tracing::info!(pfad, "Datei-Ablage verschlüsselt");
        }
        Ok(d)
    }

    /// Revision in the file (several instances on one file: only tests and the scaling test).
    pub fn stand(&mut self) -> i64 {
        if let Ok((i, _)) = lesen(&self.pfad, &self.tresor) {
            self.inhalt = i;
        }
        self.inhalt.stand
    }

    pub fn laden(&mut self) -> super::Bestand {
        self.stand();
        let saetze = self
            .inhalt
            .saetze
            .iter()
            .flat_map(|(art, m)| m.iter().map(move |(id, d)| (art.clone(), id.clone(), d.clone())))
            .collect();
        (saetze, self.inhalt.protokoll.clone(), self.inhalt.chat.clone())
    }

    pub fn schreiben(&mut self, aenderungen: Vec<Aenderung>) -> Result<i64, String> {
        self.inhalt = lesen(&self.pfad, &self.tresor)?.0;
        for a in aenderungen {
            anwenden(&mut self.inhalt, a);
        }
        self.inhalt.stand += 1;
        self.ablegen()?;
        Ok(self.inhalt.stand)
    }

    /// Write the content encrypted and atomically.
    fn ablegen(&self) -> Result<(), String> {
        let text = serde_json::to_vec(&self.inhalt).map_err(|e| e.to_string())?;
        let tmp = format!("{}.tmp", self.pfad);
        std::fs::write(&tmp, self.tresor.datei_zu(&text)).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.pfad).map_err(|e| e.to_string())
    }
}

/// Returns the content and whether the file was already encrypted.
fn lesen(pfad: &str, tresor: &Tresor) -> Result<(Inhalt, bool), String> {
    let Ok(roh) = std::fs::read(pfad) else { return Ok((Inhalt::default(), true)) };
    let (klar, verschluesselt) = tresor.datei_auf(&roh).map_err(|e| format!("{pfad}: {e}"))?;
    let i = serde_json::from_slice(&klar).map_err(|e| format!("{pfad} unlesbar: {e}"))?;
    Ok((i, verschluesselt))
}

fn anwenden(i: &mut Inhalt, a: Aenderung) {
    match a {
        Aenderung::Setzen { art, id, daten } => {
            i.saetze.entry(art.into()).or_default().insert(id, daten);
        }
        Aenderung::Loeschen { art, id } => {
            i.saetze.entry(art.into()).or_default().remove(&id);
        }
        Aenderung::Protokoll(e) => i.protokoll.push(e),
        Aenderung::Chat(z) => i.chat.push(z),
        Aenderung::ChatWeg(id) => i.chat.retain(|z| z.id != id),
        Aenderung::Aufraeumen { protokoll_vor, chat_vor } => {
            i.protokoll.retain(|e| e.zeit >= protokoll_vor);
            i.chat.retain(|z| z.zeit >= chat_vor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schreiben_und_wieder_lesen() {
        let pfad = std::env::temp_dir().join(format!("npv_test_{}.json", crate::geheim::zufall_hex(4)));
        let pfad = pfad.to_str().unwrap().to_string();
        let mut d = DateiAblage::oeffnen(&pfad, tresor()).unwrap();
        let e = Eintrag { zeit: 5, art: "start".into(), text: "x".into(), konto: String::new() };
        d.schreiben(vec![
            Aenderung::Setzen { art: "konto", id: "k1".into(), daten: serde_json::json!({"nick": "Anna"}) },
            Aenderung::Protokoll(e.clone()),
        ])
        .unwrap();
        let roh = std::fs::read(&pfad).unwrap();
        assert!(!String::from_utf8_lossy(&roh).contains("Anna"), "kein Klartext auf Platte");
        let (saetze, protokoll, _) = DateiAblage::oeffnen(&pfad, tresor()).unwrap().laden();
        assert_eq!(saetze[0].1, "k1");
        assert_eq!(protokoll, vec![e]);
        assert!(DateiAblage::oeffnen(&pfad, Tresor::ableiten(&"x".repeat(32), "ablage")).is_err());
        std::fs::remove_file(pfad).ok();
    }

    fn tresor() -> Tresor {
        Tresor::ableiten(&"s".repeat(32), "ablage")
    }

    #[test]
    fn alte_klartext_datei_wird_umgeschluesselt() {
        let pfad = std::env::temp_dir().join(format!("npv_alt_{}.json", crate::geheim::zufall_hex(4)));
        let pfad = pfad.to_str().unwrap().to_string();
        let chat = r#"{"id":1,"zeit":5,"konto":"k1","name":"Anna","text":"geheimer Satz"}"#;
        let alt = format!(r#"{{"saetze":{{}},"protokoll":[],"chat":[{chat}],"stand":3}}"#);
        std::fs::write(&pfad, alt).unwrap();
        let mut d = DateiAblage::oeffnen(&pfad, tresor()).unwrap();
        assert!(!String::from_utf8_lossy(&std::fs::read(&pfad).unwrap()).contains("geheimer"));
        assert_eq!(d.laden().2[0].text, "geheimer Satz");
        assert_eq!(d.stand(), 3);
        std::fs::remove_file(pfad).ok();
    }
}
