use super::*;
use crate::anmeldequelle::waehlen;
use crate::kern::konten_admin::Beitritt;
use crate::kern::Kern;
use axum::{routing::get, Json, Router};
use ed25519_dalek::{Signer, SigningKey};
use std::sync::{Arc, Mutex};

const ADR: &str = "wss://spiel.example.org";

fn ausstellen(k: &SigningKey, sub: i64, exp: i64) -> String {
    ausstellen_mit(k, sub, 0, exp, ADR)
}

fn ausstellen_mit(k: &SigningKey, sub: i64, v: i64, exp: i64, aud: &str) -> String {
    let i = json!({"sub": sub, "name": "nova", "v": v, "exp": exp, "aud": aud});
    let json = serde_json::to_vec(&i).unwrap();
    format!("{}.{}", B64.encode(&json), B64.encode(k.sign(&json).to_bytes()))
}

/// Ersatz-Koordinator mit `/schluessel` und veränderbarer `/sperren`.
async fn ersatz(k: &SigningKey) -> (String, Arc<Mutex<Vec<i64>>>) {
    let sperren: Arc<Mutex<Vec<i64>>> = Arc::default();
    let (s, b64) = (sperren.clone(), B64.encode(k.verifying_key().to_bytes()));
    let r = Router::new()
        .route("/schluessel", get(move || async move { Json(json!({"art": "ed25519", "schluessel": b64})) }))
        .route("/sperren", get(move || async move { Json(json!({"gesperrt": s.lock().unwrap().clone()})) }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, r).await });
    (url, sperren)
}

#[tokio::test]
async fn echt_falsch_abgelaufen_gesperrt() {
    let k = SigningKey::generate(&mut rand::rngs::OsRng);
    let (url, sperren) = ersatz(&k).await;
    let quelle = waehlen(&url);
    assert_eq!(quelle.art(), "koordinator");
    let ko = quelle.koordinator().unwrap();
    let c = reqwest::Client::new();
    assert!(ko.abgleichen(&c).await.is_empty());
    assert!(ko.hat_schluessel(), "Schlüssel beim Start geholt");
    let mut kern = Kern::default();
    kern.einstellungen.laden("oeffentliche_adresse", json!(ADR));
    let echt = ausstellen(&k, 7, 100);
    assert!(
        matches!(quelle.beitritt(&mut kern, &echt, 50), Beitritt::Ja { konto, nick } if konto == "k7" && nick == "nova")
    );
    let fremd = ausstellen(&SigningKey::generate(&mut rand::rngs::OsRng), 7, 100);
    assert!(matches!(quelle.beitritt(&mut kern, &fremd, 50), Beitritt::Nein(_)), "falscher Schlüssel");
    let mut kaputt = echt.clone();
    kaputt.replace_range(0..1, if echt.starts_with('e') { "f" } else { "e" });
    assert!(matches!(quelle.beitritt(&mut kern, &kaputt, 50), Beitritt::Nein(_)), "verändert");
    assert!(matches!(quelle.beitritt(&mut kern, &echt, 100), Beitritt::Nein(t) if t.contains("abgelaufen")));
    sperren.lock().unwrap().push(7);
    assert_eq!(ko.abgleichen(&c).await, vec![7], "neu gesperrt");
    assert!(matches!(quelle.beitritt(&mut kern, &echt, 50), Beitritt::Nein(t) if t == GESPERRT));
    assert!(ko.abgleichen(&c).await.is_empty(), "nur neue Sperren melden");
    sperren.lock().unwrap().clear();
    ko.abgleichen(&c).await;
    assert!(matches!(quelle.beitritt(&mut kern, &echt, 50), Beitritt::Ja { .. }), "entsperrt");
}

#[test]
fn lokal_ohne_url_und_ohne_schluessel_abgewiesen() {
    assert_eq!(waehlen("").art(), "lokal");
    let ko = Koordinator::neu("http://127.0.0.1:1");
    assert!(ko.pruefen("a.b", 0, ADR).is_err());
    assert!(!ko.schluessel_setzen("kaputt"));
}

#[test]
fn zielserver_und_kontoversion() {
    let k = SigningKey::generate(&mut rand::rngs::OsRng);
    let ko = Koordinator::neu("http://127.0.0.1:1");
    assert!(ko.schluessel_setzen(&B64.encode(k.verifying_key().to_bytes())));
    assert!(ko.pruefen(&ausstellen_mit(&k, 1, 0, 100, ADR), 50, ADR).is_ok(), "gleiche Adresse");
    let fremd = ausstellen_mit(&k, 1, 0, 100, "wss://anderer.example.org");
    assert!(ko.pruefen(&fremd, 50, ADR).unwrap_err().contains("diesen Server"), "andere Adresse");
    assert!(ko.pruefen(&ausstellen_mit(&k, 1, 0, 100, ""), 50, ADR).is_err(), "leeres aud");
    assert!(ko.pruefen(&ausstellen_mit(&k, 1, 0, 100, ADR), 50, "").is_err(), "eigene Adresse fehlt");
    assert!(ko.pruefen(&ausstellen_mit(&k, 1, 2, 100, ADR), 50, ADR).is_ok(), "neuere Version");
    let alt = ausstellen_mit(&k, 1, 1, 100, ADR);
    assert!(ko.pruefen(&alt, 50, ADR).unwrap_err().contains("veraltet"), "ältere Version nach neuerer");
    ko.versionen_setzen([(2, 5)]);
    assert!(ko.pruefen(&ausstellen_mit(&k, 2, 4, 100, ADR), 50, ADR).is_err(), "vom Koordinator gemeldet");
}

#[tokio::test]
async fn versionen_aus_sperrliste() {
    let k = SigningKey::generate(&mut rand::rngs::OsRng);
    let b64 = B64.encode(k.verifying_key().to_bytes());
    let r = Router::new()
        .route("/schluessel", get(move || async move { Json(json!({"schluessel": b64})) }))
        .route("/sperren", get(|| async { Json(json!({"gesperrt": [], "versionen": {"3": 2}})) }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ko = Koordinator::neu(&format!("http://{}", l.local_addr().unwrap()));
    tokio::spawn(async move { axum::serve(l, r).await });
    ko.abgleichen(&reqwest::Client::new()).await;
    let alt = ausstellen_mit(&k, 3, 1, 100, ADR);
    assert!(ko.pruefen(&alt, 50, ADR).unwrap_err().contains("veraltet"), "v unter versionen[sub]");
    assert!(ko.pruefen(&ausstellen_mit(&k, 3, 2, 100, ADR), 50, ADR).is_ok(), "aktuelle Version");
    assert!(ko.pruefen(&ausstellen_mit(&k, 4, 0, 100, ADR), 50, ADR).is_ok(), "fehlt = 0");
}
