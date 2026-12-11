use crate::{crypto::*, model::*};
use axum::{
    extract::{Path, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

type S = State<Arc<AppState>>;
type R = Result<Response, (StatusCode, Json<Value>)>;

fn err(code: StatusCode, msg: &str) -> (StatusCode, Json<Value>) {
    (code, Json(json!({ "error": msg })))
}
fn ok(v: Value) -> R {
    Ok(Json(v).into_response())
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/register", post(register))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/transactions", get(transactions))
        .route("/api/quote", post(quote_h))
        .route("/api/transfer", post(transfer))
        .route("/api/security", get(security))
        .route("/api/admin/overview", get(admin_overview))
        .route("/api/admin/transfer/{id}/{action}", post(admin_decide))
        .route("/api/admin/account/{id}/adjust", post(admin_adjust))
        .route("/api/admin/user/{id}/freeze", post(admin_freeze))
        .route("/api/admin/ledger", get(admin_ledger))
        .fallback(static_files)
        .layer(middleware::from_fn(guard))
        .with_state(state)
}

/// Security headers on every response + CSRF guard (custom header required on state-changing calls).
async fn guard(req: Request, next: Next) -> Response {
    if req.method() == Method::POST && req.headers().get("x-requested-with").map(|v| v != "aurelia").unwrap_or(true) {
        return err(StatusCode::FORBIDDEN, "missing request header").into_response();
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    for (k, v) in [
        ("content-security-policy", "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("x-frame-options", "DENY"),
        ("cross-origin-opener-policy", "same-origin"),
        ("permissions-policy", "camera=(), microphone=(), geolocation=()"),
        ("strict-transport-security", "max-age=63072000; includeSubDomains"),
        ("cache-control", "no-store"),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
    res
}

// ---------- static files ----------
macro_rules! asset {
    ($p:literal) => {
        include_str!(concat!("../web/", $p))
    };
}
async fn static_files(req: Request) -> Response {
    let (ct, body): (&str, &str) = match req.uri().path() {
        "/" | "/index.html" => ("text/html; charset=utf-8", asset!("index.html")),
        "/login" | "/login.html" => ("text/html; charset=utf-8", asset!("login.html")),
        "/dashboard" | "/dashboard.html" => ("text/html; charset=utf-8", asset!("dashboard.html")),
        "/admin" | "/admin.html" => ("text/html; charset=utf-8", asset!("admin.html")),
        "/legal" | "/legal.html" => ("text/html; charset=utf-8", asset!("legal.html")),
        "/assets/style.css" => ("text/css; charset=utf-8", asset!("style.css")),
        "/assets/fx.js" => ("text/javascript; charset=utf-8", asset!("fx.js")),
        "/assets/landing.js" => ("text/javascript; charset=utf-8", asset!("landing.js")),
        "/assets/app.js" => ("text/javascript; charset=utf-8", asset!("app.js")),
        "/assets/logo.svg" => ("image/svg+xml", asset!("logo.svg")),
        _ => return (StatusCode::NOT_FOUND, "Not found").into_response(),
    };
    ([(header::CONTENT_TYPE, ct)], body.to_string()).into_response()
}

// ---------- auth helpers ----------
fn sid_from(h: &HeaderMap) -> Option<String> {
    let c = h.get(header::COOKIE)?.to_str().ok()?;
    c.split(';').filter_map(|p| p.trim().strip_prefix("sid=")).next().map(|s| s.to_string())
}

fn session_user(inner: &mut Inner, h: &HeaderMap) -> Option<User> {
    let sid = sid_from(h)?;
    let t = now();
    let uid = match inner.sessions.get(&sid) {
        Some(s) if s.expires > t => s.user_id,
        _ => {
            inner.sessions.remove(&sid);
            return None;
        }
    };
    inner.db.users.iter().find(|u| u.id == uid).cloned()
}

fn cookie(sid: &str, max_age: u64) -> String {
    let secure = if std::env::var("SECURE_COOKIES").as_deref() == Ok("1") { "; Secure" } else { "" };
    format!("sid={sid}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{secure}")
}

fn user_json(db: &Db, u: &User) -> Value {
    let accts: Vec<&Account> = db.accounts.iter().filter(|a| a.user_id == u.id).collect();
    json!({ "id": u.id, "email": u.email, "name": u.name, "admin": u.admin, "frozen": u.frozen, "accounts": accts })
}

// ---------- handlers ----------
#[derive(Deserialize)]
struct Creds { email: String, password: String, name: Option<String> }

fn valid_email(e: &str) -> bool {
    e.len() <= 120 && e.matches('@').count() == 1 && e.split('@').nth(1).map(|d| d.contains('.')).unwrap_or(false) && !e.contains(char::is_whitespace)
}

async fn register(State(s): S, Json(c): Json<Creds>) -> R {
    let email = c.email.trim().to_lowercase();
    let name = c.name.unwrap_or_default().trim().to_string();
    if !valid_email(&email) { return Err(err(StatusCode::BAD_REQUEST, "Enter a valid email address.")); }
    if name.len() < 2 || name.len() > 80 { return Err(err(StatusCode::BAD_REQUEST, "Enter your full name.")); }
    if c.password.len() < 12 || c.password.len() > 200 { return Err(err(StatusCode::BAD_REQUEST, "Password must be at least 12 characters.")); }
    let pw_hash = hash_password(&c.password); // outside the lock: argon2 is slow
    let mut g = s.inner.lock().unwrap();
    if g.db.users.iter().any(|u| u.email == email) { return Err(err(StatusCode::CONFLICT, "An account with this email already exists.")); }
    let uid = g.db.id();
    g.db.users.push(User { id: uid, email, name, pw_hash, admin: false, frozen: false, created: now() });
    let aid = g.db.id();
    let iban = make_iban();
    g.db.accounts.push(Account { id: aid, user_id: uid, iban, currency: "EUR".into(), balance: 250_000 });
    let eid = g.db.id();
    g.db.entries.push(Entry { id: eid, account_id: aid, ts: now(), desc: "Welcome credit (demo funds)".into(), amount: 250_000, balance_after: 250_000 });
    let db = &mut g.db;
    s.append_block(db, format!("register user={uid} account={aid} credit=250000"));
    s.save(&g.db);
    ok(json!({ "ok": true }))
}

async fn login(State(s): S, Json(c): Json<Creds>) -> R {
    let email = c.email.trim().to_lowercase();
    let t = now();
    let (hash, uid) = {
        let g = s.inner.lock().unwrap();
        if let Some((n, until)) = g.fails.get(&email) {
            if *n >= 5 && *until > t { return Err(err(StatusCode::TOO_MANY_REQUESTS, "Too many attempts. Try again in a few minutes.")); }
        }
        match g.db.users.iter().find(|u| u.email == email) {
            Some(u) => (u.pw_hash.clone(), Some(u.id)),
            None => (String::new(), None),
        }
    };
    // constant-ish work whether or not the user exists
    let good = if uid.is_some() { verify_password(&c.password, &hash) } else { let _ = hash_password(&c.password); false };
    let mut g = s.inner.lock().unwrap();
    if !good {
        let e = g.fails.entry(email).or_insert((0, 0));
        if e.1 < t { *e = (0, 0); }
        e.0 += 1;
        e.1 = t + 300;
        return Err(err(StatusCode::UNAUTHORIZED, "Incorrect email or password."));
    }
    g.fails.remove(&email);
    let sid = random_token();
    g.sessions.insert(sid.clone(), Session { user_id: uid.unwrap(), expires: t + 3600 });
    let mut res = Json(json!({ "ok": true })).into_response();
    res.headers_mut().insert(header::SET_COOKIE, cookie(&sid, 3600).parse().unwrap());
    Ok(res)
}

async fn logout(State(s): S, h: HeaderMap) -> R {
    if let Some(sid) = sid_from(&h) { s.inner.lock().unwrap().sessions.remove(&sid); }
    let mut res = Json(json!({ "ok": true })).into_response();
    res.headers_mut().insert(header::SET_COOKIE, cookie("", 0).parse().unwrap());
    Ok(res)
}

fn need_user(g: &mut Inner, h: &HeaderMap) -> Result<User, (StatusCode, Json<Value>)> {
    session_user(g, h).ok_or_else(|| err(StatusCode::UNAUTHORIZED, "Please sign in."))
}
fn need_admin(g: &mut Inner, h: &HeaderMap) -> Result<User, (StatusCode, Json<Value>)> {
    let u = need_user(g, h)?;
    if u.admin { Ok(u) } else { Err(err(StatusCode::FORBIDDEN, "Admin only.")) }
}

async fn me(State(s): S, h: HeaderMap) -> R {
    let mut g = s.inner.lock().unwrap();
    let u = need_user(&mut g, &h)?;
    ok(user_json(&g.db, &u))
}

async fn transactions(State(s): S, h: HeaderMap) -> R {
    let mut g = s.inner.lock().unwrap();
    let u = need_user(&mut g, &h)?;
    let ids: Vec<u64> = g.db.accounts.iter().filter(|a| a.user_id == u.id).map(|a| a.id).collect();
    let mut e: Vec<&Entry> = g.db.entries.iter().filter(|e| ids.contains(&e.account_id)).collect();
    e.sort_by(|a, b| b.id.cmp(&a.id));
    let t: Vec<&Transfer> = g.db.transfers.iter().filter(|t| ids.contains(&t.from_account)).collect();
    ok(json!({ "entries": e, "transfers": t }))
}

#[derive(Deserialize)]
struct TransferReq { to_name: String, to_iban: String, amount: f64, currency: String, note: Option<String> }

const SEPA: &[&str] = &["AT","BE","BG","HR","CY","CZ","DK","EE","FI","FR","DE","GR","HU","IE","IT","LV","LT","LU","MT","NL","PL","PT","RO","SK","SI","ES","SE","IS","LI","NO","CH","MC","SM","AD","VA","GB"];

async fn quote_h(State(_s): S, Json(r): Json<TransferReq>) -> R {
    let cents = (r.amount * 100.0).round() as i64;
    let iban = normalize_iban(&r.to_iban);
    let kind = if r.currency == "EUR" && SEPA.contains(&iban.get(..2).unwrap_or("")) { "SEPA" } else { "SWIFT" };
    let (fee, target) = quote(cents, kind, &r.currency).ok_or_else(|| err(StatusCode::BAD_REQUEST, "Unsupported currency."))?;
    ok(json!({ "kind": kind, "fee": fee, "target_amount": target }))
}

async fn transfer(State(s): S, h: HeaderMap, Json(r): Json<TransferReq>) -> R {
    let mut g = s.inner.lock().unwrap();
    let u = need_user(&mut g, &h)?;
    if u.frozen { return Err(err(StatusCode::FORBIDDEN, "Your account is frozen. Contact support.")); }
    if !r.amount.is_finite() || r.amount < 0.01 || r.amount > 1_000_000.0 { return Err(err(StatusCode::BAD_REQUEST, "Enter a valid amount.")); }
    let cents = (r.amount * 100.0).round() as i64;
    let name = r.to_name.trim().to_string();
    let note = r.note.unwrap_or_default().trim().chars().take(140).collect::<String>();
    if name.len() < 2 || name.len() > 80 { return Err(err(StatusCode::BAD_REQUEST, "Enter the recipient's name.")); }
    let iban = normalize_iban(&r.to_iban);
    if !iban_valid(&iban) { return Err(err(StatusCode::BAD_REQUEST, "That IBAN is not valid (checksum failed).")); }
    let from = g.db.accounts.iter().find(|a| a.user_id == u.id).cloned().ok_or_else(|| err(StatusCode::BAD_REQUEST, "No account."))?;
    if from.iban == iban { return Err(err(StatusCode::BAD_REQUEST, "You can't send money to your own account.")); }
    let internal = g.db.accounts.iter().find(|a| a.iban == iban).map(|a| a.id);
    let kind = if internal.is_some() && r.currency == "EUR" { "INTERNAL" } else if r.currency == "EUR" && SEPA.contains(&&iban[..2]) { "SEPA" } else { "SWIFT" };
    let (fee, target) = quote(cents, kind, &r.currency).ok_or_else(|| err(StatusCode::BAD_REQUEST, "Unsupported currency."))?;
    let total = cents + fee;
    if total > from.balance { return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "Insufficient funds.")); }

    let tid = g.db.id();
    let status = if kind == "INTERNAL" { "completed" } else { "pending" };
    let t = now();
    g.db.transfers.push(Transfer { id: tid, from_account: from.id, to_name: name.clone(), to_iban: iban.clone(), amount: cents, fee, target_currency: r.currency.clone(), target_amount: target, kind: kind.into(), note, status: status.into(), created: t, decided: if status == "completed" { Some(t) } else { None } });
    let bal = {
        let a = g.db.accounts.iter_mut().find(|a| a.id == from.id).unwrap();
        a.balance -= total;
        a.balance
    };
    let eid = g.db.id();
    g.db.entries.push(Entry { id: eid, account_id: from.id, ts: t, desc: format!("{kind} transfer to {name}{}", if status == "pending" { " (pending review)" } else { "" }), amount: -total, balance_after: bal });
    if let Some(to_id) = internal {
        let nb = { let a = g.db.accounts.iter_mut().find(|a| a.id == to_id).unwrap(); a.balance += cents; a.balance };
        let eid = g.db.id();
        g.db.entries.push(Entry { id: eid, account_id: to_id, ts: t, desc: format!("Transfer from {}", u.name), amount: cents, balance_after: nb });
    }
    let db = &mut g.db;
    s.append_block(db, format!("transfer id={tid} kind={kind} from={} amount={cents} fee={fee} status={status}", from.id));
    s.save(&g.db);
    ok(json!({ "ok": true, "id": tid, "status": status, "kind": kind }))
}

async fn security(State(s): S) -> R {
    let g = s.inner.lock().unwrap();
    let (valid, _) = s.verify_chain(&g.db);
    let head = g.db.chain.last();
    ok(json!({
        "signature": "ML-DSA-65 (FIPS 204)", "hash": "SHA3-256", "password": "Argon2id",
        "blocks": g.db.chain.len(), "head": head.map(|b| b.hash.clone()), "chain_valid": valid,
        "key_fingerprint": s.pq.public_fingerprint(),
    }))
}

// ---------- admin ----------
async fn admin_overview(State(s): S, h: HeaderMap) -> R {
    let mut g = s.inner.lock().unwrap();
    need_admin(&mut g, &h)?;
    let users: Vec<Value> = g.db.users.iter().map(|u| json!({ "id": u.id, "email": u.email, "name": u.name, "admin": u.admin, "frozen": u.frozen, "created": u.created,
        "accounts": g.db.accounts.iter().filter(|a| a.user_id == u.id).collect::<Vec<_>>() })).collect();
    let total: i64 = g.db.accounts.iter().map(|a| a.balance).sum();
    let mut tr: Vec<Value> = g.db.transfers.iter().map(|t| {
        let owner = g.db.accounts.iter().find(|a| a.id == t.from_account).and_then(|a| g.db.users.iter().find(|u| u.id == a.user_id)).map(|u| u.email.clone());
        let mut v = serde_json::to_value(t).unwrap();
        v["from_user"] = json!(owner);
        v
    }).collect();
    tr.reverse();
    ok(json!({ "users": users, "transfers": tr, "total_balance": total, "pending": g.db.transfers.iter().filter(|t| t.status == "pending").count() }))
}

async fn admin_decide(State(s): S, h: HeaderMap, Path((id, action)): Path<(u64, String)>) -> R {
    let mut g = s.inner.lock().unwrap();
    let adm = need_admin(&mut g, &h)?;
    let t = g.db.transfers.iter().find(|t| t.id == id).cloned().ok_or_else(|| err(StatusCode::NOT_FOUND, "No such transfer."))?;
    if t.status != "pending" { return Err(err(StatusCode::CONFLICT, "Already decided.")); }
    let ts = now();
    let new_status = match action.as_str() {
        "approve" => "completed",
        "reject" => {
            let nb = { let a = g.db.accounts.iter_mut().find(|a| a.id == t.from_account).unwrap(); a.balance += t.amount + t.fee; a.balance };
            let eid = g.db.id();
            g.db.entries.push(Entry { id: eid, account_id: t.from_account, ts, desc: format!("Refund: transfer to {} rejected", t.to_name), amount: t.amount + t.fee, balance_after: nb });
            "rejected"
        }
        _ => return Err(err(StatusCode::BAD_REQUEST, "Unknown action.")),
    };
    {
        let tr = g.db.transfers.iter_mut().find(|x| x.id == id).unwrap();
        tr.status = new_status.into();
        tr.decided = Some(ts);
    }
    let db = &mut g.db;
    s.append_block(db, format!("transfer_{new_status} id={id} by_admin={}", adm.id));
    s.save(&g.db);
    ok(json!({ "ok": true, "status": new_status }))
}

#[derive(Deserialize)]
struct Adjust { amount: f64, reason: String }

async fn admin_adjust(State(s): S, h: HeaderMap, Path(id): Path<u64>, Json(a): Json<Adjust>) -> R {
    let mut g = s.inner.lock().unwrap();
    let adm = need_admin(&mut g, &h)?;
    if !a.amount.is_finite() || a.amount == 0.0 || a.amount.abs() > 10_000_000.0 { return Err(err(StatusCode::BAD_REQUEST, "Invalid amount.")); }
    let reason: String = a.reason.trim().chars().take(100).collect();
    if reason.len() < 3 { return Err(err(StatusCode::BAD_REQUEST, "A reason is required.")); }
    let cents = (a.amount * 100.0).round() as i64;
    let acct = g.db.accounts.iter_mut().find(|x| x.id == id).ok_or_else(|| err(StatusCode::NOT_FOUND, "No such account."))?;
    if acct.balance + cents < 0 { return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "Would overdraw the account.")); }
    acct.balance += cents;
    let bal = acct.balance;
    let eid = g.db.id();
    g.db.entries.push(Entry { id: eid, account_id: id, ts: now(), desc: format!("Adjustment: {reason}"), amount: cents, balance_after: bal });
    let db = &mut g.db;
    s.append_block(db, format!("adjust account={id} amount={cents} by_admin={}", adm.id));
    s.save(&g.db);
    ok(json!({ "ok": true, "balance": bal }))
}

