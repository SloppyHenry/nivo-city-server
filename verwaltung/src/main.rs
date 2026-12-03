//! Start des Verwaltungsdienstes: Ablage laden, Schreiber, Web, Kopplung, Pflege.
//! `npv-verwaltung konten-uebernehmen <konten.json>` übernimmt die Konten aus G1d.
use npv_verwaltung::{start, umzug};

#[tokio::main]
async fn main() {
    // Vor dem Lesen der übrigen Konfiguration, damit auch deren Fehler im Log stehen.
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
