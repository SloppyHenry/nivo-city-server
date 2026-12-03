//! Zugangsprüfung: Adresse des Aufrufers, Verwalter-Sitzung aus dem Cookie, CSRF,
//! Rechte nach Rolle und Sicherheitsköpfe.
use super::{problem, Problem};
use crate::app::Geteilt;
use crate::kern::verwalter::{rang, AdminSitzung, Recht, Verwalter};
use axum::extract::{ConnectInfo, FromRequestParts, Request};
use axum::http::{request::Parts, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use std::net::SocketAddr;

pub const COOKIE: &str = "npv_sitzung";

/// Adresse des Aufrufers (hinter dem Proxy aus `X-Forwarded-For`).
pub struct Adresse(pub String);

impl FromRequestParts<Geteilt> for Adresse {
    type Rejection = Problem;
    async fn from_request_parts(p: &mut Parts, app: &Geteilt) -> Result<Self, Problem> {
        let direkt = p.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip().to_string()).unwrap_or_default();
        let weiter = p
            .headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next_back())
            .map(|v| v.trim().to_string());
        Ok(Adresse(if app.konfig.hinter_proxy { weiter.unwrap_or(direkt) } else { direkt }))
    }
}

/// Angemeldeter Verwalter; ändernde Anfragen brauchen den CSRF-Kopf.
pub struct Verwaltung {
    pub token: String,
    pub sitzung: AdminSitzung,
    pub verwalter: Verwalter,
}

impl Verwaltung {
    pub fn darf(&self, r: Recht) -> Result<(), Problem> {
        if rang(&self.verwalter.rolle) >= r {
            Ok(())
        } else {
            Err(problem(StatusCode::FORBIDDEN, "Dafür reicht deine Rolle nicht."))
        }
    }

    pub fn name(&self) -> &str {
        &self.verwalter.name
    }
}

pub fn cookie_lesen(p: &Parts) -> Option<String> {
    let kopf = p.headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    kopf.split(';').filter_map(|c| c.trim().split_once('=')).find(|(k, _)| *k == COOKIE).map(|(_, v)| v.to_string())
}

impl FromRequestParts<Geteilt> for Verwaltung {
    type Rejection = Problem;
    async fn from_request_parts(p: &mut Parts, app: &Geteilt) -> Result<Self, Problem> {
        let nicht = || problem(StatusCode::UNAUTHORIZED, "Bitte anmelden.");
        let token = cookie_lesen(p).ok_or_else(nicht)?;
        let (sitzung, verwalter) = app.mit(|k| k.admin_sitzung(&token, crate::zeit::jetzt())).ok_or_else(nicht)?;
        if p.method != Method::GET {
            let csrf = p.headers.get("x-csrf").and_then(|v| v.to_str().ok()).unwrap_or("");
            if !crate::geheim::gleich(csrf, &sitzung.csrf) {
                return Err(problem(StatusCode::FORBIDDEN, "CSRF-Prüfung fehlgeschlagen. Bitte Seite neu laden."));
            }
        }
        let erlaubt_bei_wechsel = p.uri.path().ends_with("/passwort")
            || p.uri.path().ends_with("/ich")
            || p.uri.path().ends_with("/abmelden");
        if verwalter.wechsel && !erlaubt_bei_wechsel {
            return Err(problem(StatusCode::FORBIDDEN, "Bitte zuerst ein eigenes Passwort setzen."));
        }
        Ok(Verwaltung { token, sitzung, verwalter })
    }
}

/// Cookie-Kopf; `Secure`, außer der Aufruf kommt über localhost.
pub fn cookie_setzen(token: &str, host: &str, max_alter: i64) -> HeaderValue {
    let lokal = ["localhost", "127.0.0.1", "[::1]"].iter().any(|h| host == *h || host.starts_with(&format!("{h}:")));
    let secure = if lokal { "" } else { "; Secure" };
    let text = format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_alter}{secure}");
    HeaderValue::from_str(&text).unwrap_or(HeaderValue::from_static(""))
}

/// Strenge Köpfe für jede Antwort (kein Einbetten, nur eigene Quellen).
pub async fn sicherheitskoepfe(req: Request, next: Next) -> Response {
    let mut r = next.run(req).await;
    let h = r.headers_mut();
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    h.insert(
        "content-security-policy",
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; frame-ancestors 'none'",
        ),
    );
    h.insert("cache-control", HeaderValue::from_static("no-store"));
    r
}
