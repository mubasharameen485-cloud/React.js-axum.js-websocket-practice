use sqlx::{postgres::PgPoolOptions, PgPool};
use std::env;
use tracing::info;

pub async fn connect_and_setup() -> PgPool {
    let db_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = PgPoolOptions::new().max_connections(5).connect(&db_url).await.unwrap();
    sqlx::migrate!().run(&pool).await.unwrap();
    info!("Database connected aur Migrations chal gayin!");
    pool
}