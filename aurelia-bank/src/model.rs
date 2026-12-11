use crate::crypto::*;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::PathBuf, sync::Mutex, time::{SystemTime, UNIX_EPOCH}};

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

#[derive(Serialize, Deserialize, Clone)]
pub struct User {
    pub id: u64,
    pub email: String,
    pub name: String,
    pub pw_hash: String,
    pub admin: bool,
    pub frozen: bool,
    pub created: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Account {
    pub id: u64,
    pub user_id: u64,
    pub iban: String,
    pub currency: String,
    pub balance: i64, // cents
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Transfer {
    pub id: u64,
    pub from_account: u64,
    pub to_name: String,
    pub to_iban: String,
    pub amount: i64,   // cents, EUR debited (excl. fee)
    pub fee: i64,
    pub target_currency: String,
    pub target_amount: i64, // cents in target currency
    pub kind: String,  // "SEPA" | "SWIFT" | "INTERNAL"
    pub note: String,
    pub status: String, // pending | completed | rejected
    pub created: u64,
    pub decided: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub id: u64,
    pub account_id: u64,
    pub ts: u64,
    pub desc: String,
    pub amount: i64,
    pub balance_after: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Block {
    pub idx: u64,
    pub ts: u64,
    pub event: String,
    pub prev: String,
    pub hash: String,
    pub sig: String,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Db {
    pub next_id: u64,
    pub users: Vec<User>,
    pub accounts: Vec<Account>,
    pub transfers: Vec<Transfer>,
    pub entries: Vec<Entry>,
    pub chain: Vec<Block>,
}

impl Db {
    pub fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

pub struct Session {
    pub user_id: u64,
    pub expires: u64,
}

pub struct Inner {
    pub db: Db,
    pub sessions: HashMap<String, Session>,
    pub fails: HashMap<String, (u32, u64)>, // email -> (count, locked_until)
}

pub struct AppState {
    pub inner: Mutex<Inner>,
    pub pq: Pq,
    path: PathBuf,
}

pub const RATES: &[(&str, f64)] = &[
    ("EUR", 1.0), ("USD", 1.08), ("GBP", 0.85), ("CHF", 0.96), ("JPY", 163.0),
    ("AED", 3.97), ("CAD", 1.47), ("AUD", 1.64), ("SEK", 11.4), ("NOK", 11.6),
    ("PLN", 4.3), ("TRY", 35.0), ("INR", 90.5), ("SGD", 1.45), ("BRL", 5.5), ("ZAR", 19.6),
];

impl AppState {
    pub fn load() -> Self {
        let dir = PathBuf::from(std::env::var("DATA_DIR").unwrap_or_else(|_| "data".into()));
        fs::create_dir_all(&dir).expect("data dir");
        // ML-DSA seed persisted with owner-only permissions.
        let seed_path = dir.join("ledger.seed");
        let seed: [u8; 32] = match fs::read(&seed_path) {
            Ok(b) if b.len() == 32 => b.try_into().unwrap(),
            _ => {
                let s = random_bytes::<32>();
                fs::write(&seed_path, s).expect("write seed");
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&seed_path, fs::Permissions::from_mode(0o600));
                }
                s
            }
        };
        let path = dir.join("db.json");
        let db: Db = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let st = AppState {
            inner: Mutex::new(Inner { db, sessions: HashMap::new(), fails: HashMap::new() }),
            pq: Pq::from_seed_bytes(seed),
            path,
        };
        st.bootstrap_admin();
        st
    }

    fn bootstrap_admin(&self) {
        let mut g = self.inner.lock().unwrap();
        if g.db.users.iter().any(|u| u.admin) {
            return;
        }
        let email = std::env::var("ADMIN_EMAIL").unwrap_or_else(|_| "admin@aurelia.local".into());
        let (pw, generated) = match std::env::var("ADMIN_PASSWORD") {
            Ok(p) if p.len() >= 12 => (p, false),
            _ => (random_token()[..24].to_string(), true),
        };
        let id = g.db.id();
        g.db.users.push(User { id, email: email.clone(), name: "Operations".into(), pw_hash: hash_password(&pw), admin: true, frozen: false, created: now() });
        self.append_block(&mut g.db, format!("admin_bootstrap user={id}"));
        self.save(&g.db);
        println!("Admin account created: {email}");
        if generated {
            println!("Generated one-time admin password (shown once, change via ADMIN_PASSWORD for a fixed value): {pw}");
        }
    }

    pub fn save(&self, db: &Db) {
        let tmp = self.path.with_extension("tmp");
        if let Ok(b) = serde_json::to_vec_pretty(db) {
            if fs::write(&tmp, b).is_ok() {
                let _ = fs::rename(&tmp, &self.path);
            }
        }
    }

    /// Append a SHA3-256 hash-chained, ML-DSA-65-signed block.
    pub fn append_block(&self, db: &mut Db, event: String) {
        let idx = db.chain.len() as u64;
        let prev = db.chain.last().map(|b| b.hash.clone()).unwrap_or_else(|| "0".repeat(64));
        let ts = now();
        let hash = sha3_hex(format!("{idx}|{ts}|{event}|{prev}").as_bytes());
        let sig = self.pq.sign_hex(hash.as_bytes());
        db.chain.push(Block { idx, ts, event, prev, hash, sig });
    }

    pub fn verify_chain(&self, db: &Db) -> (bool, Option<u64>) {
        let mut prev = "0".repeat(64);
        for b in &db.chain {
            let h = sha3_hex(format!("{}|{}|{}|{}", b.idx, b.ts, b.event, prev).as_bytes());
            if h != b.hash || b.prev != prev || !self.pq.verify_hex(b.hash.as_bytes(), &b.sig) {
                return (false, Some(b.idx));
            }
            prev = b.hash.clone();
        }
        (true, None)
    }
}

pub fn quote(amount_cents: i64, kind: &str, currency: &str) -> Option<(i64, i64)> {
    let rate = RATES.iter().find(|(c, _)| *c == currency)?.1;
    let fee = if kind == "SWIFT" { 200 + amount_cents / 200 } else { 0 }; // €2 + 0.5%
    let target = (amount_cents as f64 * rate).round() as i64;
    Some((fee, target))
}
