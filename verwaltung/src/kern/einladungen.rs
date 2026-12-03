//! Einladungscodes für die Registrierung (einmal gültig, 7 Tage, widerrufbar).
use super::{Ergebnis, Fehler, Kern};
use crate::geheim;
use serde::{Deserialize, Serialize};

pub const ART: &str = "einladung";
const TAGE: i64 = 7;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Einladung {
    /// Kurzkennung für die Anzeige (erste 8 Zeichen des Hashes).
    pub kennung: String,
    pub angelegt: i64,
    pub ablauf: i64,
    pub von: String,
    pub verbraucht_von: String,
    pub widerrufen: bool,
}

impl Kern {
    /// Neuer Code; nur jetzt im Klartext sichtbar.
    pub fn einladung_erzeugen(&mut self, von: &str, jetzt: i64) -> String {
        let code = geheim::zufall_hex(6);
        let h = geheim::sha256_hex(&code);
        let e = Einladung {
            kennung: h[..8].into(),
            angelegt: jetzt,
            ablauf: jetzt + TAGE * 86_400,
            von: von.into(),
            verbraucht_von: String::new(),
            widerrufen: false,
        };
        self.merken(ART, &h, &e);
        self.einladungen.insert(h, e);
        self.protokollieren("admin", &format!("{von}: Einladung erzeugt"), "", jetzt);
        code
    }

    pub fn einladung_widerrufen(&mut self, kennung: &str, von: &str, jetzt: i64) -> bool {
        let Some((h, e)) =
            self.einladungen.iter().find(|(_, e)| e.kennung == kennung).map(|(h, e)| (h.clone(), e.clone()))
        else {
            return false;
        };
        let e = Einladung { widerrufen: true, ..e };
        self.merken(ART, &h, &e);
        self.einladungen.insert(h, e);
        self.protokollieren("admin", &format!("{von}: Einladung {kennung} widerrufen"), "", jetzt);
        true
    }

    pub(super) fn einladung_einloesen(&mut self, code: &str, nick: &str, jetzt: i64) -> Ergebnis<()> {
        let h = geheim::sha256_hex(code.trim());
        let gilt =
            self.einladungen.get(&h).is_some_and(|e| !e.widerrufen && e.verbraucht_von.is_empty() && e.ablauf > jetzt);
        if !gilt {
            return Err(Fehler::neu("einladung", "Dieser Einladungscode gilt nicht."));
        }
        let e = Einladung { verbraucht_von: nick.into(), ..self.einladungen[&h].clone() };
        self.merken(ART, &h, &e);
        self.einladungen.insert(h, e);
        Ok(())
    }

    pub fn einladungen_sicht(&self) -> Vec<Einladung> {
        let mut v: Vec<Einladung> = self.einladungen.values().cloned().collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.angelegt));
        v
    }
}
