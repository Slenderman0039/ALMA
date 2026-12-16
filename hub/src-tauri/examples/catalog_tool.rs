//! Strumento dell'autore (non incluso nel launcher): chiave di firma del catalogo e firma.
//!   cargo run --example catalog_tool -- keygen <chiave_privata> <chiave_pubblica>
//!   cargo run --example catalog_tool -- sign <chiave_privata> <file>      (scrive <file>.sig, esadecimale)
//! La chiave privata NON va mai nel repository né pubblicata.
use ed25519_dalek::{Signer, SigningKey};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("keygen") => {
            let (sk_path, pk_path) = (Path::new(&a[2]), Path::new(&a[3]));
            if sk_path.exists() {
                eprintln!("la chiave privata esiste già: non la sovrascrivo ({})", sk_path.display());
                std::process::exit(1);
            }
            let mut seed = [0u8; 32];
            getrandom::fill(&mut seed).expect("generatore casuale del sistema");
            let sk = SigningKey::from_bytes(&seed);
            std::fs::create_dir_all(sk_path.parent().unwrap()).unwrap();
            std::fs::write(sk_path, hex::encode(seed)).unwrap();
            std::fs::write(pk_path, hex::encode(sk.verifying_key().to_bytes())).unwrap();
            println!("chiave pubblica: {}", hex::encode(sk.verifying_key().to_bytes()));
        }
        Some("sign") => {
            let seed: [u8; 32] = hex::decode(std::fs::read_to_string(&a[2]).unwrap().trim()).unwrap().try_into().unwrap();
            let sk = SigningKey::from_bytes(&seed);
            let data = std::fs::read(&a[3]).unwrap();
            let sig = hex::encode(sk.sign(&data).to_bytes());
            std::fs::write(format!("{}.sig", a[3]), &sig).unwrap();
            println!("firmato {} ({} byte)", a[3], data.len());
        }
        _ => eprintln!("uso: catalog_tool keygen <priv> <pub> | sign <priv> <file>"),
    }
}
