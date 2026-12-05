//! HTTP: Web-Oberfläche (statisch), Verwaltungs-API und Spiel-API.
mod admin_auth;
mod admin_betrieb;
mod admin_fern;
mod admin_inhalt;
mod admin_konten;
mod admin_verwalter;
mod spiel;
mod statisch;
mod wache;
mod zustand;

use crate::app::Geteilt;
use crate::kern::Fehler;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

pub use wache::{Adresse, Verwaltung};

/// Größte Anfrage in Bytes (Karten-Bündel sind größer, siehe `admin_inhalt`).
pub const MAX_ANFRAGE: usize = 64 * 1024;

/// Fehlerantwort `{feld, text}` mit Status.
pub struct Problem(pub StatusCode, pub Fehler);

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"feld": self.1.feld, "text": self.1.text}))).into_response()
    }
}

impl From<Fehler> for Problem {
    fn from(f: Fehler) -> Problem {
        Problem(StatusCode::BAD_REQUEST, f)
    }
}

pub type Antwort = Result<Json<Value>, Problem>;

pub fn ok() -> Antwort {
    Ok(Json(json!({"ok": true})))
}

pub fn problem(status: StatusCode, text: &str) -> Problem {
    Problem(status, Fehler::neu("", text))
}

pub fn router(app: Geteilt) -> Router {
    let dateien = statisch::dateien(&app.konfig.web_dir, &app.konfig.schrift_dir);
    Router::new()
        .route("/", get(|| async { axum::response::Redirect::to("/admin/") }))
        .merge(statisch::routen())
        .nest("/api/admin", admin_routen())
        .nest("/api/spiel", spiel::routen())
        .layer(axum::middleware::from_fn_with_state(app.clone(), zustand::abgleich))
        .merge(zustand::routen())
        .layer(axum::extract::DefaultBodyLimit::max(MAX_ANFRAGE))
        .layer(axum::middleware::from_fn(wache::sicherheitskoepfe))
        .with_state(app)
        .merge(dateien.layer(axum::middleware::from_fn(wache::sicherheitskoepfe)))
}

fn admin_routen() -> Router<Geteilt> {
    Router::new()
        .merge(admin_auth::routen())
        .merge(admin_betrieb::routen())
        .merge(admin_fern::routen())
        .merge(admin_konten::routen())
        .merge(admin_inhalt::routen())
        .merge(admin_verwalter::routen())
        .route("/ping", post(|| async { ok() }))
}
