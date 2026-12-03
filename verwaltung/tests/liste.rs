//! Öffentlicher Server meldet sich beim Listendienst (hier ein Ersatz), privater nicht.
mod hilfe;
use axum::{
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use serde_json::Value;
use std::sync::{Arc, Mutex};

/// Ersatz für den Listendienst: merkt sich die letzte Meldung.
fn ersatz() -> Router {
    let s: Arc<Mutex<Vec<Value>>> = Arc::default();
    let (a, b) = (s.clone(), s);
    Router::new()
        .route(
            "/melden",
            post(move |Json(m): Json<Value>| async move {
                *a.lock().unwrap() = vec![m];
                Json(json!({"token": "t"}))
            }),
        )
        .route("/server", get(move || async move { Json(json!({"server": b.lock().unwrap().clone()})) }))
}

#[tokio::test]
async fn oeffentlich_ja_privat_nein() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let liste = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, ersatz()).await });
    let mut d = hilfe::starten().await;
    d.als_betreiber().await;
    d.app.mit(|k| k.messwerte.verbunden = true);
    let c = reqwest::Client::new();
    let ziel = format!("http://{liste}");
    d.post("/api/admin/einstellungen", json!({"listendienst": ziel, "oeffentliche_adresse": "wss://spiel.example.org", "name": "Nachtstadt", "beitritt_passwort": "pw"})).await;
    assert!(!npv_verwaltung::liste_melden::einmal(&d.app, &c).await, "privat meldet nicht");
    let holen =
        || async { c.get(format!("{ziel}/server")).send().await.unwrap().json::<serde_json::Value>().await.unwrap() };
    assert_eq!(holen().await["server"], json!([]));
    d.post("/api/admin/einstellungen", json!({"oeffentlich": true})).await;
    assert!(npv_verwaltung::liste_melden::einmal(&d.app, &c).await);
    let s = holen().await;
    assert_eq!(s["server"][0]["name"], "Nachtstadt");
    assert_eq!(s["server"][0]["passwort"], true);
    assert_eq!(s["server"][0]["token"], "", "erste Meldung ohne Token");
    assert!(npv_verwaltung::liste_melden::einmal(&d.app, &c).await, "zweite Meldung mit gespeichertem Token");
}
