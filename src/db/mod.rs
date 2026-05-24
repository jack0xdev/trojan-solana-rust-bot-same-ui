pub mod models;
pub mod queries;

use sqlx::{postgres::PgPoolOptions, PgPool};

#[derive(Clone)]
pub struct Db {
    pub pool: PgPool,
}

pub async fn connect(database_url: &str) -> anyhow::Result<Db> {
    let pool = PgPoolOptions::new()
        .max_connections(100)
        .min_connections(5)
        .connect(database_url)
        .await?;
    Ok(Db { pool })
}
