//! Start des Verwaltungsdienstes: Ablage laden, Schreiber, Web, Kopplung, Pflege.
//! `npv-verwaltung konten-uebernehmen <konten.json>` übernimmt die Konten aus G1d.
use npv_verwaltung::{start, umzug};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let args: Vec<String> = std::env::args().collect();
    let ergebnis = match args.get(1).map(String::as_str) {
        Some("konten-uebernehmen") => umzug::ausfuehren(args.get(2).map(String::as_str).unwrap_or("")).await,
        _ => start::ausfuehren().await,
    };
    if let Err(e) = ergebnis {
        eprintln!("Fehler: {e}");
        std::process::exit(1);
    }
}
