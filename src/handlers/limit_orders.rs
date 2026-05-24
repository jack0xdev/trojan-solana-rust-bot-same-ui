use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::token, state::State, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let orders = app.db.list_limit_orders(telegram_id).await?;
    let mut text = String::from("📋 Limit Orders\n\n");
    if orders.is_empty() { text.push_str("No active limit orders."); }
    else {
        for o in &orders { text.push_str(&format!("{} ${} @ ${:.8} | {:.4} SOL\nID: {}\n\n", o.order_type.to_uppercase(), o.token_symbol.clone().unwrap_or_else(|| "TOKEN".into()), o.trigger_price_usd, o.amount_sol.unwrap_or(0.0), o.id)); }
    }
    app.bot.send_message(chat_id, text).reply_markup(keyboards::limit_orders(&orders)).await?;
    Ok(())
}

pub async fn create_flow(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str) -> anyhow::Result<()> {
    let s = app.db.get_settings(telegram_id).await?;
    let sol_amount = app.config.default_buy_sol;
    let slippage = s.slippage_buy.unwrap_or(15.0);
    app.cache.set_state(telegram_id, &State::AwaitingLimitPrice { token_mint: mint.to_string(), sol_amount }).await?;
    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();
    let text = format!(
        "Buy ${} ({}) — Limit Order\n<code>{}</code>\nTrigger Price: $- | Expiry: 1.00d\nAmount: {:.4} SOL | Slippage: {:.0}%\n\nTap ✏️ Price or send trigger buy price in USD. Example: 0.00123",
        if info.symbol.is_empty() { "TOKEN" } else { &info.symbol },
        if info.name.is_empty() { "Unknown" } else { &info.name },
        mint,
        sol_amount,
        slippage,
    );
    app.bot
        .send_message(chat_id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .reply_markup(keyboards::limit_create_screen(mint, sol_amount, slippage))
        .await?;
    Ok(())
}

pub async fn receive_price(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, sol_amount: f64, text: &str) -> anyhow::Result<()> {
    let price: f64 = text.parse()?;
    if price <= 0.0 { anyhow::bail!("price must be positive"); }
    app.cache.set_state(telegram_id, &State::AwaitingLimitExpiry { token_mint: mint.to_string(), sol_amount, price }).await?;
    app.bot.send_message(chat_id, "Enter expiry: 1h, 6h, 1d, 7d, or never").await?;
    Ok(())
}

pub async fn receive_expiry(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, sol_amount: f64, price: f64, text: &str) -> anyhow::Result<()> {
    let Some(w) = app.db.active_wallet(telegram_id).await? else { app.bot.send_message(chat_id, "No active wallet.").await?; return Ok(()); };
    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();
    let hours = parse_duration_hours(text);
    let s = app.db.get_settings(telegram_id).await?;
    let id = app.db.create_limit_buy(telegram_id, &w.sol_address, mint, &info.symbol, price, sol_amount, (s.slippage_buy.unwrap_or(15.0)*100.0) as i32, hours).await?;
    app.cache.clear_state(telegram_id).await?;
    app.bot.send_message(chat_id, format!("✅ Limit order created\nID: {id}\nBuy ${} with {:.4} SOL when price ≤ ${:.8}", info.symbol, sol_amount, price)).await?;
    show(app, chat_id, telegram_id).await
}

fn parse_duration_hours(s: &str) -> Option<i64> {
    let s = s.trim().to_lowercase();
    if s == "never" || s == "none" { return None; }
    let (num, unit) = s.split_at(s.len().saturating_sub(1));
    let n: i64 = num.parse().ok()?;
    match unit { "h" => Some(n), "d" => Some(n * 24), _ => Some(n) }
}

pub async fn cancel(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, id: &str) -> anyhow::Result<()> {
    let id = uuid::Uuid::parse_str(id)?;
    app.db.cancel_limit_order(telegram_id, id).await?;
    app.bot.send_message(chat_id, "✅ Limit order cancelled.").await?;
    show(app, chat_id, telegram_id).await
}
