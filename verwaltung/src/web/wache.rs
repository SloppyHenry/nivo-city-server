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

/// Cookie-Kopf. `Secure` über HTTPS (auch hinter einem Proxy, `X-Forwarded-Proto: https`)
/// und für öffentliche Adressen; ohne `Secure` nur über `http://` an diesen Rechner oder im
/// Heimnetz, sonst verwirft der Browser das Cookie und die Anmeldung hängt.
pub fn cookie_setzen(token: &str, host: &str, https: bool, max_alter: i64) -> HeaderValue {
    let secure = if https || !heimnetz(host) { "; Secure" } else { "" };
    let text = format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_alter}{secure}");
    HeaderValue::from_str(&text).unwrap_or(HeaderValue::from_static(""))
}

/// `Host`-Kopf ohne Port gehört zu diesem Rechner oder einem privaten Netz: 10/8, 172.16/12,
/// 192.168/16, 169.254/16, 100.64/10, 127/8, IPv6 `::1`, fc00::/7, fe80::/10, Namen ohne
/// Punkt und auf `.local`, `.lan`, `.home.arpa`, `.fritz.box`.
pub fn heimnetz(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    let name = if let Some(rest) = h.strip_prefix('[') {
        rest.split(']').next().unwrap_or("").to_string()
    } else {
        h.rsplit_once(':')
            .map(|(n, p)| if p.chars().all(|c| c.is_ascii_digit()) { n } else { h.as_str() })
            .unwrap_or(&h)
            .to_string()
    };
    if name.is_empty() {
        return false;
    }
    if let Ok(ip) = name.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                let [a, b, ..] = v4.octets();
                v4.is_loopback() || v4.is_private() || v4.is_link_local() || (a == 100 && (64..=127).contains(&b))
            }
            std::net::IpAddr::V6(v6) => {
                let s = v6.segments()[0];
                v6.is_loopback() || (s & 0xfe00) == 0xfc00 || (s & 0xffc0) == 0xfe80
            }
        };
    }
    !name.contains('.') || [".local", ".lan", ".home.arpa", ".fritz.box"].iter().any(|e| name.ends_with(e))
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

#[cfg(test)]
mod cookie_tests {
    use super::*;

    #[test]
    fn heimnetz_erkennt_private_adressen() {
        for h in [
            "localhost",
            "127.0.0.1:24561",
            "192.168.178.7:24561",
            "10.0.0.2",
            "172.20.1.1",
            "[::1]:24561",
            "[fd00::1]",
            "raspberrypi",
            "pi.local:80",
            "nas.fritz.box",
        ] {
            assert!(heimnetz(h), "{h}");
        }
        for h in ["nivo-game.de", "8.8.8.8:24561", "172.32.0.1", "[2001:db8::1]:443", ""] {
            assert!(!heimnetz(h), "{h}");
        }
    }

    #[test]
    fn secure_nur_wo_noetig() {
        let c = |host: &str, https: bool| cookie_setzen("t", host, https, 60).to_str().unwrap().contains("Secure");
        assert!(!c("192.168.178.7:24561", false), "Heimnetz über http");
        assert!(!c("localhost:24561", false));
        assert!(c("192.168.178.7:24561", true), "https bleibt Secure");
        assert!(c("nivo-game.de", false), "öffentlich immer Secure");
    }
}