#[derive(Deserialize)]
struct Freeze { frozen: bool }

async fn admin_freeze(State(s): S, h: HeaderMap, Path(id): Path<u64>, Json(f): Json<Freeze>) -> R {
    let mut g = s.inner.lock().unwrap();
    let adm = need_admin(&mut g, &h)?;
    let u = g.db.users.iter_mut().find(|u| u.id == id).ok_or_else(|| err(StatusCode::NOT_FOUND, "No such user."))?;
    if u.admin { return Err(err(StatusCode::BAD_REQUEST, "Cannot freeze an admin.")); }
    u.frozen = f.frozen;
    let db = &mut g.db;
    s.append_block(db, format!("freeze user={id} frozen={} by_admin={}", f.frozen, adm.id));
    s.save(&g.db);
    ok(json!({ "ok": true }))
}

async fn admin_ledger(State(s): S, h: HeaderMap) -> R {
    let mut g = s.inner.lock().unwrap();
    need_admin(&mut g, &h)?;
    let (valid, bad) = s.verify_chain(&g.db);
    let blocks: Vec<Value> = g.db.chain.iter().rev().take(60).map(|b| json!({ "idx": b.idx, "ts": b.ts, "event": b.event, "hash": b.hash, "sig_len": b.sig.len() / 2 })).collect();
    ok(json!({ "valid": valid, "first_bad": bad, "total": g.db.chain.len(), "blocks": blocks }))
}
