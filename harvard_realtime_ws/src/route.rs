// src/route.rs

use axum::{routing::get, Router};
use crate::{socket::ws_handler, AppState}; // AppState import kiya

pub fn create_router(state: AppState) -> Router {
    Router::new()
        .route("/ws", get(ws_handler))
        .with_state(state) // Ab PgPool ki jagah AppState de rahe hain
}