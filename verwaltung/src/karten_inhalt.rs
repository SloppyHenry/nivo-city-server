//! What a map contains and needs (`karte.json`, map format v3 with `braucht`), and whether the
//! running game server can load it (`kartenformat` from its metrics).
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Overview of a map for the admin list.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Inhalt {
    /// Format version of `karte.json`.
    pub version: u64,
    /// Features the map needs (`braucht`, sorted as in the file).
    pub braucht: Vec<String>,
    pub gelaende: bool,
    pub fluesse: u64,
    pub seen: u64,
    /// Segments built as bridge (`bauart`) plus old canal bridges (`kind` `bruecke`).
    pub bruecken: u64,
    pub tunnel: u64,
    /// Total length of all streets (`kind` `strasse`) in meters, along the polylines.
    pub strassen_m: f64,
}

/// What a game server understands: highest format version and known features.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Kann {
    pub version: u64,
    pub merkmale: Vec<String>,
}

impl Kann {
    /// From the game server's `kartenformat`; None if missing or broken (older game server).
    pub fn aus(v: &Value) -> Option<Kann> {
        let k: Kann = serde_json::from_value(v.clone()).ok()?;
        let merkmale = k.merkmale.iter().take(64).map(|m| crate::regeln::reiner_text(m, 40)).collect();
        (k.version >= 1).then_some(Kann { version: k.version, merkmale })
    }
}

/// Overview of the parsed `karte.json` [v]. Only reads; the file itself stays untouched.
pub fn inhalt(v: &Value) -> Inhalt {
    let leer = Vec::new();
    let liste = |w: &Value| w.as_array().unwrap_or(&leer).clone();
    let mut out = Inhalt {
        version: v["version"].as_f64().map_or(0, |f| f.max(0.0) as u64),
        braucht: liste(&v["braucht"]).iter().filter_map(|m| m.as_str().map(String::from)).collect(),
        gelaende: v["gelaende"].as_object().is_some_and(|g| !g.is_empty()),
        ..Inhalt::default()
    };
    for g in liste(&v["gelaende"]["gewaesser"]) {
        match g["art"].as_str() {
            Some("fluss") => out.fluesse += 1,
            Some("see") => out.seen += 1,
            _ => {}
        }
    }
    let knoten: std::collections::HashMap<i64, (f64, f64)> = liste(&v["knoten"])
        .iter()
        .filter_map(|k| Some((k["id"].as_f64()? as i64, (k["x"].as_f64()?, k["z"].as_f64()?))))
        .collect();
    for s in liste(&v["segmente"]) {
        match (s["bauart"].as_str(), s["kind"].as_str()) {
            (Some("tunnel"), _) => out.tunnel += 1,
            (Some("bruecke"), _) | (_, Some("bruecke")) => out.bruecken += 1,
            _ => {}
        }
        if s["kind"] == "strasse" {
            out.strassen_m += laenge(&s, &knoten);
        }
    }
    out.strassen_m = out.strassen_m.round();
    out
}

/// Length of segment [s] in the xz plane: node a, inner points, node b.
fn laenge(s: &Value, knoten: &std::collections::HashMap<i64, (f64, f64)>) -> f64 {
    let ende = |k: &str| s[k].as_f64().and_then(|id| knoten.get(&(id as i64)).copied());
    let (Some(a), Some(b)) = (ende("a"), ende("b")) else { return 0.0 };
    let mut punkte = vec![a];
    for p in s["points"].as_array().into_iter().flatten() {
        if let (Some(x), Some(z)) = (p[0].as_f64(), p[1].as_f64()) {
            punkte.push((x, z));
        }
    }
    punkte.push(b);
    punkte.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum()
}

/// Ok if the game server [kann] loads a map with [inhalt]; otherwise the German reason.
pub fn passt(inhalt: &Inhalt, kann: &Kann) -> Result<(), String> {
    if inhalt.version > kann.version {
        return Err(format!(
            "Die Karte hat Format {}, der laufende Spielserver kann nur bis {}. Bitte erst den Spielserver aktualisieren.",
            inhalt.version, kann.version
        ));
    }
    let fehlt: Vec<&str> = inhalt.braucht.iter().filter(|m| !kann.merkmale.contains(m)).map(|m| m.as_str()).collect();
    if !fehlt.is_empty() {
        return Err(format!(
            "Die Karte braucht {}; das kann der laufende Spielserver noch nicht. Bitte erst den Spielserver aktualisieren.",
            fehlt.join(", ")
        ));
    }
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    pub fn volle_karte() -> Value {
        json!({
            "version": 3, "name": "Voll", "braucht": ["bauart", "gewaesser", "profil"],
            "knoten": [{"id": 1, "x": 0, "z": 0}, {"id": 2, "x": 30, "z": 40}, {"id": 3, "x": 30, "z": 100}],
            "segmente": [
                {"id": 1, "a": 1, "b": 2, "kind": "strasse", "points": [], "profil": [[0, 1], [50, 2]]},
                {"id": 2, "a": 2, "b": 3, "kind": "strasse", "points": [[30, 70, 0]], "bauart": "tunnel"},
                {"id": 3, "a": 1, "b": 3, "kind": "gleis", "points": [], "bauart": "bruecke"},
                {"id": 4, "a": 1, "b": 2, "kind": "bruecke", "points": []}
            ],
            "gelaende": {"zelle": 8, "gewaesser": [
                {"art": "fluss", "punkte": []}, {"art": "fluss", "punkte": []}, {"art": "see", "punkt": [0, 0]}
            ]},
            "kuenftig": {"unbekannt": true}
        })
    }

    #[test]
    fn uebersicht_zaehlt_inhalte() {
        let i = inhalt(&volle_karte());
        assert_eq!((i.version, i.gelaende, i.fluesse, i.seen, i.bruecken, i.tunnel), (3, true, 2, 1, 2, 1));
        assert_eq!(i.braucht, ["bauart", "gewaesser", "profil"]);
        assert_eq!(i.strassen_m, 110.0);
        let flach = inhalt(&json!({"version": 1, "name": "F", "knoten": []}));
        assert_eq!((flach.version, flach.gelaende, flach.strassen_m), (1, false, 0.0));
    }

    #[test]
    fn version_und_merkmale_gegen_spielserver() {
        let i = inhalt(&volle_karte());
        let neu = Kann::aus(&json!({"version": 3, "merkmale": ["profil", "bauart", "gewaesser"]})).unwrap();
        assert!(passt(&i, &neu).is_ok());
        let alt = Kann { version: 2, merkmale: vec![] };
        assert!(passt(&i, &alt).unwrap_err().contains("Format 3, der laufende Spielserver kann nur bis 2"));
        let ohne_wasser = Kann { version: 3, merkmale: vec!["profil".into(), "bauart".into()] };
        assert!(passt(&i, &ohne_wasser).unwrap_err().starts_with("Die Karte braucht gewaesser;"));
        assert_eq!(Kann::aus(&Value::Null), None);
        assert_eq!(Kann::aus(&json!({"version": 0})), None);
    }
}
