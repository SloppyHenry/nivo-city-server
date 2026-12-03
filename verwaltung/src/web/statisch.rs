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
}
