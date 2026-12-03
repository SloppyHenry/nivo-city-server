//! Dienst zusammensetzen und starten.
use crate::ablage::Ablage;
use crate::app::{App, Geteilt};
use crate::kern::Kern;
use crate::konfig::Konfig;
use crate::passwort::Staerke;
use crate::zeit::jetzt;
use std::net::SocketAddr;
use std::time::Duration;

pub async fn ausfuehren() -> Result<(), String> {
    let konfig = Konfig::aus_umgebung()?;
    let (app, web, kopplung) = starten(konfig).await?;
    tracing::info!("Verwaltung bereit: Web http://{web}/admin/, Kopplung ws://{kopplung}");
    tokio::spawn(crate::liste_melden::schleife(app.clone()));
    pflege(app).await;
    Ok(())
}

/// Lädt die Ablage, bindet Web und Kopplung; liefert die belegten Adressen.
pub async fn starten(konfig: Konfig) -> Result<(Geteilt, SocketAddr, SocketAddr), String> {
    let mut ablage = Ablage::oeffnen(&konfig.db).await?;
    let (saetze, protokoll, chat) = ablage.laden().await?;
    let mut kern = Kern::neu(if konfig.test { Staerke::TEST } else { Staerke::ECHT });
    kern.laden(saetze, protokoll, chat);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(a) = rx.recv().await {
            if let Err(e) = ablage.schreiben(a).await {
                tracing::error!("Ablage: {e}");
            }
        }
    });
    let app = App::neu(kern, tx, konfig.clone());
    einrichtung(&app);
    app.einstellungen_schreiben();
    let web = tokio::net::TcpListener::bind(konfig.web).await.map_err(|e| format!("{}: {e}", konfig.web))?;
    let kopplung =
        tokio::net::TcpListener::bind(konfig.kopplung).await.map_err(|e| format!("{}: {e}", konfig.kopplung))?;
    let (web_adr, kop_adr) =
        (web.local_addr().map_err(|e| e.to_string())?, kopplung.local_addr().map_err(|e| e.to_string())?);
    let router = crate::web::router(app.clone()).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(web, router).await });
    let kop = crate::kopplung::router(app.clone());
    tokio::spawn(async move { axum::serve(kopplung, kop).await });
    app.mit(|k| k.protokollieren("start", "Verwaltungsdienst gestartet", "", jetzt()));
    Ok((app, web_adr, kop_adr))
}

/// Erster Betreiber aus der Umgebung oder Einrichtungscode im Log.
fn einrichtung(app: &Geteilt) {
    let k = &app.konfig;
    if !k.admin_name.is_empty() && !k.admin_passwort.is_empty() {
        let code = app.mit(|kern| kern.einrichtung_vorbereiten());
        if let Some(code) = code {
            match app.mit(|kern| kern.einrichten(&code, &k.admin_name, &k.admin_passwort, jetzt())) {
                Ok(()) => tracing::info!("Erster Betreiber {} aus NPV_ADMIN_NAME angelegt", k.admin_name),
                Err(f) => tracing::error!("NPV_ADMIN_NAME/NPV_ADMIN_PASSWORT: {}", f.text),
            }
        }
        return;
    }
    if let Some(code) = app.mit(|kern| kern.einrichtung_vorbereiten()) {
        tracing::warn!("Noch kein Verwalter. Einrichtungscode (einmalig, gilt bis zum Neustart): {code}");
    }
}

/// Stündlich alte Zeilen löschen.
async fn pflege(app: Geteilt) {
    loop {
        app.mit(|k| k.aufraeumen(jetzt()));
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}
