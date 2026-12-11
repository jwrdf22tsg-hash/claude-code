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
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    println!("Aurelia Quantum Bank (DEMO – virtual funds) listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
    axum::serve(listener, app).await.expect("serve");
}
