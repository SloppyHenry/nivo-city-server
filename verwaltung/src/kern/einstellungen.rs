//! All settings in one place as data: validation, UI and the file for
//! the game server are derived from it.
use super::{Ergebnis, Fehler, Kern};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const ART: &str = "einstellung";
mod liste;
pub use liste::{ALLE, WETTERLAGEN};
use Form::*;
/// Central list service (coordinator) that all servers point to by default.
pub const LISTENDIENST: &str = "https://nivo-game.de";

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
    /// Never returned, only "set" (SMTP password).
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
    /// true: only takes effect after restarting the game server.
    pub neustart: bool,
    /// true: belongs in the file for the game server.
    pub spiel: bool,
}
/// Default value; `NPV_VORGABE_<SCHLUESSEL>` from the environment replaces it (installer).
/// Stored values always take precedence.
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

/// Stored values; missing ones have their default.
#[derive(Default)]
pub struct Werte {
    werte: BTreeMap<String, Value>,
}

impl Werte {
    pub fn laden(&mut self, k: &str, v: Value) {
        // Formerly `chat_tage` (1–365); a stored `chat_stunden` takes precedence.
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

    /// Values for the game server (file `einstellungen.json`).
    pub fn fuer_spiel(&self) -> Value {
        let mut m: serde_json::Map<String, Value> =
            ALLE.iter().filter(|b| b.spiel).map(|b| (b.schluessel.into(), self.wert(b.schluessel))).collect();
        m.insert("wetter".into(), self.wetter());
        m.insert("wetter_manuell".into(), self.wetter_manuell());
        Value::Object(m)
    }

    /// Weather settings in the game's form (season, frequency, allowed situations).
    fn wetter(&self) -> Value {
        let haeufigkeit = match self.text("wetter_haeufigkeit").as_str() {
            "nie" => 0.0,
            "selten" => 0.5,
            "oft" => 2.0,
            _ => 1.0,
        };
        let erlaubt: Vec<&str> = WETTERLAGEN.iter().copied().filter(|l| self.wahr(&format!("wetter_{l}"))).collect();
        json!({"jahreszeit": self.text("wetter_jahreszeit"), "haeufigkeit": haeufigkeit, "erlaubt": erlaubt})
    }

    /// The manual weather order: situation ("" = automatic), hours (0 = until revoked), number.
    fn wetter_manuell(&self) -> Value {
        let jetzt = self.text("wetter_jetzt");
        let lage = if jetzt == "automatisch" { String::new() } else { jetzt };
        let stunden: f64 = self.text("wetter_dauer").split(' ').next().and_then(|z| z.parse().ok()).unwrap_or(0.0);
        json!({"lage": lage, "stunden": stunden, "nr": self.zahl("wetter_auftrag")})
    }

    /// All values for the UI; secrets only as "set".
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
    /// Sets several values; returns the keys that need a restart.
    pub fn einstellen(&mut self, neu: &serde_json::Map<String, Value>, von: &str, jetzt: i64) -> Ergebnis<Vec<String>> {
        for (k, v) in neu {
            let b = beschreibung(k).ok_or_else(|| Fehler::neu(k, "Unbekannte Einstellung"))?;
            pruefen(b, v).map_err(|t| Fehler::neu(k, t))?;
        }
        let mut neu = neu.clone();
        if neu.contains_key("wetter_jetzt") || neu.contains_key("wetter_dauer") {
            // A new manual weather choice gets a new number, so the game applies it once.
            neu.insert("wetter_auftrag".into(), json!(jetzt.max(self.einstellungen.zahl("wetter_auftrag") + 1)));
        }
        let mut neustart = Vec::new();
        for (k, v) in &neu {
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

    /// Is SMTP access configured?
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

    #[test]
    fn welt_werte_gehen_ans_spiel() {
        let w = Werte::default();
        let spiel = w.fuer_spiel();
        assert_eq!(spiel["verkehr_max_autos"], json!(400));
        assert_eq!(spiel["taxi"], json!(true));
        assert_eq!(spiel["taxi_grundpreis"], json!(5));
        assert_eq!(spiel["taxi_meter_je_cr"], json!(250));
        let b = |k| beschreibung(k).unwrap();
        assert_eq!(aus_text(b("taxi_meter_je_cr"), "5"), None, "at least 10 m per CR");
        assert_eq!(aus_text(b("verkehr_max_autos"), "1001"), None);
        assert!(b("verkehr_max_autos").neustart && !b("taxi_grundpreis").neustart);
    }

    #[test]
    fn parken_und_laeden_gehen_als_bool_und_ganzzahl_ans_spiel() {
        let spiel = Werte::default().fuer_spiel();
        assert_eq!(spiel["parken"], json!(true));
        assert_eq!(spiel["parken_dichte"], json!(60));
        assert_eq!(spiel["laeden"], json!(true));
        assert_eq!(spiel["laeden_preis_prozent"], json!(100));
        assert!(spiel["parken_dichte"].is_i64() && spiel["laeden_preis_prozent"].is_i64());
        let b = |k| beschreibung(k).unwrap();
        assert_eq!(aus_text(b("parken"), "nein"), Some(json!(false)));
        assert_eq!(aus_text(b("parken_dichte"), "0"), Some(json!(0)));
        assert_eq!(aus_text(b("parken_dichte"), "101"), None);
        assert_eq!(aus_text(b("laeden_preis_prozent"), "9"), None, "at least 10 %");
        assert_eq!(aus_text(b("laeden_preis_prozent"), "1000"), Some(json!(1000)));
        let live = ["parken", "parken_dichte", "laeden", "laeden_preis_prozent"];
        assert!(live.iter().all(|k| b(k).gruppe == "welt" && !b(k).neustart));
    }

    #[test]
    fn wetter_geht_als_ganzes_ans_spiel() {
        let mut w = Werte::default();
        let spiel = w.fuer_spiel();
        assert_eq!(spiel["wetter"]["jahreszeit"], json!("winter"));
        assert_eq!(spiel["wetter"]["haeufigkeit"], json!(1.0));
        assert_eq!(spiel["wetter"]["erlaubt"].as_array().unwrap().len(), 10);
        assert_eq!(spiel["wetter_manuell"], json!({"lage": "", "stunden": 0.0, "nr": 0}));
        assert!(spiel.get("wetter_regen").is_none(), "single switches stay in the service");
        w.laden("wetter_schnee", json!(false));
        w.laden("wetter_haeufigkeit", json!("oft"));
        w.laden("wetter_jetzt", json!("gewitter"));
        w.laden("wetter_dauer", json!("3 stunden"));
        let spiel = w.fuer_spiel();
        assert!(!spiel["wetter"]["erlaubt"].as_array().unwrap().contains(&json!("schnee")));
        assert_eq!(spiel["wetter"]["haeufigkeit"], json!(2.0));
        assert_eq!(spiel["wetter_manuell"]["lage"], json!("gewitter"));
        assert_eq!(spiel["wetter_manuell"]["stunden"], json!(3.0));
    }
}
