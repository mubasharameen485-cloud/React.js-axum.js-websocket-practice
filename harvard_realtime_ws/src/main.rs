// src/main.rs

mod database;
mod socket;
mod route;
mod handlers;
mod crypto; // Nayi file ko link kiya
use dotenvy::dotenv;
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;
use tracing::info;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tower_governor::{governor::GovernorConfigBuilder, GovernorLayer};

// AppState mein ab Registry (Telephone Exchange) hai
#[derive(Clone)]
pub struct AppState {
    pub pool: sqlx::PgPool,
    pub registry: Arc<Mutex<HashMap<String, mpsc::UnboundedSender<crate::socket::ChatMessage>>>>,
}

#[tokio::main]
async fn main() {
    dotenv().ok();
    tracing_subscriber::fmt().init();

    let pool = database::connect_and_setup().await;

    // Registry (Khali HashMap) banayi
    let registry = Arc::new(Mutex::new(HashMap::new()));

    // State tayar ki (Yahan 'tx' nahi, 'registry' hai)
    let state = AppState { pool, registry };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    // Rate Limiter (Traffic Police) tayar kiya
    let governor_conf = Box::new(
        GovernorConfigBuilder::default()
            .per_second(5)
            .burst_size(5)
            .finish()
            .unwrap(),
    );

    let app = route::create_router(state)
        .layer(cors)
        .nest_service("/uploads", ServeDir::new("uploads"))
        .layer(GovernorLayer {
            config: Box::leak(governor_conf),
        });

    let listener = TcpListener::bind("0.0.0.0:3000").await.unwrap();
    info!("Secure Private Chat Server port 3000 par chal raha hai...");

    axum::serve(listener, app).await.unwrap();
}