//! Zustand des Dienstes im Speicher. Jede Änderung landet zusätzlich als [`Aenderung`]
//! im Ausgang; der Schreiber trägt sie in die [`crate::ablage::Ablage`] ein.
//! Alle Methoden bekommen die Zeit von außen, damit Tests sie stellen können.
pub mod chat;
pub mod einladungen;
pub mod einstellungen;
pub mod konten;
pub mod konten_admin;
pub mod messwerte;
pub mod protokoll;
pub mod verwalter;
pub mod verwalter_admin;
pub mod zweifaktor;

use crate::bremse::Bremse;
use crate::passwort::Staerke;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};

pub use chat::ChatZeile;
pub use protokoll::Eintrag;

/// Eine zu speichernde Änderung.
#[derive(Debug, Clone, PartialEq)]
pub enum Aenderung {
    Setzen {
        art: &'static str,
        id: String,
        daten: Value,
    },
    Loeschen {
        art: &'static str,
        id: String,
    },
    Protokoll(Eintrag),
    Chat(ChatZeile),
    ChatWeg(u64),
    /// Protokoll- und Chatzeilen vor diesen Zeiten löschen.
    Aufraeumen {
        protokoll_vor: i64,
        chat_vor: i64,
    },
}

/// Gespeicherter Datensatz beim Laden: Art, ID, Daten.
pub type Satz = (String, String, Value);

#[derive(Default)]
pub struct Kern {
    pub konten: HashMap<String, konten::Konto>,
    pub sitzungen: HashMap<String, konten::Sitzung>,
    pub codes: HashMap<String, konten::Code>,
    pub verwalter: HashMap<String, verwalter::Verwalter>,
    pub admin_sitzungen: HashMap<String, verwalter::AdminSitzung>,
    pub einrichtung: Option<String>,
    pub einladungen: HashMap<String, einladungen::Einladung>,
    pub einstellungen: einstellungen::Werte,
    pub protokoll: VecDeque<Eintrag>,
    pub chat: VecDeque<ChatZeile>,
    pub messwerte: messwerte::Messwerte,
    /// Konto-IDs, die gerade im Spiel sind (meldet der Spielserver).
    pub online: HashMap<String, i64>,
    pub bremse: Bremse,
    pub staerke: Option<Staerke>,
    pub ausgang: Vec<Aenderung>,
    naechste_chat_id: u64,
}

impl Kern {
    pub fn neu(staerke: Staerke) -> Kern {
        Kern { staerke: Some(staerke), ..Kern::default() }
    }

    pub fn staerke(&self) -> Staerke {
        self.staerke.unwrap_or(Staerke::ECHT)
    }

    /// Gespeicherte Sätze übernehmen (Start).
    pub fn laden(&mut self, saetze: Vec<Satz>, protokoll: Vec<Eintrag>, chat: Vec<ChatZeile>) {
        for (art, id, daten) in saetze {
            match art.as_str() {
                konten::ART => einfuegen(&mut self.konten, id, daten),
                konten::ART_SITZUNG => einfuegen(&mut self.sitzungen, id, daten),
                konten::ART_CODE => einfuegen(&mut self.codes, id, daten),
                verwalter::ART => einfuegen(&mut self.verwalter, id, daten),
                einladungen::ART => einfuegen(&mut self.einladungen, id, daten),
                einstellungen::ART => self.einstellungen.laden(&id, daten),
                messwerte::ART => self.messwerte.hoechst_gesamt = daten.as_i64().unwrap_or(0),
                _ => tracing::warn!("Unbekannte Art {art} beim Laden"),
            }
        }
        self.naechste_chat_id = chat.iter().map(|z| z.id).max().unwrap_or(0) + 1;
        self.protokoll = protokoll.into();
        self.chat = chat.into();
    }

    /// Ausgang leeren und zurückgeben.
    pub fn ausgang(&mut self) -> Vec<Aenderung> {
        std::mem::take(&mut self.ausgang)
    }

    fn merken<T: Serialize>(&mut self, art: &'static str, id: &str, wert: &T) {
        let daten = serde_json::to_value(wert).unwrap_or(Value::Null);
        self.ausgang.push(Aenderung::Setzen { art, id: id.to_string(), daten });
    }

    fn vergessen(&mut self, art: &'static str, id: &str) {
        self.ausgang.push(Aenderung::Loeschen { art, id: id.to_string() });
    }

    fn chat_id(&mut self) -> u64 {
        self.naechste_chat_id = self.naechste_chat_id.max(1);
        self.naechste_chat_id += 1;
        self.naechste_chat_id - 1
    }
}

fn einfuegen<T: DeserializeOwned>(ziel: &mut HashMap<String, T>, id: String, daten: Value) {
    match serde_json::from_value(daten) {
        Ok(v) => {
            ziel.insert(id, v);
        }
        Err(e) => tracing::warn!("Satz {id} unlesbar: {e}"),
    }
}

/// Antwortfehler mit Feld (für die Masken) und Text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fehler {
    pub feld: String,
    pub text: String,
}

impl Fehler {
    pub fn neu(feld: &str, text: impl Into<String>) -> Fehler {
        Fehler { feld: feld.into(), text: text.into() }
    }
}

impl From<(&'static str, String)> for Fehler {
    fn from((feld, text): (&'static str, String)) -> Fehler {
        Fehler::neu(feld, text)
    }
}

pub type Ergebnis<T> = Result<T, Fehler>;

#[cfg(test)]
mod tests;
