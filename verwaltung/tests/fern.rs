//! Remote access (iroh): access with server password, forwarding to the game server and the
//! game API, registration with a (fake) coordinator, `/admin` section.
mod hilfe;
use axum::routing::post;
use axum::{Json, Router};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use futures_util::{SinkExt, StreamExt};
use iroh::endpoint::{presets, Connection};
use iroh::{Endpoint, RelayMode};
use npv_verwaltung::fern::melden::id_lesen;
use npv_verwaltung::fern::rahmen::{json_lesen, json_schreiben, lesen, schreiben, ALPN};
use npv_verwaltung::konfig::Konfig;
use serde_json::{json, Value};
use std::net::SocketAddr;

/// Fake game server: sends every text message back with `echo:`.
async fn spielserver() -> SocketAddr {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = l.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = l.accept().await {
            tokio::spawn(async move {
                // Answers "uri" with the requested address (guest origin), otherwise echo.
                let uri = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
                let merken = uri.clone();
                let kopf = move |a: &tokio_tungstenite::tungstenite::handshake::server::Request, b| {
                    *merken.lock().unwrap() = a.uri().to_string();
                    Ok(b)
                };
                let mut ws = tokio_tungstenite::accept_hdr_async(tcp, kopf).await.unwrap();
                while let Some(Ok(m)) = ws.next().await {
                    if let Ok(t) = m.to_text() {
                        let text = if t == "uri" { uri.lock().unwrap().clone() } else { format!("echo:{t}") };
                        let _ = ws.send(text.into()).await;
                    }
                }
            });
        }
    });
    a
}

/// Fake coordinator: checks the signature like `liste/src/vermittlung.rs`.
async fn koordinator() -> SocketAddr {
    fn pruefen(v: &Value, zweck: &str) -> bool {
        let id = v["id"].as_str().unwrap_or("");
        let k = VerifyingKey::from_bytes(id_lesen(id).unwrap().as_bytes()).unwrap();
        let s = Signature::from_slice(&hex::decode(v["signatur"].as_str().unwrap()).unwrap()).unwrap();
        k.verify(format!("nivo-server:{zweck}:n1:{id}").as_bytes(), &s).is_ok() && v["nonce"] == "n1"
    }
    let r = Router::new()
        .route("/v1/server/herausforderung", post(|| async { Json(json!({"nonce": "n1"})) }))
        .route(
            "/v1/server/anmelden",
            post(|Json(v): Json<Value>| async move {
                assert!(pruefen(&v, "anmelden"));
                assert!(v["adressen"].as_array().is_some_and(|a| !a.is_empty()));
                Json(json!({"code": "NIVO-2345-6789"}))
            }),
        )
        .route(
            "/v1/server/code_neu",
            post(|Json(v): Json<Value>| async move {
                assert!(pruefen(&v, "code_neu"));
                Json(json!({"code": "NIVO-ABCD-EFGH"}))
            }),
        );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, r).await });
    a
}

async fn dienst() -> hilfe::Dienst {
    let daten = std::env::temp_dir().join(format!("npv_fern_{}", npv_verwaltung::geheim::zufall_hex(4)));
    let mut k = Konfig::test(daten);
    k.fern = Some("127.0.0.1:0".parse().unwrap());
    k.spiel_ws = format!("ws://{}", spielserver().await);
    k.vermittlung_url = format!("http://{}", koordinator().await);
    hilfe::mit_konfig(k).await
}

/// Connection including the endpoint (which must live as long as the connection is needed).
struct Gast(#[allow(dead_code)] Endpoint, Connection);

impl std::ops::Deref for Gast {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        &self.1
    }
}

async fn verbinden(d: &hilfe::Dienst) -> Gast {
    let f = d.app.fern.get().expect("Fernzugang");
    let ziel = f.endpoint.addr();
    let ep = Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled).bind().await.unwrap();
    let c = ep.connect(ziel, ALPN).await.unwrap();
    Gast(ep, c)
}

async fn zugang(c: &Connection, anfrage: Value) -> Value {
    let (mut s, mut r) = c.open_bi().await.unwrap();
    let mut a = anfrage;
    a["typ"] = json!("zugang");
    json_schreiben(&mut s, &a).await.unwrap();
    json_lesen(&mut r, 5).await.unwrap()
}

