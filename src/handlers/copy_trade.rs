use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::wallet::validate_pubkey, state::State, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let items = app.db.list_copy_trades(telegram_id).await?;
    let active = app.db.active_wallet(telegram_id).await?;
    let mut text = format!("Copy Trade\nWallet: {} — W1 ✏️\n🟢 = active | 🔴 = paused\n\n", active.map(|w| w.sol_address).unwrap_or_else(|| "No active wallet".into()));
    if items.is_empty() { text.push_str("No watched wallets."); }
    else { for c in &items { text.push_str(&format!("{} {} | max {:.4} SOL\n", if c.is_active.unwrap_or(true) { "🟢" } else { "🔴" }, c.target_wallet, c.max_sol_per_trade)); } }
    app.bot.send_message(chat_id, text).reply_markup(keyboards::copy_trade(&items)).await?;
    Ok(())
}

pub async fn new_flow(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    app.cache.set_state(telegram_id, &State::AwaitingCopyWalletAddress).await?;
    app.bot.send_message(chat_id, "Send a wallet address to track.").await?;
    Ok(())
}

pub async fn receive_wallet(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, text: &str) -> anyhow::Result<()> {
    if !validate_pubkey(text) { anyhow::bail!("invalid wallet address"); }
    app.cache.set_state(telegram_id, &State::AwaitingCopyMaxSol { target: text.to_string() }).await?;
    app.bot.send_message(chat_id, "Max SOL per copied buy? Example: 0.1").await?;
    Ok(())
}

pub async fn receive_max_sol(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, target: &str, text: &str) -> anyhow::Result<()> {
    let max_sol: f64 = text.parse()?;
    let Some(w) = app.db.active_wallet(telegram_id).await? else { app.bot.send_message(chat_id, "No active wallet.").await?; return Ok(()); };
    let id = app.db.create_copy_trade(telegram_id, &w.sol_address, target, max_sol).await?;
    app.cache.clear_state(telegram_id).await?;
    app.bot.send_message(chat_id, format!("✅ Copy trade added\nID: {id}\nTarget: {target}\nMax per buy: {max_sol} SOL")).await?;
    show(app, chat_id, telegram_id).await
}

pub async fn toggle(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, id: &str) -> anyhow::Result<()> {
    let id = uuid::Uuid::parse_str(id)?;
    sqlx::query("UPDATE copy_trades SET is_active=NOT COALESCE(is_active,true), enabled=NOT COALESCE(enabled,true) WHERE id=$1 AND telegram_id=$2")
        .bind(id)
        .bind(telegram_id)
        .execute(&app.db.pool)
        .await?;
    app.bot.send_message(chat_id, "✅ Copy trade status updated.").await?;
    show(app, chat_id, telegram_id).await
}

pub async fn delete(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, id: &str) -> anyhow::Result<()> {
    let id = uuid::Uuid::parse_str(id)?;
    sqlx::query("DELETE FROM copy_trades WHERE id=$1 AND telegram_id=$2")
        .bind(id)
        .bind(telegram_id)
        .execute(&app.db.pool)
        .await?;
    app.bot.send_message(chat_id, "🗑️ Copy trade deleted.").await?;
    show(app, chat_id, telegram_id).await
}

pub async fn resume_all(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    sqlx::query("UPDATE copy_trades SET is_active=true, enabled=true WHERE telegram_id=$1")
        .bind(telegram_id)
        .execute(&app.db.pool)
        .await?;
    app.bot.send_message(chat_id, "▶️ All copy trades resumed.").await?;
    show(app, chat_id, telegram_id).await
}
