//! Chat: der Spielserver meldet jede Nachricht, der Dienst hält sie begrenzt und die
//! Verwaltung liest mit, löscht und schaltet stumm.
use super::{Aenderung, Kern};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatZeile {
    pub id: u64,
    pub zeit: i64,
    pub konto: String,
    pub name: String,
    pub text: String,
}

impl Kern {
    /// Nachricht ablegen; liefert ihre ID.
    pub fn chat_ablegen(&mut self, konto: &str, name: &str, text: &str, jetzt: i64) -> u64 {
        let id = self.chat_id();
        let z = ChatZeile {
            id,
            zeit: jetzt,
            konto: konto.into(),
            name: crate::regeln::reiner_text(name, 40),
            text: crate::regeln::reiner_text(text, 200),
        };
        // 0 Stunden: Chat nur weitergeben, nichts ablegen.
        if self.einstellungen.zahl("chat_stunden") == 0 {
            return id;
        }
        self.chat.push_back(z.clone());
        self.ausgang.push(Aenderung::Chat(z));
        let max = self.einstellungen.zahl("chat_zeilen").max(1) as usize;
        while self.chat.len() > max {
            if let Some(alt) = self.chat.pop_front() {
                self.ausgang.push(Aenderung::ChatWeg(alt.id));
            }
        }
        id
    }

    /// Die Zeilen nach `nach` (ID), höchstens 500.
    pub fn chat_seit(&self, nach: u64) -> Vec<ChatZeile> {
        let neu: Vec<ChatZeile> = self.chat.iter().filter(|z| z.id > nach).cloned().collect();
        neu[neu.len().saturating_sub(500)..].to_vec()
    }

    pub fn chat_loeschen(&mut self, id: u64, von: &str, jetzt: i64) -> bool {
        let Some(pos) = self.chat.iter().position(|z| z.id == id) else { return false };
        let z = self.chat.remove(pos).expect("Position");
        self.ausgang.push(Aenderung::ChatWeg(id));
        self.protokollieren(
            "chat_mod",
            &format!("{von}: Nachricht von {} gelöscht: {}", z.name, z.text),
            &z.konto,
            jetzt,
        );
        true
    }

    /// Ist das Konto stummgeschaltet?
    pub fn ist_stumm(&self, konto: &str, jetzt: i64) -> bool {
        self.konten.get(konto).is_some_and(|k| k.stumm_bis > jetzt)
    }
}
