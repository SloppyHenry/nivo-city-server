//! `/admin`: Freunde einladen (Server-ID, Code, Link, QR), Zugang (Serverpasswort) und
//! Verbindungsübersicht direkt/Relay (RELAY.md §3–4).
use super::{ok, problem, Antwort, Verwaltung};
use crate::app::Geteilt;
use crate::fern::FernRef;
use crate::kern::verwalter::Recht;
use crate::zeit::jetzt;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

pub fn routen() -> Router<Geteilt> {
    Router::new()
        .route("/fern", get(ansehen))
        .route("/fern/qr.svg", get(qr))
        .route("/fern/code_neu", post(code_neu))
        .route("/fern/passwort", post(passwort))
        .route("/fern/trennen", post(trennen))
}

fn fern(app: &Geteilt) -> Result<FernRef, super::Problem> {
    app.fern
        .get()
        .cloned()
        .ok_or_else(|| problem(StatusCode::SERVICE_UNAVAILABLE, "Fernzugang ist aus (NPV_FERN=aus)."))
}

async fn ansehen(State(app): State<Geteilt>, _v: Verwaltung) -> Antwort {
    let Some(f) = app.fern.get() else { return Ok(Json(json!({"aktiv": false}))) };
    let (direkt, relay) = f.zaehlen();
    Ok(Json(json!({
        "aktiv": true, "id": f.id, "code": *f.code.lock().unwrap_or_else(|e| e.into_inner()),
        "link": f.link(), "status": *f.status.lock().unwrap_or_else(|e| e.into_inner()),
        "passwort": f.passwort_noetig(), "verbindungen": f.liste(),
        "direkt": direkt, "relay": relay, "relay_bytes": f.relay_bytes(),
        "koordinator": app.konfig.vermittlung_url, "relay_url": app.konfig.relay_url,
    })))
}

/// QR-Code des Einladungslinks als SVG.
async fn qr(State(app): State<Geteilt>, _v: Verwaltung) -> Result<impl IntoResponse, super::Problem> {
    let f = fern(&app)?;
    let code =
        qrcode::QrCode::new(f.link().as_bytes()).map_err(|_| problem(StatusCode::INTERNAL_SERVER_ERROR, "QR"))?;
    let svg = code.render::<qrcode::render::svg::Color>().min_dimensions(200, 200).build();
    Ok(([(header::CONTENT_TYPE, "image/svg+xml"), (header::CACHE_CONTROL, "no-store")], svg))
}

async fn code_neu(State(app): State<Geteilt>, v: Verwaltung) -> Antwort {
    v.darf(Recht::Betreiben)?;
    let f = fern(&app)?;
    let code = crate::fern::anmeldung::code_neu(&app, &f).await.map_err(|e| problem(StatusCode::BAD_GATEWAY, &e))?;
    app.mit(|k| k.protokollieren("admin", &format!("{}: neuer Einladungscode {code}", v.name()), "", jetzt()));
    Ok(Json(json!({"ok": true, "code": code, "link": f.link()})))
}

#[derive(Deserialize)]
struct Passwort {
    #[serde(default)]
    passwort: String,
}

async fn passwort(State(app): State<Geteilt>, v: Verwaltung, Json(p): Json<Passwort>) -> Antwort {
    v.darf(Recht::Betreiben)?;
    let f = fern(&app)?;
    let n = p.passwort.chars().count();
    if n > 0 && !(4..=64).contains(&n) {
        return Err(super::Problem(StatusCode::BAD_REQUEST, crate::kern::Fehler::neu("passwort", "4 bis 64 Zeichen.")));
    }
    let pw = p.passwort.clone();
    let f2 = f.clone();
    tokio::task::spawn_blocking(move || f2.passwort_setzen(&pw))
        .await
        .map_err(|_| problem(StatusCode::INTERNAL_SERVER_ERROR, "Argon2"))?;
    let text = if n == 0 { "Serverpasswort entfernt" } else { "Serverpasswort geändert" };
    app.mit(|k| k.protokollieren("admin", &format!("{}: {text}, alle Gäste getrennt", v.name()), "", jetzt()));
    ok()
}

async fn trennen(State(app): State<Geteilt>, v: Verwaltung) -> Antwort {
    v.darf(Recht::Verwalten)?;
    fern(&app)?.alle_trennen();
    app.mit(|k| {
        k.protokollieren(
            "admin",
            &format!("{}: alle Fern-Gäste getrennt, Zugangstoken verworfen", v.name()),
            "",
            jetzt(),
        )
    });
    ok()
}
