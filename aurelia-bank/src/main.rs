//! Aurelia Quantum Bank — demo ("watch-only") online bank.
//! Virtual money only. Backend: axum + argon2id + SHA3 hash-chained ledger signed with ML-DSA-65.

mod crypto;
mod model;
mod routes;

use std::{net::SocketAddr, sync::Arc};

#[tokio::main]
async fn main() {
    let state = Arc::new(model::AppState::load());
    let app = routes::router(state);
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    // HOST=0.0.0.0 exposes the site to every device on the local network (plain HTTP – demo only).
    let host: std::net::IpAddr = std::env::var("HOST").ok().and_then(|h| h.parse().ok()).unwrap_or([127, 0, 0, 1].into());
    let addr = SocketAddr::new(host, port);
    println!("Aurelia Quantum Bank (DEMO – virtual funds) listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
    axum::serve(listener, app).await.expect("serve");
}
