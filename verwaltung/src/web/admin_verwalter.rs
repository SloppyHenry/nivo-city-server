//! Verwalter und Rollen (nur Betreiber).
use super::{ok, Antwort, Verwaltung};
use crate::app::Geteilt;
use crate::kern::verwalter::Recht;
use crate::zeit::jetzt;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

pub fn routen() -> Router<Geteilt> {
    Router::new()
        .route("/verwalter", get(liste).post(anlegen))
        .route("/verwalter/{name}/aendern", post(aendern))
        .route("/verwalter/{name}/loeschen", post(loeschen))
        .route("/verwalter/{name}/zweifaktor_aus", post(zweifaktor_aus))
}

async fn liste(State(app): State<Geteilt>, v: Verwaltung) -> Antwort {
    v.darf(Recht::Betreiben)?;
    Ok(Json(json!({"verwalter": app.mit(|k| k.verwalter_sicht())})))
}

#[derive(Deserialize)]
struct Neu {
    name: String,
    rolle: String,
}

async fn anlegen(State(app): State<Geteilt>, v: Verwaltung, Json(n): Json<Neu>) -> Antwort {
    v.darf(Recht::Betreiben)?;
    let pw = app.mit(|k| k.verwalter_anlegen(&n.name, &n.rolle, v.name(), jetzt()))?;
    Ok(Json(json!({"einmalpasswort": pw})))
}

#[derive(Deserialize)]
struct Aendern {
    rolle: String,
    #[serde(default)]
    gesperrt: bool,
}

async fn aendern(
    State(app): State<Geteilt>,
    v: Verwaltung,
    Path(name): Path<String>,
    Json(a): Json<Aendern>,
) -> Antwort {
    v.darf(Recht::Betreiben)?;
    app.mit(|k| k.verwalter_aendern(&name, &a.rolle, a.gesperrt, v.name(), jetzt()))?;
    ok()
}

async fn loeschen(State(app): State<Geteilt>, v: Verwaltung, Path(name): Path<String>) -> Antwort {
    v.darf(Recht::Betreiben)?;
    app.mit(|k| k.verwalter_loeschen(&name, v.name(), jetzt()))?;
    ok()
}

async fn zweifaktor_aus(State(app): State<Geteilt>, v: Verwaltung, Path(name): Path<String>) -> Antwort {
    v.darf(Recht::Betreiben)?;
    app.mit(|k| k.totp_aus(&name, v.name(), jetzt()))?;
    ok()
}
