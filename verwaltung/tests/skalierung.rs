//! Zwei Instanzen auf einer gemeinsamen Ablage (Datei; im Betrieb MariaDB): Anmeldung,
//! Sitzung, Bremse und Aufträge an den Spielserver gelten über beide Instanzen.
mod hilfe;
use futures_util::{SinkExt, StreamExt};
use npv_verwaltung::konfig::Konfig;
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;

async fn zwei() -> (hilfe::Dienst, hilfe::Dienst) {
    let ordner = std::env::temp_dir().join(format!("npv_skal_{}", npv_verwaltung::geheim::zufall_hex(4)));
    std::fs::create_dir_all(&ordner).unwrap();
    let db = format!("datei:{}", ordner.join("ablage.json").display());
    let konfig = |name: &str| Konfig { db: db.clone(), instanz: name.into(), ..Konfig::test(ordner.clone()) };
    let eins = hilfe::mit_konfig(konfig("eins")).await;
    let zwei = hilfe::mit_konfig(konfig("zwei")).await;
    (eins, zwei)
}

#[tokio::test]
async fn sitzung_gilt_auf_beiden_instanzen() {
    let (mut eins, mut zwei) = zwei().await;
    eins.als_betreiber().await;
    zwei.cookie = eins.cookie.clone();
    zwei.csrf = eins.csrf.clone();
    let (st, ich) = zwei.get("/api/admin/ich").await;
    assert_eq!(st, 200, "Sitzung von Instanz eins gilt auf zwei: {ich}");
    assert_eq!(zwei.post("/api/admin/einstellungen", json!({"name": "Probe"})).await.0, 200);
    let (_, e) = eins.get("/api/admin/einstellungen").await;
    assert!(e.to_string().contains("Probe"), "Änderung von zwei sichtbar auf eins");
    assert_eq!(zwei.post("/api/admin/abmelden", json!({})).await.0, 200);
    assert_eq!(eins.get("/api/admin/ich").await.0, 401, "Abmeldung gilt überall");
}

#[tokio::test]
async fn bremse_und_spielkonten_ueber_beide() {
    let (mut eins, zwei) = zwei().await;
    eins.als_betreiber().await;
    eins.post("/api/admin/einstellungen", json!({"registrierung": "offen", "email_bestaetigung": false})).await;
    let reg = json!({"nick": "Anna", "email": "anna@example.org", "passwort": "geheim12345"});
    assert_eq!(zwei.post("/api/spiel/registrieren", reg).await.0, 200);
    let (st, _) = eins.post("/api/spiel/anmelden", json!({"kennung": "Anna", "passwort": "geheim12345"})).await;
    assert_eq!(st, 200, "auf zwei registriert, auf eins angemeldet");
    for i in 0..6 {
        let d = if i % 2 == 0 { &eins } else { &zwei };
        d.post("/api/spiel/anmelden", json!({"kennung": "Anna", "passwort": "falsch"})).await;
    }
    let (_, f) = eins.post("/api/spiel/anmelden", json!({"kennung": "Anna", "passwort": "geheim12345"})).await;
    assert!(f["text"].as_str().unwrap_or("").contains("warten"), "Bremse zählt über beide: {f}");
}

#[tokio::test]
async fn auftrag_von_zwei_erreicht_den_spielserver_an_eins() {
    let (mut eins, mut zwei) = zwei().await;
    eins.als_betreiber().await;
    zwei.cookie = eins.cookie.clone();
    zwei.csrf = eins.csrf.clone();
    let url = format!("ws://{}/", eins.kopplung);
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let hallo = json!({"typ": "hallo", "geheimnis": "g".repeat(32)});
    ws.send(Message::Text(hallo.to_string())).await.unwrap();
    assert_eq!(lesen(&mut ws).await["typ"], "einstellungen");
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let (st, a) = zwei.post("/api/admin/rundruf", json!({"text": "Hallo von zwei"})).await;
    assert_eq!(st, 200, "{a}");
    let m = lesen(&mut ws).await;
    assert_eq!(m["typ"], "nachricht_an_alle", "{m}");
}

async fn lesen(
    ws: &mut tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
) -> Value {
    let m = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
    serde_json::from_str(m.to_text().unwrap()).unwrap()
}
