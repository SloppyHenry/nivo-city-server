//! Anmeldung beim Koordinator (RELAY.md §5 Schritt 1, Koordinator `liste/src/v1.rs`).
//! Gleiche Datei im Spiel (`nivo-city/native/rust/src/fern/melden.rs`): beide anpassen.
//!
//! Ablauf: `POST /v1/server/herausforderung` → Nonce, dann `nivo-server:<zweck>:<nonce>:<id>`
//! mit dem iroh-Schlüssel signieren und an `/v1/server/<zweck>` schicken.
use iroh::{EndpointAddr, SecretKey};
use serde_json::{json, Value};

/// Abstand der Erneuerungen; der Koordinator nimmt Server nach 120 s ohne Meldung heraus.
pub const ERNEUERN: u64 = 60;

/// Volle Server-ID: öffentlicher Schlüssel als Base32 (klein, ohne Auffüllung, 52 Zeichen).
pub fn id_text(k: &iroh::PublicKey) -> String {
    data_encoding::BASE32_NOPAD.encode(k.as_bytes()).to_ascii_lowercase()
}

/// Volle ID (Base32 oder Hex) → öffentlicher Schlüssel.
pub fn id_lesen(t: &str) -> Option<iroh::PublicKey> {
    let t = t.trim();
    let roh = if t.len() == 64 {
        hex::decode(t).ok()?
    } else {
        data_encoding::BASE32_NOPAD.decode(t.to_ascii_uppercase().as_bytes()).ok()?
    };
    iroh::PublicKey::from_bytes(&roh.try_into().ok()?).ok()
}

/// Eigene Adressen für die Meldung: alle direkten IP-Adressen des Endpoints.
pub fn adressen(a: &EndpointAddr) -> Vec<String> {
    a.ip_addrs().map(|s| s.to_string()).take(16).collect()
}

/// Ein signierter Aufruf; `felder` kommen zur Signatur dazu.
pub async fn aufruf(
    client: &reqwest::Client,
    basis: &str,
    schluessel: &SecretKey,
    zweck: &str,
    felder: Value,
) -> Result<Value, String> {
    let basis = basis.trim_end_matches('/');
    let n: Value = antwort(client.post(format!("{basis}/v1/server/herausforderung")).send().await).await?;
    let nonce = n["nonce"].as_str().ok_or("keine Herausforderung")?.to_string();
    let id = id_text(&schluessel.public());
    let sig = schluessel.sign(format!("nivo-server:{zweck}:{nonce}:{id}").as_bytes());
    let mut m = json!({"id": id, "nonce": nonce, "signatur": hex::encode(sig.to_bytes())});
    if let (Some(o), Value::Object(f)) = (m.as_object_mut(), felder) {
        for (k, v) in f {
            o.entry(k).or_insert(v);
        }
    }
    antwort(client.post(format!("{basis}/v1/server/{zweck}")).json(&m).send().await).await
}

async fn antwort(r: reqwest::Result<reqwest::Response>) -> Result<Value, String> {
    let r = r.map_err(|e| format!("Koordinator nicht erreicht: {e}"))?;
    let status = r.status();
    let v: Value = r.json().await.unwrap_or_default();
    if !status.is_success() {
        return Err(v["text"].as_str().map(String::from).unwrap_or_else(|| format!("Koordinator: {status}")));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_formen() {
        let k = SecretKey::from_bytes(&[3u8; 32]).public();
        let t = id_text(&k);
        assert_eq!(t.len(), 52);
        assert_eq!(id_lesen(&t), Some(k));
        assert_eq!(id_lesen(&t.to_uppercase()), Some(k));
        assert_eq!(id_lesen(&k.to_string()), Some(k), "Hex wie iroh es zeigt");
        assert_eq!(id_lesen("NIVO-7K3Q-M9XA"), None);
    }
}
