use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use ml_dsa::{signature::Keypair, MlDsa65, Seed, Signer, SigningKey, Verifier, VerifyingKey};
use sha3::{Digest, Sha3_256};

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("os randomness");
    b
}

pub fn random_token() -> String {
    hex::encode(random_bytes::<32>())
}

pub fn hash_password(pw: &str) -> String {
    Argon2::default().hash_password(pw.as_bytes()).expect("argon2").to_string()
}

pub fn verify_password(pw: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(h) => Argon2::default().verify_password(pw.as_bytes(), &h).is_ok(),
        Err(_) => false,
    }
}

pub fn sha3_hex(data: &[u8]) -> String {
    hex::encode(Sha3_256::digest(data))
}

/// Post-quantum (ML-DSA-65, FIPS 204) ledger signer. Seed is persisted so signatures stay verifiable across restarts.
pub struct Pq {
    sk: SigningKey<MlDsa65>,
}

impl Pq {
    pub fn from_seed_bytes(seed: [u8; 32]) -> Self {
        let seed = Seed::try_from(&seed[..]).expect("32-byte seed");
        Pq { sk: SigningKey::<MlDsa65>::from_seed(&seed) }
    }
    pub fn sign_hex(&self, msg: &[u8]) -> String {
        let sig = self.sk.sign(msg);
        hex::encode(sig.encode())
    }
    pub fn verify_hex(&self, msg: &[u8], sig_hex: &str) -> bool {
        let Ok(bytes) = hex::decode(sig_hex) else { return false };
        let Ok(enc) = ml_dsa::EncodedSignature::<MlDsa65>::try_from(&bytes[..]) else { return false };
        let Some(sig) = ml_dsa::Signature::<MlDsa65>::decode(&enc) else { return false };
        let vk: VerifyingKey<MlDsa65> = self.sk.verifying_key();
        vk.verify(msg, &sig).is_ok()
    }
    pub fn public_fingerprint(&self) -> String {
        use ml_dsa::KeyExport;
        let vk = self.sk.verifying_key();
        sha3_hex(&vk.to_bytes())
    }
}

/// IBAN mod-97 helpers (demo accounts use Luxembourg-style IBANs).
pub fn iban_valid(iban: &str) -> bool {
    let s: String = iban.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
    if s.len() < 15 || s.len() > 34 || !s.chars().all(|c| c.is_ascii_alphanumeric()) {
        return false;
    }
    let rearranged = format!("{}{}", &s[4..], &s[..4]);
    let mut rem: u32 = 0;
    for c in rearranged.chars() {
        let v = c.to_digit(36).unwrap();
        rem = if v >= 10 { (rem * 100 + v) % 97 } else { (rem * 10 + v) % 97 };
    }
    rem == 1
}

pub fn make_iban() -> String {
    let n = u64::from_le_bytes(random_bytes::<8>()) % 10_000_000_000_000;
    let bban = format!("199{:013}", n);
    let mut rem: u32 = 0;
    for c in format!("{bban}LU00").chars() {
        let v = c.to_digit(36).unwrap();
        rem = if v >= 10 { (rem * 100 + v) % 97 } else { (rem * 10 + v) % 97 };
    }
    format!("LU{:02}{}", 98 - rem, bban)
}

pub fn normalize_iban(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase()
}
