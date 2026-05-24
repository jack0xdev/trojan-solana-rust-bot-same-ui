use teloxide::prelude::*;
use thiserror::Error;
use tracing::error;

#[derive(Debug, Error)]
pub enum BotError {
    #[error("configuration error: {0}")]
    Config(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("redis error: {0}")]
    Redis(#[from] redis::RedisError),
    #[error("telegram error: {0}")]
    Telegram(#[from] teloxide::RequestError),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("solana rpc error: {0}")]
    SolanaRpc(String),
    #[error("wallet error: {0}")]
    Wallet(String),
    #[error("encryption error: {0}")]
    Encryption(String),
    #[error("unauthorized")]
    Unauthorized,
    #[error("validation error: {0}")]
    Validation(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub type BotResult<T> = Result<T, BotError>;

pub async fn notify_friendly(bot: &Bot, chat_id: ChatId, err: anyhow::Error) {
    error!(error = ?err, "user-facing operation failed");
    let _ = bot
        .send_message(
            chat_id,
            "❌ Something went wrong: request could not be completed.\nPlease try again or contact support.",
        )
        .await;
}