#[tokio::test]
async fn ohne_passwort_spiel_und_konto() {
    let mut d = dienst().await;
    let c = verbinden(&d).await;
    assert_eq!(zugang(&c, json!({})).await["ok"], true);
    let (mut s, mut r) = c.open_bi().await.unwrap();
    json_schreiben(&mut s, &json!({"typ": "spiel"})).await.unwrap();
    schreiben(&mut s, b"{\"typ\":\"hallo\"}").await.unwrap();
    let antwort =
        tokio::time::timeout(std::time::Duration::from_secs(5), lesen(&mut r)).await.unwrap().unwrap().unwrap();
    assert_eq!(antwort, b"echo:{\"typ\":\"hallo\"}");
    schreiben(&mut s, b"uri").await.unwrap();
    let uri = String::from_utf8(lesen(&mut r).await.unwrap().unwrap()).unwrap();
    let ip = uri.split("fern_ip=").nth(1).and_then(|r| r.split('&').next()).unwrap_or_default().to_string();
    let ip_ok = ip.parse::<std::net::IpAddr>().is_ok() || ip.starts_with("iroh:");
    assert!(ip_ok, "Herkunft des Gasts fehlt: {uri}");
    let zeit: i64 = uri.split("fern_zeit=").nth(1).and_then(|r| r.split('&').next()).unwrap().parse().unwrap();
    let erwartet = npv_verwaltung::fern::annahme::spiel_url("ws://x", &"g".repeat(32), &ip, zeit);
    assert!(erwartet.ends_with(uri.trim_start_matches('/')), "{uri} ≠ {erwartet}");
    let (mut s, mut r) = c.open_bi().await.unwrap();
    json_schreiben(&mut s, &json!({"typ": "konto", "methode": "GET", "pfad": "/api/spiel/info"})).await.unwrap();
    let k = json_lesen(&mut r, 5).await.unwrap();
    assert_eq!(k["status"], 200, "{k}");
    let (mut s, mut r) = c.open_bi().await.unwrap();
    json_schreiben(&mut s, &json!({"typ": "konto", "pfad": "/api/admin/ich"})).await.unwrap();
    assert_eq!(json_lesen(&mut r, 5).await.unwrap()["status"], 404, "nur die Spiel-API");
    // Admin section: code from the coordinator, connection visible.
    d.als_betreiber().await;
    let mut f = Value::Null;
    for _ in 0..50 {
        f = d.get("/api/admin/fern").await.1;
        if f["code"] == "NIVO-2345-6789" && f["verbindungen"].as_array().is_some_and(|v| !v.is_empty()) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert_eq!(f["code"], "NIVO-2345-6789", "{f}");
    assert_eq!(f["link"], "nivo://join/NIVO-2345-6789");
    assert_eq!(f["direkt"], 1, "{f}");
    let (s, n) = d.post("/api/admin/fern/code_neu", json!({})).await;
    assert_eq!((s, n["code"].clone()), (200, json!("NIVO-ABCD-EFGH")));
    let r = d.http.get(d.url("/api/admin/fern/qr.svg")).header("cookie", &d.cookie).send().await.unwrap();
    assert!(r.text().await.unwrap().contains("<svg"));
}

#[tokio::test]
async fn passwort_token_und_rauswurf() {
    let mut d = dienst().await;
    d.als_betreiber().await;
    assert_eq!(d.post("/api/admin/fern/passwort", json!({"passwort": "ab"})).await.0, 400, "zu kurz");
    assert_eq!(d.post("/api/admin/fern/passwort", json!({"passwort": "geheim"})).await.0, 200);
    let c = verbinden(&d).await;
    assert_eq!(zugang(&c, json!({})).await["grund"], "passwort");
    let c = verbinden(&d).await;
    assert_eq!(zugang(&c, json!({"passwort": "falsch"})).await["grund"], "falsch");
    let c = verbinden(&d).await;
    let ok = zugang(&c, json!({"passwort": "geheim"})).await;
    let token = ok["token"].as_str().unwrap().to_string();
    assert!(token.len() >= 32);
    let c2 = verbinden(&d).await;
    assert_eq!(zugang(&c2, json!({"token": token})).await["ok"], true, "Token reicht");
    assert_eq!(d.post("/api/admin/fern/trennen", json!({})).await.0, 200);
    tokio::time::timeout(std::time::Duration::from_secs(5), c2.closed()).await.expect("getrennt");
    let c3 = verbinden(&d).await;
    assert_eq!(zugang(&c3, json!({"token": token})).await["grund"], "passwort", "Token verworfen");
}
