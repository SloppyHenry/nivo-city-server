//! Karten-Bündel (`*.npkarte`) prüfen und im Kartenordner des Spielservers ablegen.
//! Format: `{format: "nivo-city-karte", version: 1, name, dateien: {datei: base64}}`.
//! Pakete von vor der Umbenennung (`"neonpixel-karte"`) werden weiter angenommen.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "nivo-city-karte";
/// Formatname vor der Umbenennung.
pub const FORMAT_ALT: &str = "neonpixel-karte";
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
pub const EINGEBAUT: &str = "neontal";
const DATEIEN: &[&str] = &["karte.json", "hoehe.png", "viertel.png", "vorschau.png"];
/// Dateiname und Inhalt.
pub type Dateien = Vec<(String, Vec<u8>)>;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Serialize, PartialEq)]
pub struct Karte {
    pub id: String,
    pub name: String,
    pub groesse: u64,
    pub geaendert: i64,
    pub eingebaut: bool,
}

pub fn gueltige_id(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Bündel prüfen; liefert (Ordnername, Dateien).
pub fn entpacken(b: &Value) -> Result<(String, Dateien), String> {
    if (b["format"] != FORMAT && b["format"] != FORMAT_ALT) || b["version"] != 1 {
        return Err("Kein Karten-Bündel (format/version)".into());
    }
    let id = b["name"].as_str().unwrap_or("");
    if !gueltige_id(id) || id == EINGEBAUT {
        return Err("Ungültiger Kartenname (a–z, 0–9, _ und -, 1–40 Zeichen; nicht „neontal“)".into());
    }
    let dateien = b["dateien"].as_object().ok_or("Dateien fehlen")?;
    let mut out = Vec::new();
    let mut summe = 0;
    for (name, inhalt) in dateien {
        if !DATEIEN.contains(&name.as_str()) {
            return Err(format!("Datei „{name}“ ist in Karten nicht erlaubt"));
        }
        let daten = B64.decode(inhalt.as_str().unwrap_or("")).map_err(|_| format!("{name}: kein Base64"))?;
        summe += daten.len();
        pruefe_datei(name, &daten)?;
        out.push((name.clone(), daten));
    }
    if summe > MAX_BYTES {
        return Err("Karte ist größer als 16 MB".into());
    }
    if !out.iter().any(|(n, _)| n == "karte.json") {
        return Err("karte.json fehlt".into());
    }
    Ok((id.to_string(), out))
}

fn pruefe_datei(name: &str, daten: &[u8]) -> Result<(), String> {
    if name.ends_with(".png") {
        return if daten.starts_with(PNG) { Ok(()) } else { Err(format!("{name} ist kein PNG")) };
    }
    let v: Value = serde_json::from_slice(daten).map_err(|e| format!("karte.json ist kein JSON: {e}"))?;
    if !v["name"].is_string() || !v["version"].is_number() || !v["knoten"].is_array() {
        return Err("karte.json: name, version oder knoten fehlt".into());
    }
    Ok(())
}

/// Dateien in `<karten>/<id>/` schreiben (vorher gefüllter Ordner wird ersetzt).
pub fn ablegen(karten: &Path, id: &str, dateien: &[(String, Vec<u8>)]) -> Result<(), String> {
    let neu = karten.join(format!(".{id}.neu"));
    let _ = std::fs::remove_dir_all(&neu);
    std::fs::create_dir_all(&neu).map_err(|e| e.to_string())?;
    for (name, daten) in dateien {
        std::fs::write(neu.join(name), daten).map_err(|e| e.to_string())?;
    }
    let ziel = karten.join(id);
    let _ = std::fs::remove_dir_all(&ziel);
    std::fs::rename(&neu, &ziel).map_err(|e| e.to_string())
}

pub fn loeschen(karten: &Path, id: &str) -> Result<(), String> {
    if !gueltige_id(id) {
        return Err("Ungültiger Name".into());
    }
    std::fs::remove_dir_all(karten.join(id)).map_err(|e| e.to_string())
}

pub fn liste(karten: &Path) -> Vec<Karte> {
    let mut out =
        vec![Karte { id: EINGEBAUT.into(), name: "Neontal".into(), groesse: 0, geaendert: 0, eingebaut: true }];
    let Ok(eintraege) = std::fs::read_dir(karten) else { return out };
    for e in eintraege.flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        let datei: PathBuf = e.path().join("karte.json");
        let Ok(meta) = std::fs::metadata(&datei) else { continue };
        if !gueltige_id(&id) {
            continue;
        }
        let name = std::fs::read(&datei)
            .ok()
            .and_then(|d| serde_json::from_slice::<Value>(&d).ok())
            .and_then(|v| v["name"].as_str().map(String::from))
            .unwrap_or(id.clone());
        let geaendert = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        out.push(Karte { id, name, groesse: meta.len(), geaendert, eingebaut: false });
    }
    out.sort_by(|a, b| b.eingebaut.cmp(&a.eingebaut).then(a.id.cmp(&b.id)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn buendel(name: &str, karte: &Value) -> Value {
        json!({"format": FORMAT, "version": 1, "name": name, "dateien": {"karte.json": B64.encode(karte.to_string())}})
    }

    #[test]
    fn pruefen_ablegen_listen_loeschen() {
        let karte = json!({"version": 2, "name": "Testtal", "knoten": []});
        let ordner = std::env::temp_dir().join(format!("npv_karten_{}", crate::geheim::zufall_hex(4)));
        let (id, dateien) = entpacken(&buendel("testtal", &karte)).unwrap();
        ablegen(&ordner, &id, &dateien).unwrap();
        let l = liste(&ordner);
        assert_eq!(l.len(), 2);
        assert_eq!(l[1].name, "Testtal");
        loeschen(&ordner, "testtal").unwrap();
        assert_eq!(liste(&ordner).len(), 1);
        std::fs::remove_dir_all(ordner).ok();
    }

    #[test]
    fn schlechtes_wird_abgelehnt() {
        let karte = json!({"version": 2, "name": "T", "knoten": []});
        assert!(entpacken(&buendel("../x", &karte)).is_err());
        assert!(entpacken(&buendel("neontal", &karte)).is_err());
        assert!(entpacken(&json!({"format": "zip"})).is_err());
        let mut b = buendel("ok", &karte);
        b["dateien"]["skript.gd"] = json!(B64.encode("x"));
        assert!(entpacken(&b).is_err());
        let mut b = buendel("ok", &karte);
        b["dateien"]["hoehe.png"] = json!(B64.encode("kein png"));
        assert!(entpacken(&b).is_err());
        assert!(entpacken(&buendel("ok", &json!({"name": "ohne knoten"}))).is_err());
    }

    #[test]
    fn altes_formatname_wird_angenommen() {
        let karte = json!({"version": 2, "name": "Alt", "knoten": []});
        let mut b = buendel("alttal", &karte);
        b["format"] = json!(FORMAT_ALT);
        assert!(entpacken(&b).is_ok());
    }
}
