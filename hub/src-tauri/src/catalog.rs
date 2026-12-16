//! Catalogo dei moduli ALMA: elenco firmato (ed25519) dei moduli disponibili con l'impronta sha256 del loro manifest.
//! Catena di fiducia: chiave pubblica nel launcher -> firma del catalogo -> sha256 del manifest -> sha256 di ogni file.
use crate::manifest::allowed_url;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Chiave pubblica ufficiale di ALMA (la privata resta offline sul PC dell'autore).
pub const PUBLIC_KEY_HEX: &str = include_str!("../keys/alma-catalog.pub");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CatalogEntry {
    pub id: String,
    pub version: String,
    pub manifest_url: String,
    pub manifest_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub schema: u32,
    pub modules: Vec<CatalogEntry>,
}

/// Verifica la firma (esadecimale, 64 byte) sui byte esatti del catalogo con la chiave pubblica (esadecimale, 32 byte).
pub fn verify_signature(catalog: &[u8], sig_hex: &str, pub_hex: &str) -> Result<(), String> {
    let pk: [u8; 32] = hex::decode(pub_hex.trim()).map_err(|_| "chiave pubblica non valida")?.try_into().map_err(|_| "chiave pubblica non valida")?;
    let sg: [u8; 64] = hex::decode(sig_hex.trim()).map_err(|_| "firma non valida")?.try_into().map_err(|_| "firma non valida")?;
    let vk = VerifyingKey::from_bytes(&pk).map_err(|_| "chiave pubblica non valida")?;
    vk.verify_strict(catalog, &Signature::from_bytes(&sg)).map_err(|_| "firma del catalogo NON valida: catalogo rifiutato".to_string())
}

impl Catalog {
    /// Interpreta e convalida un catalogo già verificato nella firma.
    pub fn parse(bytes: &[u8], allow_loopback: bool) -> Result<Self, String> {
        let c: Catalog = serde_json::from_slice(bytes).map_err(|e| format!("catalogo non valido: {e}"))?;
        if c.schema != 1 {
            return Err(format!("schema del catalogo {} non supportato", c.schema));
        }
        for m in &c.modules {
            let id_ok = !m.id.is_empty() && m.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            let hash_ok = m.manifest_sha256.len() == 64 && m.manifest_sha256.bytes().all(|b| b.is_ascii_hexdigit());
            if !id_ok || !hash_ok || !allowed_url(&m.manifest_url, allow_loopback) || parse_version(&m.version).is_none() {
                return Err(format!("voce del catalogo non valida: {}", m.id));
            }
        }
        Ok(c)
    }
}

/// Il manifest scaricato deve avere esattamente l'impronta dichiarata nel catalogo firmato.
pub fn check_manifest(bytes: &[u8], expected_sha256: &str) -> Result<(), String> {
    if hex::encode(Sha256::digest(bytes)) == expected_sha256.to_lowercase() {
        Ok(())
    } else {
        Err("il manifest non corrisponde al catalogo firmato: rifiutato".into())
    }
}

/// "1.2.3" -> (1, 2, 3)
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let mut it = v.trim().split('.').map(|p| p.parse::<u64>().ok());
    let r = (it.next()??, it.next()??, it.next()??);
    if it.next().is_some() {
        return None;
    }
    Some(r)
}

/// Vero se `available` è più recente di `installed`.
pub fn is_newer(available: &str, installed: &str) -> bool {
    match (parse_version(available), parse_version(installed)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Aggiornamento disponibile: versione più recente OPPURE stesso numero ma contenuto pubblicato diverso
/// (impronta del manifest cambiata, o installazione precedente senza impronta registrata).
pub fn needs_update(installed_version: &str, installed_sha: Option<&str>, available_version: &str, available_sha: &str) -> bool {
    if is_newer(available_version, installed_version) {
        return true;
    }
    if is_newer(installed_version, available_version) {
        return false;
    }
    installed_sha.map(|s| !s.eq_ignore_ascii_case(available_sha)).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn sample(url: &str) -> Vec<u8> {
        format!(r#"{{"schema":1,"modules":[{{"id":"alma-eeg","version":"1.0.0","manifest_url":"{url}","manifest_sha256":"{}"}}]}}"#, "a".repeat(64))
            .into_bytes()
    }

    #[test]
    fn accepts_valid_signature_and_rejects_tampering() {
        let k = key();
        let pubhex = hex::encode(k.verifying_key().to_bytes());
        let c = sample("https://huggingface.co/alemc/ALMA-EEG/resolve/main/alma-module.json");
        let sig = hex::encode(k.sign(&c).to_bytes());
        verify_signature(&c, &sig, &pubhex).unwrap();
        let mut t = c.clone();
        t[20] ^= 1;
        assert!(verify_signature(&t, &sig, &pubhex).is_err());
        let other = hex::encode(SigningKey::from_bytes(&[9u8; 32]).verifying_key().to_bytes());
        assert!(verify_signature(&c, &sig, &other).is_err());
        assert!(verify_signature(&c, "zz", &pubhex).is_err());
    }

    #[test]
    fn parses_catalog_and_filters_urls() {
        let c = Catalog::parse(&sample("https://huggingface.co/x/y/resolve/main/alma-module.json"), false).unwrap();
        assert_eq!(c.modules[0].id, "alma-eeg");
        assert!(Catalog::parse(&sample("https://evil.example/m.json"), false).is_err());
        assert!(Catalog::parse(&sample("http://127.0.0.1:8765/m.json"), false).is_err());
        assert!(Catalog::parse(&sample("http://127.0.0.1:8765/m.json"), true).is_ok());
    }

    #[test]
    fn manifest_hash_is_enforced() {
        let m = b"{\"x\":1}";
        let h = hex::encode(Sha256::digest(m));
        check_manifest(m, &h).unwrap();
        assert!(check_manifest(b"{\"x\":2}", &h).is_err());
    }

    #[test]
    fn version_comparison() {
        assert!(is_newer("1.1.0", "1.0.0") && is_newer("2.0.0", "1.9.9") && is_newer("1.0.10", "1.0.9"));
        assert!(!is_newer("1.0.0", "1.0.0") && !is_newer("0.9.0", "1.0.0") && !is_newer("x", "1.0.0"));
        assert_eq!(parse_version("1.2"), None);
    }

    #[test]
    fn update_detection_uses_version_and_content() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        assert!(needs_update("1.0.0", Some(&a), "1.1.0", &a)); // versione nuova
        assert!(needs_update("1.0.0", Some(&a), "1.0.0", &b)); // stessa versione, contenuto cambiato
        assert!(needs_update("1.0.0", None, "1.0.0", &a)); // installazione senza impronta
        assert!(!needs_update("1.0.0", Some(&a), "1.0.0", &a)); // identico
        assert!(!needs_update("1.2.0", Some(&a), "1.1.0", &b)); // catalogo più vecchio: mai "aggiornare" all'indietro
    }

    #[test]
    fn embedded_public_key_is_valid() {
        let pk: [u8; 32] = hex::decode(PUBLIC_KEY_HEX.trim()).unwrap().try_into().unwrap();
        VerifyingKey::from_bytes(&pk).unwrap();
    }
}
