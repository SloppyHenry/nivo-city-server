//! Leitungsprotokoll auf den QUIC-Strömen (RELAY.md §2.1). Gleiche Datei im Spiel
//! (`nivo-city/native/rust/src/fern/rahmen.rs`): bei Änderungen beide anpassen.
//!
//! Jede Nachricht ist ein Rahmen aus 4 Bytes Länge (Big Endian) und UTF-8-Text.
//! Erster Strom einer Verbindung: `{"typ":"zugang","passwort":"…","token":"…"}` →
//! `{"ok":true,"token":"…"}` oder `{"ok":false,"grund":"passwort|falsch|gesperrt","text":"…"}`.
//! Danach je Strom ein Kopf: `{"typ":"spiel"}` (danach Spielnachrichten in beide Richtungen)
//! oder `{"typ":"konto","methode":"POST","pfad":"/api/spiel/…","body":{…}}` → `{"status":200,"body":{…}}`.
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// ALPN der Verbindung; neue Fassung bei inkompatiblen Änderungen.
pub const ALPN: &[u8] = b"nivo-city/1";
/// Längster Rahmen in Bytes.
pub const MAX_RAHMEN: usize = 256 * 1024;

/// Liest einen Rahmen; `Ok(None)` am sauberen Ende des Stroms.
pub async fn lesen<R: AsyncRead + Unpin>(r: &mut R) -> std::io::Result<Option<Vec<u8>>> {
    let mut kopf = [0u8; 4];
    match r.read_exact(&mut kopf).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let n = u32::from_be_bytes(kopf) as usize;
    if n > MAX_RAHMEN {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Rahmen zu lang"));
    }
    let mut daten = vec![0u8; n];
    r.read_exact(&mut daten).await?;
    Ok(Some(daten))
}

pub async fn schreiben<W: AsyncWrite + Unpin>(w: &mut W, daten: &[u8]) -> std::io::Result<()> {
    if daten.len() > MAX_RAHMEN {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Rahmen zu lang"));
    }
    let mut puffer = Vec::with_capacity(4 + daten.len());
    puffer.extend_from_slice(&(daten.len() as u32).to_be_bytes());
    puffer.extend_from_slice(daten);
    w.write_all(&puffer).await
}

/// Liest einen Rahmen als JSON; Fehler bei Ende, Unsinn oder Zeitablauf.
pub async fn json_lesen<R: AsyncRead + Unpin>(r: &mut R, sekunden: u64) -> std::io::Result<Value> {
    let dauer = std::time::Duration::from_secs(sekunden);
    let roh = tokio::time::timeout(dauer, lesen(r))
        .await
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "keine Antwort"))??
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "Strom zu"))?;
    serde_json::from_slice(&roh).map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "kein JSON"))
}

pub async fn json_schreiben<W: AsyncWrite + Unpin>(w: &mut W, v: &Value) -> std::io::Result<()> {
    schreiben(w, v.to_string().as_bytes()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rundlauf_und_grenzen() {
        let (mut a, mut b) = tokio::io::duplex(1 << 20);
        schreiben(&mut a, b"hallo").await.unwrap();
        json_schreiben(&mut a, &serde_json::json!({"typ": "spiel"})).await.unwrap();
        assert!(schreiben(&mut a, &vec![0; MAX_RAHMEN + 1]).await.is_err());
        drop(a);
        assert_eq!(lesen(&mut b).await.unwrap().unwrap(), b"hallo");
        assert_eq!(json_lesen(&mut b, 1).await.unwrap()["typ"], "spiel");
        assert!(lesen(&mut b).await.unwrap().is_none(), "sauberes Ende");
    }

    #[tokio::test]
    async fn zu_langer_kopf_wird_abgelehnt() {
        let (mut a, mut b) = tokio::io::duplex(64);
        a.write_all(&((MAX_RAHMEN as u32 + 1).to_be_bytes())).await.unwrap();
        assert!(lesen(&mut b).await.is_err());
    }
}
