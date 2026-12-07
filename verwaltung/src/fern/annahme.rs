//! Accepting iroh connections: first the access stream (password/token), then every
//! further stream goes to the game server (`{"typ":"spiel"}` → WebSocket) or the game API
//! (`{"typ":"konto"}` → HTTP to our own web address) or the companion layer
//! (`{"typ":"companion"}`, `crate::companion`). See `rahmen.rs`.
use super::rahmen::{json_lesen, json_schreiben, lesen, schreiben};
use super::zugang::Ergebnis;
use super::{melden::id_text, FernRef, Verbindung};
use crate::app::Geteilt;
use crate::zeit::jetzt;
use futures_util::{SinkExt, StreamExt};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::TransportAddr;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

/// Maximum number of concurrent connections (overload protection).
pub const MAX_VERBINDUNGEN: usize = 256;
/// Maximum number of open streams per connection.
const MAX_STROEME: u32 = 8;

pub async fn schleife(app: Geteilt, fern: FernRef) {
    while let Some(ein) = fern.endpoint.accept().await {
        if fern.verbindungen.lock().unwrap_or_else(|e| e.into_inner()).len() >= MAX_VERBINDUNGEN {
            ein.refuse();
            continue;
        }
        let (app, fern) = (app.clone(), fern.clone());
        tokio::spawn(async move {
            let Ok(Ok(conn)) = tokio::time::timeout(Duration::from_secs(15), async { ein.await }).await else {
                return;
            };
            conn.set_max_concurrent_bi_streams(MAX_STROEME.into());
            if let Err(e) = verbindung(&app, &fern, conn.clone()).await {
                tracing::debug!("iroh-Verbindung beendet: {e}");
            }
            fern.verbindungen.lock().unwrap_or_else(|e| e.into_inner()).remove(&conn.stable_id());
        });
    }
}

async fn verbindung(app: &Geteilt, fern: &FernRef, conn: Connection) -> std::io::Result<()> {
    let wer = id_text(&conn.remote_id());
    if !zugang(fern, &wer, &conn).await? {
        // Wait briefly so the answer arrives, then close.
        tokio::time::sleep(Duration::from_millis(300)).await;
        conn.close(1u32.into(), b"kein Zugang");
        return Ok(());
    }
    let v = Verbindung {
        knoten: wer[..8].to_string(),
        seit: jetzt(),
        direkt: false,
        rtt_ms: 0,
        weg: String::new(),
        leitung: Some(conn.clone()),
    };
    fern.verbindungen.lock().unwrap_or_else(|e| e.into_inner()).insert(conn.stable_id(), v);
    tokio::spawn(wege_beobachten(fern.clone(), conn.clone()));
    loop {
        let (s, r) = match conn.accept_bi().await {
            Ok(x) => x,
            Err(_) => return Ok(()),
        };
        let (app, fern, conn) = (app.clone(), fern.clone(), conn.clone());
        tokio::spawn(async move {
            if let Err(e) = strom(&app, &fern, &conn, s, r).await {
                tracing::debug!("Strom beendet: {e}");
            }
        });
    }
}

/// First stream: check password or token and answer; true = admitted.
async fn zugang(fern: &FernRef, wer: &str, conn: &Connection) -> std::io::Result<bool> {
    let (mut s, mut r) = tokio::time::timeout(Duration::from_secs(10), conn.accept_bi())
        .await
        .map_err(|_| std::io::Error::other("kein Zugangsstrom"))?
        .map_err(std::io::Error::other)?;
    let anfrage = json_lesen(&mut r, 10).await?;
    if anfrage["typ"] != "zugang" {
        return Ok(false);
    }
    let ergebnis = fern.zugang.lock().unwrap_or_else(|e| e.into_inner()).pruefen(wer, &anfrage, jetzt());
    if matches!(ergebnis, Ergebnis::Ok(Some(_))) {
        fern.zugang_speichern();
    }
    if matches!(ergebnis, Ergebnis::Falsch) {
        tracing::warn!(knoten = %&wer[..8], "Serverpasswort falsch");
    }
    json_schreiben(&mut s, &ergebnis.antwort()).await?;
    let _ = s.finish();
    Ok(matches!(ergebnis, Ergebnis::Ok(_)))
}

