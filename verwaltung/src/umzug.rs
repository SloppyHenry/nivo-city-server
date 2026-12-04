//! Konten aus G1d (`user://server/konten.json` des Spielservers) in die Ablage übernehmen.
//! Passwort-Einträge (PBKDF2) bleiben gültig und werden beim nächsten Anmelden Argon2id.
use crate::ablage::Ablage;
use crate::kern::konten::{Konto, Sitzung, ART, ART_SITZUNG, PREFIX};
use crate::kern::Aenderung;
use serde_json::Value;

/// Liest die G1d-Datei; liefert die Änderungen für die Ablage.
pub fn umwandeln(daten: &Value) -> Result<Vec<Aenderung>, String> {
    if daten["version"] != 1 {
        return Err("Keine Kontendatei aus G1d (version 1 erwartet)".into());
    }
    let mut out = Vec::new();
    for (id, a) in daten["konten"].as_object().into_iter().flatten() {
        if !id.starts_with(PREFIX) || !a["nick"].is_string() || !a["passwort"].is_object() {
            continue;
        }
        let k = Konto {
            id: id.clone(),
            nick: a["nick"].as_str().unwrap_or("").into(),
            email: a["email"].as_str().unwrap_or("").into(),
            bestaetigt: a["bestaetigt"].as_bool().unwrap_or(false),
            passwort: a["passwort"].clone(),
            angelegt: a["angelegt"].as_i64().unwrap_or(0),
            zuletzt: a["angelegt"].as_i64().unwrap_or(0),
            ..Konto::default()
        };
        out.push(Aenderung::Setzen {
            art: ART,
            id: id.clone(),
            daten: serde_json::to_value(k).map_err(|e| e.to_string())?,
        });
    }
    for (hash, s) in daten["sitzungen"].as_object().into_iter().flatten() {
        let s = Sitzung {
            konto: s["konto"].as_str().unwrap_or("").into(),
            ablauf: s["ablauf"].as_f64().unwrap_or(0.0) as i64,
            seit: s["seit"].as_f64().unwrap_or(0.0) as i64,
        };
        if daten["konten"].get(&s.konto).is_some() {
            out.push(Aenderung::Setzen {
                art: ART_SITZUNG,
                id: hash.clone(),
                daten: serde_json::to_value(s).map_err(|e| e.to_string())?,
            });
        }
    }
    Ok(out)
}

pub async fn ausfuehren(pfad: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(pfad).map_err(|e| format!("{pfad}: {e}"))?;
    let daten: Value = serde_json::from_str(&text).map_err(|e| format!("{pfad}: {e}"))?;
    let aenderungen = umwandeln(&daten)?;
    let anzahl = aenderungen.iter().filter(|a| matches!(a, Aenderung::Setzen { art: ART, .. })).count();
    let db = std::env::var("NPV_DB").unwrap_or_else(|_| "datei:verwaltung.json".into());
    let schluessel = std::env::var("NPV_SCHLUESSEL").unwrap_or_default();
    if schluessel.len() < 32 {
        return Err("NPV_SCHLUESSEL fehlt oder ist kürzer als 32 Zeichen".into());
    }
    let mut ablage = Ablage::oeffnen(&db, "", &schluessel).await?;
    ablage.schreiben(aenderungen).await?;
    println!("{anzahl} Konten übernommen. Der Dienst lädt sie beim nächsten Start.");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn g1d_datei() {
        let d = serde_json::json!({"version": 1,
            "konten": {"konto_00aa": {"id": "konto_00aa", "nick": "Anna", "email": "a@b.de", "bestaetigt": false,
                "passwort": {"salz": "c2FsdA==", "runden": 1, "hash": "eA=="}, "angelegt": 5},
                "boese": {"nick": "x"}},
            "sitzungen": {"abc": {"konto": "konto_00aa", "ablauf": 99.5, "seit": 1.0}, "def": {"konto": "weg"}}});
        let a = super::umwandeln(&d).unwrap();
        assert_eq!(a.len(), 2);
        assert!(super::umwandeln(&serde_json::json!({"version": 2})).is_err());
    }
}
