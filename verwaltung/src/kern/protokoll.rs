//! Protokoll: Fehler, Ausfälle, Starts, Beitritte, Anmeldungen, Aktionen der Verwaltung.
use super::{Aenderung, Kern};
use serde::{Deserialize, Serialize};

pub const ARTEN: &[&str] =
    &["fehler", "ausfall", "start", "beitritt", "verlassen", "anmeldung", "fehlversuch", "admin", "chat_mod"];
/// So viele Zeilen hält der Speicher höchstens (die Datenbank hält alle bis zum Ablauf).
const MAX_IM_SPEICHER: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Eintrag {
    pub zeit: i64,
    pub art: String,
    pub text: String,
    pub konto: String,
}

/// Filter der Oberfläche.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub art: String,
    pub text: String,
    pub von: i64,
    pub bis: i64,
    pub anzahl: usize,
}

impl Kern {
    pub fn protokollieren(&mut self, art: &str, text: &str, konto: &str, jetzt: i64) {
        let art = if ARTEN.contains(&art) { art } else { "fehler" };
        let e =
            Eintrag { zeit: jetzt, art: art.into(), text: crate::regeln::reiner_text(text, 500), konto: konto.into() };
        tracing::info!(target: "protokoll", "{} {}", e.art, e.text);
        self.protokoll.push_back(e.clone());
        while self.protokoll.len() > MAX_IM_SPEICHER {
            self.protokoll.pop_front();
        }
        self.ausgang.push(Aenderung::Protokoll(e));
    }

    /// Neueste zuerst, höchstens `anzahl` (Standard 200).
    pub fn protokoll_suchen(&self, f: &Filter) -> Vec<Eintrag> {
        let text = f.text.to_lowercase();
        let bis = if f.bis > 0 { f.bis } else { i64::MAX };
        let anzahl = if f.anzahl == 0 { 200 } else { f.anzahl.min(2000) };
        self.protokoll
            .iter()
            .rev()
            .filter(|e| f.art.is_empty() || f.art.split(',').any(|a| a == e.art))
            .filter(|e| e.zeit >= f.von && e.zeit <= bis)
            .filter(|e| text.is_empty() || e.text.to_lowercase().contains(&text))
            .take(anzahl)
            .cloned()
            .collect()
    }

    /// Alte Protokoll- und Chatzeilen nach den Aufbewahrungsgrenzen entfernen.
    pub fn aufraeumen(&mut self, jetzt: i64) {
        let protokoll_vor = jetzt - self.einstellungen.zahl("protokoll_tage") * 86_400;
        let chat_vor = jetzt - self.einstellungen.zahl("chat_stunden") * 3600;
        self.protokoll.retain(|e| e.zeit >= protokoll_vor);
        self.chat.retain(|z| z.zeit >= chat_vor);
        let max = self.einstellungen.zahl("chat_zeilen").max(0) as usize;
        while self.chat.len() > max {
            if let Some(z) = self.chat.pop_front() {
                self.ausgang.push(Aenderung::ChatWeg(z.id));
            }
        }
        self.codes.retain(|_, c| c.ablauf > jetzt);
        self.ausgang.push(Aenderung::Aufraeumen { protokoll_vor, chat_vor });
    }
}
