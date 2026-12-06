//! Operations: `/health` (process alive), `/ready` (storage reachable), `/metrics`
//! (Prometheus text) and the sync before and the barrier after every API request.
use crate::app::Geteilt;
use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use std::sync::atomic::Ordering;

pub fn routen() -> Router<Geteilt> {
    Router::new().route("/health", get(|| async { "ok" })).route("/ready", get(bereit)).route("/metrics", get(metriken))
}

async fn bereit(State(app): State<Geteilt>) -> Response {
    if app.bereit().await {
        "bereit".into_response()
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "Ablage nicht erreichbar").into_response()
    }
}

async fn metriken(State(app): State<Geteilt>) -> Response {
    let (online, konten, verbunden) = app.mit(|k| (k.online.len(), k.konten.len(), k.messwerte.verbunden));
    let zeilen = [
        ("npv_anfragen_gesamt", "counter", app.anfragen.load(Ordering::Relaxed) as i64),
        ("npv_spieler_online", "gauge", online as i64),
        ("npv_konten", "gauge", konten as i64),
        ("npv_spiel_gekoppelt", "gauge", i64::from(verbunden)),
        ("npv_leiter", "gauge", i64::from(app.ist_leiter())),
        ("npv_ablage_stand", "gauge", app.stand.load(Ordering::SeqCst)),
    ];
    let instanz = &app.konfig.instanz;
    let text: String = zeilen
        .iter()
        .map(|(name, art, wert)| format!("# TYPE {name} {art}\n{name}{{instanz=\"{instanz}\"}} {wert}\n"))
        .collect();
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], text).into_response()
}

/// Take over foreign changes before the request, store our own safely afterwards.
pub async fn abgleich(State(app): State<Geteilt>, req: Request, next: Next) -> Response {
    app.anfragen.fetch_add(1, Ordering::Relaxed);
    app.abgleichen().await;
    let antwort = next.run(req).await;
    app.barriere().await;
    antwort
}
