//! Admin service startup: load storage, writer, web, coupling, maintenance.
//! `npv-verwaltung konten-uebernehmen <konten.json>` imports accounts from the old file format.
use npv_verwaltung::{start, umzug};

#[tokio::main]
async fn main() {
    // Before reading the rest of the configuration, so its errors end up in the log too.
    let instanz =
        std::env::var("NPV_INSTANZ").unwrap_or_else(|_| format!("npv-{}", npv_verwaltung::geheim::zufall_hex(4)));
    std::env::set_var("NPV_INSTANZ", &instanz);
    npv_verwaltung::logs::einrichten(&instanz);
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
