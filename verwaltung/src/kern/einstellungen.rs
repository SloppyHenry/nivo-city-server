//! Alle Einstellungen an einer Stelle als Daten: Prüfung, Oberfläche und die Datei für
//! den Spielserver entstehen daraus.
use super::{Ergebnis, Fehler, Kern};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const ART: &str = "einstellung";
/// Zentraler Listendienst (Koordinator), auf den alle Server standardmäßig zeigen.
pub const LISTENDIENST: &str = "http://nahero.de:24570";

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "art", rename_all = "lowercase")]
pub enum Form {
    Text {
        max: usize,
    },
    Zahl {
        min: i64,
        max: i64,
    },
    Wahl {
        werte: &'static [&'static str],
    },
    Schalter,
    /// Wird nie zurückgegeben, nur „gesetzt“ (SMTP-Passwort).
    Geheim,
}

#[derive(Debug, Clone, Serialize)]
pub struct Beschreibung {
    pub schluessel: &'static str,
    pub gruppe: &'static str,
    pub titel: &'static str,
    pub form: Form,
    #[serde(skip)]
    pub standard: fn() -> Value,
    /// true: wirkt erst nach Neustart des Spielservers.
    pub neustart: bool,
    /// true: gehört in die Datei für den Spielserver.
    pub spiel: bool,
}

macro_rules! e {
    ($k:literal, $g:literal, $t:literal, $f:expr, $s:expr, $n:literal, $sp:literal) => {
        Beschreibung {
            schluessel: $k,
            gruppe: $g,
            titel: $t,
            form: $f,
            standard: || json!($s),
            neustart: $n,
            spiel: $sp,
        }
    };
}

use Form::*;
pub const ALLE: &[Beschreibung] = &[
    e!("name", "server", "Servername", Text { max: 40 }, "Neon Pixel City", false, true),
    e!("beschreibung", "server", "Beschreibung", Text { max: 200 }, "", false, true),
    e!("begruessung", "server", "Begrüßung", Text { max: 200 }, "Willkommen in Neon Pixel City!", false, true),
    e!("port", "server", "Spiel-Port", Zahl { min: 1024, max: 65535 }, 24560, true, true),
    e!("max_spieler", "server", "Höchstzahl Spieler", Zahl { min: 1, max: 64 }, 16, false, true),
    e!("beitritt_passwort", "server", "Beitrittspasswort (leer = keins)", Text { max: 64 }, "", false, true),
    e!(
        "konten_url",
        "server",
        "Konten-Seite für Spieler (z. B. https://spiel.example.org/konto)",
        Text { max: 200 },
        "",
        false,
        true
    ),
    e!("karte", "server", "Karte", Text { max: 40 }, "neontal", true, true),
    e!("oeffentlich", "liste", "In der Serverliste zeigen", Schalter, false, false, false),
    e!(
        "oeffentliche_adresse",
        "liste",
        "Adresse für Gäste (z. B. wss://spiel.example.org)",
        Text { max: 200 },
        "",
        false,
        false
    ),
    e!("listendienst", "liste", "Listendienst", Text { max: 200 }, LISTENDIENST, false, false),
    e!("registrierung", "zugang", "Registrierung", Wahl { werte: &["einladung", "offen"] }, "einladung", false, false),
    e!("whitelist", "zugang", "Nur Konten auf der Whitelist", Schalter, false, false, false),
    e!("email_bestaetigung", "zugang", "E-Mail-Bestätigung vor dem Spielen", Schalter, true, false, false),
    e!("chat", "chat", "Chat an", Schalter, true, false, true),
    e!(
        "chat_stunden",
        "chat",
        "Chat aufbewahren (Stunden, 0 = nicht speichern)",
        Zahl { min: 0, max: 8760 },
        168,
        false,
        false
    ),
    e!("chat_zeilen", "chat", "Chat höchstens (Zeilen)", Zahl { min: 100, max: 100000 }, 5000, false, false),
    e!("protokoll_tage", "protokoll", "Protokoll aufbewahren (Tage)", Zahl { min: 1, max: 365 }, 30, false, false),
    e!("smtp_host", "email", "SMTP-Server", Text { max: 200 }, "", false, false),
    e!("smtp_port", "email", "SMTP-Port", Zahl { min: 1, max: 65535 }, 587, false, false),
    e!(
        "smtp_sicherheit",
        "email",
        "Verschlüsselung",
        Wahl { werte: &["starttls", "tls", "keine"] },
        "starttls",
        false,
        false
    ),
    e!("smtp_benutzer", "email", "Benutzer", Text { max: 200 }, "", false, false),
    e!("smtp_passwort", "email", "Passwort", Geheim, "", false, false),
    e!("smtp_absender", "email", "Absender", Text { max: 200 }, "", false, false),
];

/// Standardwert; `NPV_VORGABE_<SCHLUESSEL>` aus der Umgebung ersetzt ihn (Installer).
/// Gespeicherte Werte gehen immer vor.
pub fn vorgabe(b: &Beschreibung) -> Value {
    let name = format!("NPV_VORGABE_{}", b.schluessel.to_uppercase());
    std::env::var(name).ok().and_then(|t| aus_text(b, &t)).unwrap_or_else(|| (b.standard)())
}

