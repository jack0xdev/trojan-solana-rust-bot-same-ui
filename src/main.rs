mod cache;
mod config;
mod crypto;
mod db;
mod error;
mod handlers;
mod keyboards;
mod solana;
mod state;
mod utils;
mod workers;

use std::{net::SocketAddr, sync::Arc};

use anyhow::Context;
use axum::{extract::State as AxumState, http::StatusCode, response::IntoResponse, routing::{get, post}, Json, Router};
use config::Config;
use reqwest::Client;
use teloxide::{prelude::*, types::Update};
use tokio::sync::Semaphore;
use tower_http::trace::TraceLayer;
use tracing::{error, info};
use url::Url;

#[derive(Clone)]
pub struct AppState {
    pub config: Config,
    pub bot: Bot,
    pub db: db::Db,
    pub cache: cache::Cache,
    pub http: Client,
    pub solana: solana::rpc::RpcPool,
    pub trade_semaphore: Arc<Semaphore>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let config = Config::from_env()?;
    config.validate()?;

    let bot = Bot::new(config.teloxide_token.clone());
    bot.set_webhook(Url::parse(&config.webhook_url).context("WEBHOOK_URL must be a valid URL")?)
        .await
        .context("failed to register Telegram webhook")?;

    let db = db::connect(&config.database_url).await?;
    sqlx::migrate!("./migrations").run(&db.pool).await?;

    let cache = cache::Cache::connect(&config.redis_url).await?;
    let http = Client::builder()
        .user_agent("trojan-sol-bot-final/1.0")
        .pool_max_idle_per_host(512)
        .tcp_keepalive(std::time::Duration::from_secs(30))
        .timeout(std::time::Duration::from_secs(12))
        .build()?;
    let solana = solana::rpc::RpcPool::new(config.rpc_urls());
    let trade_semaphore = Arc::new(Semaphore::new(config.max_parallel_trades));

    let app = Arc::new(AppState { config, bot, db, cache, http, solana, trade_semaphore });
    workers::spawn_all(app.clone());

    let router = Router::new()
        .route("/health", get(health))
        .route("/webhook", post(webhook))
        .layer(TraceLayer::new_for_http())
        .with_state(app.clone());

    let addr: SocketAddr = app.config.webhook_addr.parse().context("WEBHOOK_ADDR must be host:port")?;
    info!(%addr, live_trading = app.config.live_trading, max_parallel_trades = app.config.max_parallel_trades, "starting webhook server");
    axum::Server::bind(&addr).serve(router.into_make_service()).await?;
    Ok(())
}

async fn health() -> impl IntoResponse { (StatusCode::OK, "ok") }

async fn webhook(AxumState(app): AxumState<Arc<AppState>>, Json(update): Json<Update>) -> StatusCode {
    if let Err(err) = handlers::dispatch_update(app, update).await {
        error!(error = ?err, "update handler failed");
    }
    StatusCode::OK
}
