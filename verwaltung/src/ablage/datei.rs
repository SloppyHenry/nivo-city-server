//! Ablage in einer JSON-Datei (Entwicklung, Tests). Schreibt atomar über eine Zwischendatei.
use crate::kern::{Aenderung, ChatZeile, Eintrag};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default, Serialize, Deserialize)]
struct Inhalt {
    saetze: BTreeMap<String, BTreeMap<String, Value>>,
    protokoll: Vec<Eintrag>,
    chat: Vec<ChatZeile>,
}

pub struct DateiAblage {
    pfad: String,
    inhalt: Inhalt,
}

impl DateiAblage {
    pub fn oeffnen(pfad: &str) -> Result<DateiAblage, String> {
        let inhalt = match std::fs::read_to_string(pfad) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{pfad} unlesbar: {e}"))?,
            Err(_) => Inhalt::default(),
        };
        Ok(DateiAblage { pfad: pfad.into(), inhalt })
    }

    pub fn laden(&self) -> super::Bestand {
        let saetze = self
            .inhalt
            .saetze
            .iter()
            .flat_map(|(art, m)| m.iter().map(move |(id, d)| (art.clone(), id.clone(), d.clone())))
            .collect();
        (saetze, self.inhalt.protokoll.clone(), self.inhalt.chat.clone())
    }

    pub fn schreiben(&mut self, aenderungen: Vec<Aenderung>) -> Result<(), String> {
        for a in aenderungen {
            anwenden(&mut self.inhalt, a);
        }
        let text = serde_json::to_string(&self.inhalt).map_err(|e| e.to_string())?;
        let tmp = format!("{}.tmp", self.pfad);
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.pfad).map_err(|e| e.to_string())
    }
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
        let mut d = DateiAblage::oeffnen(&pfad).unwrap();
        let e = Eintrag { zeit: 5, art: "start".into(), text: "x".into(), konto: String::new() };
        d.schreiben(vec![
            Aenderung::Setzen { art: "konto", id: "k1".into(), daten: serde_json::json!({"nick": "Anna"}) },
            Aenderung::Protokoll(e.clone()),
        ])
        .unwrap();
        let (saetze, protokoll, _) = DateiAblage::oeffnen(&pfad).unwrap().laden();
        assert_eq!(saetze[0].1, "k1");
        assert_eq!(protokoll, vec![e]);
        std::fs::remove_file(pfad).ok();
    }
}