fn aus_text(b: &Beschreibung, t: &str) -> Option<Value> {
    if t.is_empty() {
        return None;
    }
    let v = match b.form {
        Zahl { .. } => json!(t.trim().parse::<i64>().ok()?),
        Schalter => json!(matches!(t.trim(), "1" | "true" | "ja")),
        _ => json!(t),
    };
    pruefen(b, &v).is_ok().then_some(v)
}

pub fn beschreibung(k: &str) -> Option<&'static Beschreibung> {
    ALLE.iter().find(|b| b.schluessel == k)
}

/// Gespeicherte Werte; fehlende haben ihren Standard.
#[derive(Default)]
pub struct Werte {
    werte: BTreeMap<String, Value>,
}

impl Werte {
    pub fn laden(&mut self, k: &str, v: Value) {
        // Früher `chat_tage` (1–365); ein gespeichertes `chat_stunden` geht vor.
        if let ("chat_tage", Some(tage)) = (k, v.as_i64()) {
            self.werte.entry("chat_stunden".into()).or_insert((tage.clamp(0, 365) * 24).into());
            return;
        }
        if beschreibung(k).is_some_and(|b| pruefen(b, &v).is_ok()) {
            self.werte.insert(k.into(), v);
        }
    }

    pub fn wert(&self, k: &str) -> Value {
        self.werte.get(k).cloned().or_else(|| beschreibung(k).map(vorgabe)).unwrap_or(Value::Null)
    }

    pub fn text(&self, k: &str) -> String {
        self.wert(k).as_str().unwrap_or("").to_string()
    }

    pub fn zahl(&self, k: &str) -> i64 {
        self.wert(k).as_i64().unwrap_or(0)
    }

    pub fn wahr(&self, k: &str) -> bool {
        self.wert(k).as_bool().unwrap_or(false)
    }

    /// Werte für den Spielserver (Datei `einstellungen.json`).
    pub fn fuer_spiel(&self) -> Value {
        let m: serde_json::Map<String, Value> =
            ALLE.iter().filter(|b| b.spiel).map(|b| (b.schluessel.into(), self.wert(b.schluessel))).collect();
        Value::Object(m)
    }

    /// Alle Werte für die Oberfläche; Geheimes nur als „gesetzt“.
    pub fn sicht(&self) -> Value {
        let m: serde_json::Map<String, Value> = ALLE
            .iter()
            .map(|b| {
                let v = self.wert(b.schluessel);
                let v = if matches!(b.form, Geheim) { json!(!v.as_str().unwrap_or("").is_empty()) } else { v };
                (b.schluessel.into(), v)
            })
            .collect();
        Value::Object(m)
    }
}

pub fn pruefen(b: &Beschreibung, v: &Value) -> Result<(), String> {
    let ok = match b.form {
        Text { max } => v.as_str().is_some_and(|s| s.chars().count() <= max && !s.chars().any(char::is_control)),
        Zahl { min, max } => v.as_i64().is_some_and(|z| (min..=max).contains(&z)),
        Wahl { werte } => v.as_str().is_some_and(|s| werte.contains(&s)),
        Schalter => v.is_boolean(),
        Geheim => v.as_str().is_some_and(|s| s.len() <= 4096),
    };
    if ok {
        Ok(())
    } else {
        Err(format!("Ungültiger Wert für „{}“.", b.titel))
    }
}

impl Kern {
    /// Setzt mehrere Werte; liefert die Schlüssel, die einen Neustart brauchen.
    pub fn einstellen(&mut self, neu: &serde_json::Map<String, Value>, von: &str, jetzt: i64) -> Ergebnis<Vec<String>> {
        for (k, v) in neu {
            let b = beschreibung(k).ok_or_else(|| Fehler::neu(k, "Unbekannte Einstellung"))?;
            pruefen(b, v).map_err(|t| Fehler::neu(k, t))?;
        }
        let mut neustart = Vec::new();
        for (k, v) in neu {
            if self.einstellungen.wert(k) == *v {
                continue;
            }
            let b = beschreibung(k).expect("geprüft");
            if b.neustart {
                neustart.push(k.clone());
            }
            self.einstellungen.werte.insert(k.clone(), v.clone());
            self.ausgang.push(super::Aenderung::Setzen { art: ART, id: k.clone(), daten: v.clone() });
            let zeigen = if matches!(b.form, Geheim) { "(geändert)".to_string() } else { v.to_string() };
            self.protokollieren("admin", &format!("{von}: {} = {zeigen}", b.titel), "", jetzt);
        }
        Ok(neustart)
    }

    /// Ist ein SMTP-Zugang eingetragen?
    pub fn mail_moeglich(&self) -> bool {
        !self.einstellungen.text("smtp_host").is_empty() && !self.einstellungen.text("smtp_absender").is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vorgabe_aus_text_wird_geprueft() {
        let b = |k| beschreibung(k).unwrap();
        assert_eq!(aus_text(b("max_spieler"), "32"), Some(json!(32)));
        assert_eq!(aus_text(b("max_spieler"), "999"), None);
        assert_eq!(aus_text(b("oeffentlich"), "ja"), Some(json!(true)));
        assert_eq!(aus_text(b("name"), "Mein Server"), Some(json!("Mein Server")));
        assert_eq!(aus_text(b("registrierung"), "kaputt"), None);
        assert_eq!(aus_text(b("name"), ""), None);
    }
}
