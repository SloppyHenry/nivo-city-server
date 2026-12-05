//! Oberfläche (`/admin/`) und Pixelschrift (`/schrift/`) als statische Dateien.
use crate::app::Geteilt;
use axum::Router;
use tower_http::services::ServeDir;

pub fn routen() -> Router<Geteilt> {
    // Pfade stehen in der Konfiguration; der Router wird in `web::router` mit `with_state` gebunden.
    Router::new()
}

/// Mit der Konfiguration erst beim Start bekannt.
pub fn dateien(web_dir: &std::path::Path, schrift_dir: &std::path::Path) -> Router {
    Router::new()
        .nest_service("/admin", ServeDir::new(web_dir).append_index_html_on_directories(true))
        .nest_service("/schrift", ServeDir::new(schrift_dir))
        .layer(axum::middleware::from_fn(mit_schraegstrich))
}

/// `/admin` → `/admin/`: Die Seite lädt `css/…` und `js/…` relativ, ohne Schrägstrich
/// suchte der Browser sie unter `/css/…` (Seite ohne Gestaltung).
async fn mit_schraegstrich(req: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    use axum::response::IntoResponse;
    let original = req.extensions().get::<axum::extract::OriginalUri>().map(|o| o.0.path().to_string());
    if original.as_deref().unwrap_or(req.uri().path()) == "/admin" {
        return axum::response::Redirect::permanent("/admin/").into_response();
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use tower::ServiceExt;

    #[tokio::test]
    async fn admin_ohne_schraegstrich_leitet_um() {
        let o = std::env::temp_dir().join(format!("npv-statisch-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        std::fs::write(o.join("index.html"), "x").unwrap();
        let r = super::dateien(&o, &o);
        let anfrage = |p: &str| axum::extract::Request::builder().uri(p).body(axum::body::Body::empty()).unwrap();
        let a = r.clone().oneshot(anfrage("/admin")).await.unwrap();
        assert_eq!(a.status(), 308);
        assert_eq!(a.headers()["location"], "/admin/");
        assert_eq!(r.oneshot(anfrage("/admin/")).await.unwrap().status(), 200);
    }
}
