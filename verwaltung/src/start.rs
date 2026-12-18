//! Assemble and start the service; background jobs only on the leader instance.
use crate::ablage::Ablage;
use crate::app::{App, Geteilt};
use crate::kern::Kern;
use crate::konfig::Konfig;
use crate::passwort::Staerke;
use crate::zeit::jetzt;
use std::net::SocketAddr;
use std::sync::atomic::AtomicI64;
use std::sync::Arc;
use std::time::Duration;

pub async fn ausfuehren() -> Result<(), String> {
    let konfig = Konfig::aus_umgebung()?;
    let (app, web, kopplung) = starten(konfig).await?;
    tracing::info!(instanz = %app.konfig.instanz, "Verwaltung bereit: Web http://{web}/admin/, Kopplung ws://{kopplung}");
    tokio::spawn(crate::liste_melden::schleife(app.clone()));
    tokio::spawn(pflege(app.clone()));
    beenden_signal().await;
    tracing::info!("SIGTERM: speichere und beende");
    app.barriere().await;
    Ok(())
}

/// Waits for SIGTERM or Ctrl+C.
async fn beenden_signal() {
    #[cfg(unix)]
    {
        let mut term = match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(s) => s,
            Err(_) => return std::future::pending().await,
        };
        tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

/// Loads storage, binds web and coupling; returns the bound addresses.
pub async fn starten(konfig: Konfig) -> Result<(Geteilt, SocketAddr, SocketAddr), String> {
    let mut ablage = Ablage::oeffnen(&konfig.db, &konfig.db_lesen, &konfig.schluessel).await?;
    let (saetze, protokoll, chat) = ablage.laden().await?;
    let stand = Arc::new(AtomicI64::new(ablage.stand().await?));
    let mut kern = Kern::neu(if konfig.test { Staerke::TEST } else { Staerke::ECHT });
    kern.laden(saetze, protokoll, chat);
    let schreiber = crate::schreiber::starten(ablage, stand.clone());
    let app = App::neu(kern, schreiber, stand, konfig.clone());
    app.fuehren(jetzt()).await;
    einrichtung(&app);
    if let Err(e) = crate::fern::id_festlegen(&konfig) {
        tracing::error!("Server-ID nicht festgelegt, zentrale Konten brauchen dann oeffentliche_adresse: {e}");
    }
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
    tokio::spawn(fuehrung(app.clone()));
    tokio::spawn(crate::kopplung::auftraege(app.clone()));
    tokio::spawn(crate::koordinator::schleife(app.clone()));
    if konfig.fern.is_some() {
        match crate::fern::starten(&app, web_adr).await {
            Ok(f) => {
                let _ = app.fern.set(f);
                // The server ID is known only now: write again so `konten_ziel` is not empty.
                app.einstellungen_schreiben();
            }
            Err(e) => tracing::error!("Fernzugang (iroh) nicht gestartet: {e}"),
        }
    }
    app.mit(|k| k.protokollieren("start", &format!("Verwaltungsdienst {} gestartet", konfig.instanz), "", jetzt()));
    Ok((app, web_adr, kop_adr))
}

/// First operator from the environment; otherwise the web interface asks for name and password.
fn einrichtung(app: &Geteilt) {
    let k = &app.konfig;
    if !k.admin_name.is_empty() && !k.admin_passwort.is_empty() {
        match app.mit(|kern| kern.einrichten_vorgegeben(&k.admin_name, &k.admin_passwort, jetzt())) {
            Ok(true) => tracing::info!("Erster Betreiber {} aus NPV_ADMIN_NAME angelegt", k.admin_name),
            Ok(false) => {}
            Err(f) => tracing::error!("NPV_ADMIN_NAME/NPV_ADMIN_PASSWORT: {}", f.text),
        }
    } else if app.mit(|kern| kern.verwalter.is_empty()) {
        tracing::warn!("Noch kein Verwalter: Name und Passwort in der Web-Verwaltung festlegen.");
    }
}

/// Renew the leader lease every 10 s (expires after 30 s).
async fn fuehrung(app: Geteilt) {
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let vorher = app.ist_leiter();
        if app.fuehren(jetzt()).await != vorher {
            tracing::info!(leiter = !vorher, "Leader-Wechsel");
        }
    }
}

/// Delete old lines every 5 minutes (leader only) so short chat retention takes effect.
async fn pflege(app: Geteilt) {
    loop {
        if app.ist_leiter() {
            app.abgleichen().await;
            app.mit(|k| k.aufraeumen(jetzt()));
        }
        tokio::time::sleep(Duration::from_secs(300)).await;
    }
}
