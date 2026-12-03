//! Kopplung Spielserver ↔ Dienst: Geheimnis, Token-Prüfung, Sperre, Chat, Rauswurf.
mod hilfe;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn verbinden(d: &hilfe::Dienst, geheimnis: &str) -> Ws {
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{}/", d.kopplung)).await.unwrap();
    ws.send(Message::Text(json!({"typ": "hallo", "geheimnis": geheimnis}).to_string())).await.unwrap();
    ws
}

async fn lesen(ws: &mut Ws) -> Option<Value> {
    let m = tokio::time::timeout(std::time::Duration::from_secs(3), ws.next()).await.ok()??.ok()?;
    serde_json::from_str(m.to_text().ok()?).ok()
}

async fn senden(ws: &mut Ws, v: Value) {
    ws.send(Message::Text(v.to_string())).await.unwrap();
}

#[tokio::test]
async fn falsches_geheimnis_wird_getrennt() {
    let d = hilfe::starten().await;
    let mut ws = verbinden(&d, "falsch").await;
    assert!(lesen(&mut ws).await.is_none());
}

#[tokio::test]
async fn beitritt_sperre_chat_und_rauswurf() {
    let mut d = hilfe::starten().await;
    d.als_betreiber().await;
    d.post("/api/admin/einstellungen", json!({"registrierung": "offen"})).await;
    let (_, a) = d
        .post(
            "/api/spiel/registrieren",
            json!({"nick": "Anna", "email": "anna@example.org", "passwort": "geheim12345"}),
        )
        .await;
    let geheimnis = d.app.konfig.geheimnis.clone();
    let mut ws = verbinden(&d, &geheimnis).await;
    let e = lesen(&mut ws).await.unwrap();
    assert_eq!(e["typ"], "einstellungen");
    senden(&mut ws, json!({"typ": "token_pruefen", "anfrage": 7, "token": a["sitzung"]})).await;
    let t = lesen(&mut ws).await.unwrap();
    assert_eq!(
        (t["typ"].as_str(), t["anfrage"].as_i64(), t["nick"].as_str()),
        (Some("token_ok"), Some(7), Some("Anna"))
    );
    let konto = t["konto"].as_str().unwrap().to_string();
    senden(&mut ws, json!({"typ": "ereignis", "art": "beitritt", "konto": konto, "text": "Anna kommt"})).await;
    senden(&mut ws, json!({"typ": "chat", "anfrage": 1, "konto": konto, "name": "Anna", "text": "Hallo Stadt"})).await;
    assert_eq!(lesen(&mut ws).await.unwrap()["typ"], "chat_id");
    let (_, c) = d.get("/api/admin/chat").await;
    assert_eq!(c["zeilen"][0]["zeile"]["text"], "Hallo Stadt");
    let (_, u) = d.get("/api/admin/uebersicht").await;
    assert_eq!(u["online"], json!(["Anna"]));
    d.post(&format!("/api/admin/konten/{konto}/stumm"), json!({"minuten": 10})).await;
    assert_eq!(lesen(&mut ws).await.unwrap()["typ"], "stumm");
    d.post(&format!("/api/admin/konten/{konto}/sperren"), json!({"art": "bann", "grund": "Test"})).await;
    let trennen = lesen(&mut ws).await.unwrap();
    assert_eq!((trennen["typ"].as_str(), trennen["konto"].as_str()), (Some("trennen"), Some(konto.as_str())));
    senden(&mut ws, json!({"typ": "token_pruefen", "anfrage": 8, "token": a["sitzung"]})).await;
    assert_eq!(lesen(&mut ws).await.unwrap()["typ"], "token_falsch");
    senden(&mut ws, json!({"typ": "messwerte", "online": 3, "tick_ms": 1.5, "laufzeit": 60, "karte": "neontal"})).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let (_, u) = d.get("/api/admin/uebersicht").await;
    assert_eq!(u["messwerte"]["hoechst_heute"], 3);
    drop(ws);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let (_, p) = d.get("/api/admin/protokoll?art=ausfall").await;
    assert_eq!(p["eintraege"].as_array().unwrap().len(), 1, "Trennung steht im Protokoll");
}
