//! Admins: setup, login, logout, own password, two-factor authentication.
use super::wache::{cookie_lesen, cookie_setzen, COOKIE};
use super::{ok, Adresse, Antwort, Verwaltung};
use crate::app::Geteilt;
use crate::kern::verwalter::UNTAETIG;
use crate::zeit::jetzt;
use axum::extract::{FromRequestParts, Request, State};
use axum::http::header::{HOST, SET_COOKIE};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

pub fn routen() -> Router<Geteilt> {
    Router::new()
        .route("/status", get(status))
        .route("/einrichten", post(einrichten))
        .route("/anmelden", post(anmelden))
        .route("/abmelden", post(abmelden))
        .route("/ich", get(ich))
        .route("/passwort", post(passwort))
        .route("/zweifaktor/beginnen", post(zf_beginnen))
        .route("/zweifaktor/bestaetigen", post(zf_bestaetigen))
}

/// Public: already set up? Is the session valid?
async fn status(State(app): State<Geteilt>, req: Request) -> Antwort {
    let (mut parts, _) = req.into_parts();
    let eingerichtet = app.mit(|k| !k.verwalter.is_empty());
    let angemeldet = Verwaltung::from_request_parts(&mut parts, &app).await.is_ok();
    Ok(Json(json!({"eingerichtet": eingerichtet, "angemeldet": angemeldet})))
}

#[derive(Deserialize)]
struct Einrichten {
    name: String,
    passwort: String,
}

/// First operator with name and password, then logged in right away.
async fn einrichten(
    State(app): State<Geteilt>,
    Adresse(ip): Adresse,
    kopf: HeaderMap,
    Json(e): Json<Einrichten>,
) -> Result<Response, super::Problem> {
    app.mit(|k| k.einrichten(&e.name, &e.passwort, jetzt()))?;
    sitzung_beginnen(&app, &e.name, &e.passwort, "", &ip, &kopf)
}

#[derive(Deserialize)]
struct Anmelden {
    name: String,
    passwort: String,
    #[serde(default)]
    code: String,
}

async fn anmelden(
    State(app): State<Geteilt>,
    Adresse(ip): Adresse,
    kopf: HeaderMap,
    Json(a): Json<Anmelden>,
) -> Result<Response, super::Problem> {
    sitzung_beginnen(&app, &a.name, &a.passwort, &a.code, &ip, &kopf)
}

fn sitzung_beginnen(
    app: &Geteilt,
    name: &str,
    pw: &str,
    code: &str,
    ip: &str,
    kopf: &HeaderMap,
) -> Result<Response, super::Problem> {
    let (token, s) = app.mit(|k| k.admin_anmelden(name, pw, code, ip, jetzt()))?;
    let host = kopf.get(HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    let https = kopf.get("x-forwarded-proto").and_then(|h| h.to_str().ok()) == Some("https");
    let mut r = Json(json!({"name": s.name, "csrf": s.csrf})).into_response();
    r.headers_mut().insert(SET_COOKIE, cookie_setzen(&token, host, https, UNTAETIG));
    Ok(r)
}

async fn abmelden(State(app): State<Geteilt>, req: Request) -> Response {
    let (parts, _) = req.into_parts();
    if let Some(t) = cookie_lesen(&parts) {
        app.mit(|k| k.admin_abmelden(&t));
    }
    let mut r = Json(json!({"ok": true})).into_response();
    let weg = format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0");
    r.headers_mut().insert(SET_COOKIE, weg.parse().expect("Kopf"));
    r
}

async fn ich(v: Verwaltung) -> Antwort {
    Ok(Json(json!({
        "name": v.verwalter.name, "rolle": v.verwalter.rolle, "csrf": v.sitzung.csrf,
        "wechsel": v.verwalter.wechsel, "zweifaktor": !v.verwalter.totp.is_empty(),
    })))
}

#[derive(Deserialize)]
struct Passwort {
    alt: String,
    neu: String,
}

async fn passwort(State(app): State<Geteilt>, v: Verwaltung, Json(p): Json<Passwort>) -> Antwort {
    app.mit(|k| k.verwalter_passwort(v.name(), &p.alt, &p.neu, jetzt()))?;
    ok()
}

async fn zf_beginnen(State(app): State<Geteilt>, v: Verwaltung) -> Antwort {
    let (geheimnis, url) = app
        .mit(|k| k.totp_beginnen(&v.token))
        .ok_or_else(|| super::problem(axum::http::StatusCode::BAD_REQUEST, "Nicht möglich"))?;
    Ok(Json(json!({"geheimnis": geheimnis, "url": url})))
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

async fn zf_bestaetigen(State(app): State<Geteilt>, v: Verwaltung, Json(c): Json<Code>) -> Antwort {
    let codes = app.mit(|k| k.totp_bestaetigen(&v.token, &c.code, jetzt()))?;
    Ok(Json(json!({"wiederherstellung": codes})))
}
