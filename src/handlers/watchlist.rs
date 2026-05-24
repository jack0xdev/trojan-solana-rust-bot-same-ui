use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::token, state::State, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let items = app.db.list_watchlist(telegram_id).await?;
    let mut text = String::from("⭐ Watchlist\n\n");
    if items.is_empty() { text.push_str("No tokens in watchlist yet."); }
    else {
        for item in &items {
            let info = token::cached_token_info(&app, &item.token_mint).await.unwrap_or_default();
            text.push_str(&format!("⭐ ${} — ({})\nPrice: ${:.8} — MC: ${:.2}\nLIQ: ${:.2} — V24: ${:.2}\n{}\n\n", item.token_symbol.clone().unwrap_or_else(|| info.symbol.clone()), item.token_name.clone().unwrap_or_else(|| info.name.clone()), info.price_usd, info.market_cap, info.liquidity_usd, info.volume_24h, item.token_mint));
        }
    }
    app.bot.send_message(chat_id, text).reply_markup(keyboards::watchlist(&items)).await?;
    Ok(())
}

pub async fn add_flow(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    app.cache.set_state(telegram_id, &State::AwaitingWatchlistToken).await?;
    app.bot.send_message(chat_id, "Send token mint to add to watchlist.").await?;
    Ok(())
}

pub async fn receive_token(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str) -> anyhow::Result<()> {
    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();
    app.db.add_watchlist(telegram_id, mint, &info.symbol, &info.name).await?;
    app.cache.clear_state(telegram_id).await?;
    app.bot.send_message(chat_id, format!("✅ Added ${} to watchlist", info.symbol)).await?;
    show(app, chat_id, telegram_id).await
}

pub async fn delete(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str) -> anyhow::Result<()> {
    app.db.delete_watchlist(telegram_id, mint).await?;
    app.bot.send_message(chat_id, "Deleted from watchlist.").await?;
    show(app, chat_id, telegram_id).await
}
