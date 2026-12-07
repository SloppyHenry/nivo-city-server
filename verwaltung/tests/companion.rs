//! Companion stream over iroh: login like a player, requests through the coupling, events to
//! every device of the account.
mod hilfe;
use futures_util::{SinkExt, StreamExt};
use iroh::endpoint::{presets, Connection, RecvStream, SendStream};
use iroh::{Endpoint, RelayMode};
use npv_verwaltung::fern::rahmen::{json_lesen, json_schreiben, ALPN};
use npv_verwaltung::konfig::Konfig;
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn spiel_lesen(ws: &mut Ws) -> Value {
    let m = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
    serde_json::from_str(m.to_text().unwrap()).unwrap()
}

async fn spiel_senden(ws: &mut Ws, v: Value) {
    ws.send(Message::Text(v.to_string())).await.unwrap();
}

async fn strom(c: &Connection, token: &str) -> (SendStream, RecvStream, Value) {
    let (mut s, mut r) = c.open_bi().await.unwrap();
    json_schreiben(&mut s, &json!({"typ": "companion", "token": token})).await.unwrap();
    let antwort = json_lesen(&mut r, 5).await.unwrap();
    (s, r, antwort)
}

#[tokio::test]
async fn anmelden_anfragen_und_ereignisse() {
    let daten = std::env::temp_dir().join(format!("npv_comp_{}", npv_verwaltung::geheim::zufall_hex(4)));
    let mut k = Konfig::test(daten);
    k.fern = Some("127.0.0.1:0".parse().unwrap());
    k.vermittlung_url = String::new();
    let mut d = hilfe::mit_konfig(k).await;
    d.als_betreiber().await;
    d.post("/api/admin/einstellungen", json!({"registrierung": "offen"})).await;
    let anna = json!({"nick": "Anna", "email": "anna@example.org", "passwort": "geheim12345"});
    let (_, a) = d.post("/api/spiel/registrieren", anna).await;
    let token = a["sitzung"].as_str().unwrap();

    let ziel = d.app.fern.get().expect("Fernzugang").endpoint.addr();
    let ep = Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled).bind().await.unwrap();
    let c = ep.connect(ziel, ALPN).await.unwrap();
    let (mut s, mut r) = c.open_bi().await.unwrap();
    json_schreiben(&mut s, &json!({"typ": "zugang"})).await.unwrap();
    assert_eq!(json_lesen(&mut r, 5).await.unwrap()["ok"], true);

    assert_eq!(strom(&c, token).await.2["ok"], false, "ohne Spielserver");
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{}/", d.kopplung)).await.unwrap();
    spiel_senden(&mut ws, json!({"typ": "hallo", "geheimnis": d.app.konfig.geheimnis})).await;
    assert_eq!(spiel_lesen(&mut ws).await["typ"], "einstellungen");
    assert_eq!(strom(&c, "falsch").await.2["ok"], false);

    let (mut s1, mut r1, ok) = strom(&c, token).await;
    assert_eq!((ok["ok"].as_bool(), ok["nick"].as_str()), (Some(true), Some("Anna")));
    let konto = ok["konto"].as_str().unwrap().to_string();
    let an = spiel_lesen(&mut ws).await;
    assert_eq!((an["typ"].as_str(), an["konto"].as_str()), (Some("companion_an"), Some(konto.as_str())));
    let (_s2, mut r2, _) = strom(&c, token).await;
    assert_eq!(spiel_lesen(&mut ws).await["typ"], "companion_an");

    json_schreiben(&mut s1, &json!({"typ": "schicht_beenden", "anfrage_id": 4, "spieler_id": "k999"})).await.unwrap();
    let anfrage = spiel_lesen(&mut ws).await;
    assert_eq!(anfrage["typ"], "companion_anfrage");
    assert_eq!(anfrage["nachricht"]["spieler_id"], konto.as_str(), "Konto erzwungen");

    let ereignis = json!({"typ": "geld_geaendert", "bar": 5});
    spiel_senden(
        &mut ws,
        json!({"typ": "companion_nachricht", "konto": konto, "verbindung": 0, "nachricht": ereignis}),
    )
    .await;
    assert_eq!(json_lesen(&mut r1, 5).await.unwrap(), ereignis);
    assert_eq!(json_lesen(&mut r2, 5).await.unwrap(), ereignis);

    s1.finish().unwrap();
    let zu = spiel_lesen(&mut ws).await;
    assert_eq!((zu["nachricht"]["typ"].as_str(), zu["nachricht"]["offen"].as_i64()), (Some("handy_status"), Some(0)));

    drop(ws);
    assert!(json_lesen(&mut r2, 5).await.is_err(), "Spielserver weg: App wird getrennt");
}