/// Every 2 s records whether the connection is direct or via the relay, and counts relay bytes.
async fn wege_beobachten(fern: FernRef, conn: Connection) {
    let mut relay_vorher = 0u64;
    while conn.close_reason().is_none() {
        let (mut direkt, mut rtt, mut weg, mut relay) = (false, 0, String::new(), 0u64);
        for p in conn.paths().iter() {
            if p.is_relay() {
                let st = p.stats();
                relay += st.udp_tx.bytes + st.udp_rx.bytes;
            }
            if p.is_selected() {
                direkt = p.is_ip();
                rtt = p.rtt().as_millis() as u64;
                weg = match p.remote_addr() {
                    TransportAddr::Ip(a) => a.to_string(),
                    TransportAddr::Relay(u) => u.to_string(),
                    other => format!("{other:?}"),
                };
            }
        }
        fern.relay_bytes.fetch_add(relay.saturating_sub(relay_vorher), Ordering::Relaxed);
        relay_vorher = relay_vorher.max(relay);
        if let Some(v) = fern.verbindungen.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&conn.stable_id()) {
            (v.direkt, v.rtt_ms, v.weg) = (direkt, rtt, weg);
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

async fn strom(
    app: &Geteilt,
    fern: &FernRef,
    conn: &Connection,
    mut s: SendStream,
    mut r: RecvStream,
) -> std::io::Result<()> {
    let kopf = json_lesen(&mut r, 10).await?;
    match kopf["typ"].as_str() {
        Some("spiel") => {
            let url = spiel_url(&app.konfig.spiel_ws, &app.konfig.geheimnis, &herkunft(conn).await, jetzt());
            spiel(&url, s, r).await
        }
        Some("companion") => crate::companion::bedienen(app, &kopf, s, r).await,
        Some("konto") => {
            let antwort = konto(fern.web, &kopf).await;
            json_schreiben(&mut s, &antwort).await?;
            let _ = s.finish();
            Ok(())
        }
        _ => {
            json_schreiben(&mut s, &json!({"status": 400, "body": {"text": "unbekannter Strom"}})).await?;
            let _ = s.finish();
            Ok(())
        }
    }
}

/// Guest address for the game server: IP of the direct path (wait up to 1.5 s for
/// hole punching to finish), otherwise `iroh:<start of the node ID>` (path via the relay).
async fn herkunft(conn: &Connection) -> String {
    for _ in 0..15 {
        let paths = conn.paths();
        let ip = paths.iter().filter(|p| p.is_selected()).find_map(|p| match p.remote_addr() {
            TransportAddr::Ip(a) => Some(a.ip().to_canonical().to_string()),
            _ => None,
        });
        if let Some(ip) = ip {
            return ip;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    format!("iroh:{}", &id_text(&conn.remote_id())[..16])
}

/// WebSocket address of the game server with the guest's origin, signed with the
/// service secret (HMAC-SHA256 over `nivo-fern:<ip>:<zeit>`; checked by `FernOrigin` in the game).
pub fn spiel_url(basis: &str, geheimnis: &str, ip: &str, t: i64) -> String {
    use hmac::{Hmac, Mac};
    let mut m = Hmac::<sha2::Sha256>::new_from_slice(geheimnis.as_bytes()).expect("HMAC nimmt jede Länge");
    m.update(format!("nivo-fern:{ip}:{t}").as_bytes());
    let mac = hex::encode(m.finalize().into_bytes());
    format!("{}/?fern_ip={ip}&fern_zeit={t}&fern_mac={mac}", basis.trim_end_matches('/'))
}

/// Forwards frames ↔ WebSocket text messages to the local game server.
async fn spiel(url: &str, mut s: SendStream, mut r: RecvStream) -> std::io::Result<()> {
    let (ws, _) =
        tokio_tungstenite::connect_async(url).await.map_err(|e| std::io::Error::other(format!("Spielserver: {e}")))?;
    let (mut ws_aus, mut ws_ein) = ws.split();
    let hin = async {
        while let Some(rahmen) = lesen(&mut r).await? {
            let text = String::from_utf8(rahmen).map_err(|_| std::io::Error::other("kein UTF-8"))?;
            ws_aus.send(Message::Text(text)).await.map_err(std::io::Error::other)?;
        }
        let _ = ws_aus.close().await;
        Ok::<_, std::io::Error>(())
    };
    let zurueck = async {
        while let Some(m) = ws_ein.next().await {
            match m.map_err(std::io::Error::other)? {
                Message::Text(t) => schreiben(&mut s, t.as_bytes()).await?,
                Message::Close(_) => break,
                _ => {}
            }
        }
        let _ = s.finish();
        Ok::<_, std::io::Error>(())
    };
    tokio::select! { e = hin => e, e = zurueck => e }
}

/// A request to our own game API (`/api/spiel/…`).
async fn konto(mut ziel: std::net::SocketAddr, kopf: &Value) -> Value {
    let pfad = kopf["pfad"].as_str().unwrap_or("");
    if !pfad.starts_with("/api/spiel/") || pfad.contains("..") {
        return json!({"status": 404, "body": {"text": "unbekannter Pfad"}});
    }
    if ziel.ip().is_unspecified() {
        ziel.set_ip(std::net::Ipv4Addr::LOCALHOST.into());
    }
    let url = format!("http://{ziel}{pfad}");
    let c = reqwest::Client::new();
    let anfrage = if kopf["methode"] == "GET" { c.get(&url) } else { c.post(&url).json(&kopf["body"]) };
    match anfrage.timeout(Duration::from_secs(15)).send().await {
        Ok(a) => {
            let status = a.status().as_u16();
            json!({"status": status, "body": a.json::<Value>().await.unwrap_or_default()})
        }
        Err(e) => json!({"status": 502, "body": {"text": format!("Verwaltung: {e}")}}),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn spiel_url_unterschreibt_herkunft() {
        // Same check value as in the game (tests/unit/test_fern.gd).
        let url = super::spiel_url("ws://spielserver:24560/", &"g".repeat(32), "203.0.113.7", 1_700_000_000);
        assert_eq!(
            url,
            "ws://spielserver:24560/?fern_ip=203.0.113.7&fern_zeit=1700000000\
             &fern_mac=16e5a5553c30ce8f5b4929948da8e3b85812f9dbbf63c928459171905daca5c3"
        );
    }
}
