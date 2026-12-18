//! Validate map bundles (`*.npkarte`) and store them in the game server's map folder.
//! Format: `{format: "nivo-city-karte", version: 1, name, dateien: {datei: base64}}`.
use crate::karten_inhalt::{inhalt, Inhalt};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "nivo-city-karte";
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
pub const EINGEBAUT: &str = "neontal";
const DATEIEN: &[&str] = &["karte.json", "hoehe.png", "viertel.png", "vorschau.png"];
/// File name and content.
pub type Dateien = Vec<(String, Vec<u8>)>;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Serialize, PartialEq)]
pub struct Karte {
    pub id: String,
    pub name: String,
    pub groesse: u64,
    pub geaendert: i64,
    pub eingebaut: bool,
    /// Content overview of `karte.json`; None for the built-in map.
    pub inhalt: Option<Inhalt>,
}

pub fn gueltige_id(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Validate a bundle; returns (folder name, files).
pub fn entpacken(b: &Value) -> Result<(String, Dateien), String> {
    if b["format"] != FORMAT || b["version"] != 1 {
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

/// Write files to `<karten>/<id>/` (a previously filled folder is replaced).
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

/// Content overview of the `karte.json` among [dateien] (validated by [entpacken]).
pub fn inhalt_der_dateien(dateien: &[(String, Vec<u8>)]) -> Inhalt {
    let json = dateien.iter().find(|(n, _)| n == "karte.json").map(|(_, d)| d.as_slice()).unwrap_or(b"{}");
    inhalt(&serde_json::from_slice(json).unwrap_or_default())
}

/// Content overview of the stored map [id]; None for the built-in or a missing one.
pub fn inhalt_von(karten: &Path, id: &str) -> Option<Inhalt> {
    if !gueltige_id(id) || id == EINGEBAUT {
        return None;
    }
    let daten = std::fs::read(karten.join(id).join("karte.json")).ok()?;
    serde_json::from_slice::<Value>(&daten).ok().map(|v| inhalt(&v))
}

pub fn loeschen(karten: &Path, id: &str) -> Result<(), String> {
    if !gueltige_id(id) {
        return Err("Ungültiger Name".into());
    }
    std::fs::remove_dir_all(karten.join(id)).map_err(|e| e.to_string())
}

pub fn liste(karten: &Path) -> Vec<Karte> {
    let mut out = vec![Karte {
        id: EINGEBAUT.into(),
        name: "Neontal".into(),
        groesse: 0,
        geaendert: 0,
        eingebaut: true,
        inhalt: None,
    }];
    let Ok(eintraege) = std::fs::read_dir(karten) else { return out };
    for e in eintraege.flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        let datei: PathBuf = e.path().join("karte.json");
        let Ok(meta) = std::fs::metadata(&datei) else { continue };
        if !gueltige_id(&id) {
            continue;
        }
        let json = std::fs::read(&datei).ok().and_then(|d| serde_json::from_slice::<Value>(&d).ok());
        let name = json.as_ref().and_then(|v| v["name"].as_str().map(String::from)).unwrap_or(id.clone());
        let geaendert = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        let inhalt = json.as_ref().map(inhalt);
        out.push(Karte { id, name, groesse: meta.len(), geaendert, eingebaut: false, inhalt });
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
        assert_eq!(l[1].inhalt.as_ref().map(|i| i.version), Some(2));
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
    fn volle_karte_bleibt_byte_gleich_und_zeigt_inhalt() {
        let karte = crate::karten_inhalt::tests::volle_karte();
        let roh = format!("{{\n\t\"x\": 1,\n{}", &karte.to_string()[1..]);
        let b = json!({"format": FORMAT, "version": 1, "name": "voll", "dateien": {"karte.json": B64.encode(&roh)}});
        let (id, dateien) = entpacken(&b).unwrap();
        assert_eq!(inhalt_der_dateien(&dateien).tunnel, 1);
        let ordner = std::env::temp_dir().join(format!("npv_karten_{}", crate::geheim::zufall_hex(4)));
        ablegen(&ordner, &id, &dateien).unwrap();
        assert_eq!(std::fs::read(ordner.join("voll/karte.json")).unwrap(), roh.as_bytes(), "Bytes unverändert");
        let i = inhalt_von(&ordner, "voll").unwrap();
        assert_eq!((i.version, i.fluesse, i.seen, i.bruecken), (3, 2, 1, 2));
        assert_eq!(liste(&ordner)[1].inhalt, Some(i));
        assert_eq!(inhalt_von(&ordner, EINGEBAUT), None);
        std::fs::remove_dir_all(ordner).ok();
    }
}
