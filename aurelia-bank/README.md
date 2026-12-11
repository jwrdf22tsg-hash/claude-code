# Aurelia Quantum Bank (demo)

A "watch-only" online bank prototype: customers see balances and send virtual money, operations staff
approve/reject/adjust from an admin console. **All funds are simulated.** Not a licensed bank.

- **Backend (Rust, axum):** accounts, IBAN (mod-97) validation, SEPA/SWIFT/internal transfers, 16-currency quotes, admin review queue.
- **Security:** Argon2id passwords · random 256-bit HttpOnly/SameSite=Strict sessions · CSRF header · login throttling ·
  strict CSP · SHA3-256 hash-chained ledger where every block is signed with **ML-DSA-65 (FIPS 204)**.
- **Frontend:** dependency-free HTML/CSS/JS — liquid-glass UI, canvas lattice background, animated loader, split-text hero,
  interactive 3D globe with live payment arcs, scroll reveals, tilt cards, counters. Respects `prefers-reduced-motion`.

## Run
```
cargo run --release
# ADMIN_EMAIL / ADMIN_PASSWORD (>=12 chars) env vars set the admin; otherwise a random password is printed once at first start.
# PORT (default 8080), DATA_DIR (default ./data), SECURE_COOKIES=1 behind HTTPS.
```
LAN: `HOST=0.0.0.0 cargo run --release`, then open `http://<your-computer-ip>:8080` from any device on the Wi-Fi
(allow the port in your firewall; traffic is unencrypted HTTP, so use it for the demo only, with throwaway passwords).

Pages: `/` landing · `/login` · `/dashboard` · `/admin` · `/legal`.

## Honest limits
- "Quantum security" here = post-quantum **signatures** on the ledger. The `ml-dsa` crate is unaudited. Transport must be
  TLS (ideally hybrid X25519+ML-KEM) terminated by your reverse proxy; the app itself serves plain HTTP on 127.0.0.1.
- Data is a JSON file with a single mutex — fine for a demo, not for production. No KYC/AML, 2FA, or email verification.
- Operating a real bank/payment service requires a licence (EU PSD2/CRD) and a security audit.
