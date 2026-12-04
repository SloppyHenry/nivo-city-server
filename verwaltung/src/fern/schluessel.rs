//! iroh-Schlüsselpaar des Servers (RELAY.md §3): einmal erzeugt, verschlüsselt mit einem aus
//! `NPV_SCHLUESSEL` abgeleiteten Unterschlüssel in `daten/server/iroh.key`. Neuer Schlüssel
//! heißt neue Server-ID; deshalb mitsichern.
use crate::tresor::Tresor;
use iroh::SecretKey;
use std::path::Path;

pub fn laden_oder_erzeugen(datei: &Path, haupt: &str) -> Result<SecretKey, String> {
    let tresor = Tresor::ableiten(haupt, "iroh");
    if let Ok(daten) = std::fs::read(datei) {
        let (klar, verschluesselt) =
            tresor.datei_auf(&daten).map_err(|e| format!("{}: {e} (NPV_SCHLUESSEL geändert?)", datei.display()))?;
        let roh: [u8; 32] = klar.try_into().map_err(|_| format!("{}: beschädigt", datei.display()))?;
        if !verschluesselt {
            return Err(format!("{}: unverschlüsselt, bitte prüfen", datei.display()));
        }
        return Ok(SecretKey::from_bytes(&roh));
    }
    let k = SecretKey::generate();
    if let Some(o) = datei.parent() {
        std::fs::create_dir_all(o).map_err(|e| format!("{}: {e}", o.display()))?;
    }
    std::fs::write(datei, tresor.datei_zu(&k.to_bytes())).map_err(|e| format!("{}: {e}", datei.display()))?;
    tracing::warn!("Neues Server-Schlüsselpaar erzeugt: {} (mitsichern!)", datei.display());
    Ok(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bleibt_gleich_und_braucht_den_schluessel() {
        let ordner = std::env::temp_dir().join(format!("npv-iroh-{}", crate::geheim::zufall_hex(4)));
        let datei = ordner.join("iroh.key");
        let a = laden_oder_erzeugen(&datei, &"s".repeat(32)).unwrap();
        let b = laden_oder_erzeugen(&datei, &"s".repeat(32)).unwrap();
        assert_eq!(a.public(), b.public());
        assert!(!std::fs::read(&datei).unwrap().windows(32).any(|w| w == a.to_bytes()), "nicht im Klartext");
        assert!(laden_oder_erzeugen(&datei, &"x".repeat(32)).is_err());
        let _ = std::fs::remove_dir_all(ordner);
    }
}
