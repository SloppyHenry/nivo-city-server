//! Benutzerverwaltung: Liste, sperren, bannen, stummschalten, Whitelist, rauswerfen,
//! Passwort-Code, löschen. Jede Aktion läuft über den Kern bzw. den Spielserver.
use super::{ok, problem, Antwort, Verwaltung};
use crate::app::Geteilt;
use crate::kern::verwalter::Recht;
use crate::zeit::jetzt;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

pub fn routen() -> Router<Geteilt> {
    Router::new()
        .route("/konten", get(liste))
        .route("/konten/{id}/sperren", post(sperren))
        .route("/konten/{id}/entsperren", post(entsperren))
        .route("/konten/{id}/stumm", post(stumm))
        .route("/konten/{id}/whitelist", post(whitelist))
        .route("/konten/{id}/rauswerfen", post(rauswerfen))
        .route("/konten/{id}/passwortcode", post(passwortcode))
        .route("/konten/{id}/loeschen", post(loeschen))
}

async fn liste(State(app): State<Geteilt>, _v: Verwaltung) -> Antwort {
    Ok(Json(json!({"konten": app.mit(|k| k.konten_sicht(jetzt()))})))
}

/// Verbundenen Spieler trennen (falls online).
fn trennen(app: &Geteilt, id: &str, grund: &str) {
    app.an_spiel(json!({"typ": "trennen", "konto": id, "grund": grund}));
}

#[derive(Deserialize)]
struct Sperren {
    /// Minuten; 0 = dauerhaft.
    #[serde(default)]
    minuten: i64,
    #[serde(default)]
    grund: String,
    /// `sperre` oder `bann`.
    #[serde(default)]
    art: String,
}

async fn sperren(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<String>, Json(s): Json<Sperren>) -> Antwort {
    v.darf(Recht::Moderieren)?;
    let t = jetzt();
    let bis = (s.minuten > 0).then(|| t + s.minuten.min(10 * 365 * 1440) * 60);
    app.mit(|k| k.sperren(&id, bis, &s.grund, &s.art, v.name(), t))?;
    let text = app
        .mit(|k| k.konten.get(&id).and_then(|a| a.gesperrt(t)).map(crate::kern::konten::sperr_text))
        .unwrap_or_default();
    trennen(&app, &id, &text);
    ok()
}

async fn entsperren(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<String>) -> Antwort {
    v.darf(Recht::Moderieren)?;
    app.mit(|k| k.entsperren(&id, v.name(), jetzt()))?;
    ok()
}

#[derive(Deserialize)]
struct Stumm {
    /// Minuten; 0 hebt auf.
    minuten: i64,
}

async fn stumm(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<String>, Json(s): Json<Stumm>) -> Antwort {
    v.darf(Recht::Moderieren)?;
    let t = jetzt();
    let bis = if s.minuten > 0 { t + s.minuten.min(10 * 365 * 1440) * 60 } else { 0 };
    app.mit(|k| k.stumm(&id, bis, v.name(), t))?;
    app.an_spiel(json!({"typ": "stumm", "konto": id, "bis": bis}));
    ok()
}

#[derive(Deserialize)]
struct An {
    an: bool,
}

async fn whitelist(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<String>, Json(a): Json<An>) -> Antwort {
    v.darf(Recht::Verwalten)?;
    app.mit(|k| k.whitelist_setzen(&id, a.an, v.name(), jetzt()))?;
    ok()
}

async fn rauswerfen(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<String>) -> Antwort {
    v.darf(Recht::Moderieren)?;
    let nick = app
        .mit(|k| k.konten.get(&id).map(|a| a.nick.clone()))
        .ok_or_else(|| problem(StatusCode::NOT_FOUND, "Konto unbekannt"))?;
    if !app.an_spiel(json!({"typ": "trennen", "konto": id, "grund": "Von der Verwaltung getrennt"})) {
        return Err(problem(StatusCode::CONFLICT, "Der Spielserver ist nicht verbunden."));
    }
    app.mit(|k| k.protokollieren("admin", &format!("{}: {nick} rausgeworfen", v.name()), &id, jetzt()));
    ok()
}

async fn passwortcode(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<String>) -> Antwort {
    v.darf(Recht::Verwalten)?;
    let code = app.mit(|k| k.passwort_code(&id, v.name(), jetzt()))?;
    Ok(Json(json!({"code": code})))
}

async fn loeschen(State(app): State<Geteilt>, v: Verwaltung, Path(id): Path<String>) -> Antwort {
    v.darf(Recht::Verwalten)?;
    trennen(&app, &id, "Konto gelöscht");
    app.mit(|k| k.konto_loeschen(&id, v.name(), jetzt()))?;
    ok()
}
