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

pub const ART_BREMSE: &str = "bremse";
/// Auftrag an den Spielserver, den eine Instanz ohne Kopplung für die gekoppelte ablegt.
pub const ART_AUFTRAG: &str = "auftrag";
/// Welche Instanz gerade mit dem Spielserver gekoppelt ist (ID `spiel`).
pub const ART_KOPPLUNG: &str = "kopplung";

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
    /// Abgelegte Aufträge an den Spielserver (ID, Nachricht).
    pub auftraege: Vec<(String, Value)>,
    /// Instanz mit der Kopplung zum Spielserver, falls eine gekoppelt ist.
    pub kopplung_bei: Option<String>,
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
                verwalter::ART_SITZUNG => einfuegen(&mut self.admin_sitzungen, id, daten),
                ART_BREMSE => self.bremse.setzen(id, &daten),
                ART_AUFTRAG => self.auftraege.push((id, daten)),
                ART_KOPPLUNG => self.kopplung_bei = daten.as_str().map(String::from),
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

    /// Gespeicherte Sätze neu übernehmen, weil eine andere Instanz geschrieben hat.
    /// Laufzeitwerte (Messwerte, online, Einrichtungscode) bleiben.
    pub fn neu_laden(&mut self, saetze: Vec<Satz>, protokoll: Vec<Eintrag>, chat: Vec<ChatZeile>) {
        self.konten.clear();
        self.sitzungen.clear();
        self.codes.clear();
        self.verwalter.clear();
        self.admin_sitzungen.clear();
        self.einladungen.clear();
        self.bremse.leeren();
        self.auftraege.clear();
        self.kopplung_bei = None;
        let chat_id = self.naechste_chat_id;
        self.laden(saetze, protokoll, chat);
        self.naechste_chat_id = self.naechste_chat_id.max(chat_id);
    }

    /// Ausgang leeren und zurückgeben (mit den Änderungen der Bremse).
    pub fn ausgang(&mut self) -> Vec<Aenderung> {
        for (id, daten) in self.bremse.aenderungen() {
            self.ausgang.push(match daten {
                Some(daten) => Aenderung::Setzen { art: ART_BREMSE, id, daten },
                None => Aenderung::Loeschen { art: ART_BREMSE, id },
            });
        }
        std::mem::take(&mut self.ausgang)
    }

    fn merken<T: Serialize>(&mut self, art: &'static str, id: &str, wert: &T) {
        let daten = serde_json::to_value(wert).unwrap_or(Value::Null);
        self.ausgang.push(Aenderung::Setzen { art, id: id.to_string(), daten });
    }

    /// Auftrag für die gekoppelte Instanz ablegen.
    pub fn auftrag_ablegen(&mut self, id: &str, msg: Value) {
        self.ausgang.push(Aenderung::Setzen { art: ART_AUFTRAG, id: id.to_string(), daten: msg.clone() });
        self.auftraege.push((id.to_string(), msg));
    }

    /// Abgelegte Aufträge übernehmen (nur die gekoppelte Instanz) und aus der Ablage löschen.
    pub fn auftraege_nehmen(&mut self) -> Vec<Value> {
        let alle = std::mem::take(&mut self.auftraege);
        alle.into_iter()
            .map(|(id, msg)| {
                self.vergessen(ART_AUFTRAG, &id);
                msg
            })
            .collect()
    }

    /// Diese Instanz (`Some`) bzw. keine (`None`) ist mit dem Spielserver gekoppelt.
    pub fn kopplung_setzen(&mut self, instanz: Option<&str>) {
        self.kopplung_bei = instanz.map(String::from);
        match instanz {
            Some(i) => {
                self.ausgang.push(Aenderung::Setzen { art: ART_KOPPLUNG, id: "spiel".into(), daten: Value::from(i) })
            }
            None => self.vergessen(ART_KOPPLUNG, "spiel"),
        }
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
