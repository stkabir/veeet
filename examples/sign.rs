//! Firma de los Releases de Veeet (ed25519 sobre el SHA-256 del exe).
//!
//! - `cargo run --example sign -- keygen`: crea un par de claves. La privada
//!   va como secreto `VEEET_SIGNING_KEY` del repo en GitHub; la pública, en
//!   `SIGNING_PUBLIC_KEY` de `src/update.rs`.
//! - `cargo run --example sign -- sign <archivo>`: con la privada en la
//!   variable `VEEET_SIGNING_KEY`, escribe `<archivo>.sig` (lo hace el
//!   workflow de release).

use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    let text = text.trim();
    assert!(text.len().is_multiple_of(2), "hex de longitud impar");
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex inválido"))
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("keygen") => {
            let mut seed = [0u8; 32];
            getrandom::getrandom(&mut seed).expect("sin aleatoriedad del sistema");
            let key = SigningKey::from_bytes(&seed);
            println!("privada (secreto VEEET_SIGNING_KEY): {}", hex(&seed));
            println!(
                "pública (SIGNING_PUBLIC_KEY):        {}",
                hex(key.verifying_key().as_bytes())
            );
        }
        Some("sign") => {
            let path = args.get(1).expect("falta el archivo");
            let secret = std::env::var("VEEET_SIGNING_KEY").expect("falta VEEET_SIGNING_KEY");
            let seed: [u8; 32] = unhex(&secret).try_into().expect("la clave debe tener 32 bytes");
            let key = SigningKey::from_bytes(&seed);
            let data = std::fs::read(path).expect("no se pudo leer el archivo");
            let digest = Sha256::digest(&data);
            let signature = key.sign(&digest);
            let out = format!("{path}.sig");
            std::fs::write(&out, hex(&signature.to_bytes())).expect("no se pudo escribir la firma");
            println!("firma escrita en {out}");
        }
        _ => eprintln!("uso: sign keygen | sign <archivo>"),
    }
}
