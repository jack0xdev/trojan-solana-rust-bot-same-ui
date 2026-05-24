use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::token, state::State, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let orders = app.db.list_dca_orders(telegram_id).await?;
    let mut text = String::from("🔄 DCA Orders\n\n");
    if orders.is_empty() { text.push_str("No active DCA orders."); }
    else {
        for o in &orders { text.push_str(&format!("${} | {:.4} SOL every {}s | executions: {}/{}\nID: {}\n\n", o.token_symbol.clone().unwrap_or_else(|| "TOKEN".into()), o.amount_per_interval_sol, o.interval_seconds, o.total_executions.unwrap_or(0), o.max_executions.map(|v| v.to_string()).unwrap_or_else(|| "∞".into()), o.id)); }
    }
    app.bot.send_message(chat_id, text).reply_markup(keyboards::dca_orders(&orders)).await?;
    Ok(())
}

pub async fn create_flow(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str) -> anyhow::Result<()> {
    let s = app.db.get_settings(telegram_id).await?;
    let sol_amount = app.config.default_buy_sol;
    let slippage = s.slippage_buy.unwrap_or(15.0);
    app.cache.set_state(telegram_id, &State::AwaitingDcaInterval { token_mint: mint.to_string(), sol_amount }).await?;
    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();
    let text = format!(
        "Buy ${} ({}) — DCA\n<code>{}</code>\nInterval: 30.00m | Duration: - | Min: $- | Max: $-\nAmount: {:.4} SOL | Slippage: {:.0}%\n\nTap ✏️ Interval or send interval: 30s, 5m, 1h, 1d",
        if info.symbol.is_empty() { "TOKEN" } else { &info.symbol },
        if info.name.is_empty() { "Unknown" } else { &info.name },
        mint,
        sol_amount,
        slippage,
    );
    app.bot
        .send_message(chat_id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .reply_markup(keyboards::dca_create_screen(mint, sol_amount, slippage))
        .await?;
    Ok(())
}

pub async fn receive_interval(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, sol_amount: f64, text: &str) -> anyhow::Result<()> {
    let interval = parse_duration_seconds(text).unwrap_or(1800);
    if interval < 10 { anyhow::bail!("interval too low"); }
    app.cache.set_state(telegram_id, &State::AwaitingDcaDuration { token_mint: mint.to_string(), sol_amount, interval: interval as u64 }).await?;
    app.bot.send_message(chat_id, "Enter number of executions, or 0 for unlimited. Example: 10").await?;
    Ok(())
}

pub async fn receive_duration(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, sol_amount: f64, interval: u64, text: &str) -> anyhow::Result<()> {
    let Some(w) = app.db.active_wallet(telegram_id).await? else { app.bot.send_message(chat_id, "No active wallet.").await?; return Ok(()); };
    let max_exec: i32 = text.parse().unwrap_or(0);
    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();
    let settings = app.db.get_settings(telegram_id).await?;
    let slippage_bps = (settings.slippage_buy.unwrap_or(15.0) * 100.0) as i32;
    let id = app.db.create_dca(telegram_id, &w.sol_address, mint, &info.symbol, sol_amount, interval as i32, if max_exec > 0 { Some(max_exec) } else { None }, slippage_bps).await?;
    app.cache.clear_state(telegram_id).await?;
    app.bot.send_message(chat_id, format!("✅ DCA order created\nID: {id}\nBuy ${} {:.4} SOL every {}s", info.symbol, sol_amount, interval)).await?;
    show(app, chat_id, telegram_id).await
}

fn parse_duration_seconds(s: &str) -> Option<i64> {
    let s = s.trim().to_lowercase();
    let (num, unit) = s.split_at(s.len().saturating_sub(1));
    let n: i64 = num.parse().ok()?;
    match unit { "s" => Some(n), "m" => Some(n * 60), "h" => Some(n * 3600), "d" => Some(n * 86400), _ => Some(n) }
}

pub async fn cancel(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, id: &str) -> anyhow::Result<()> {
    let id = uuid::Uuid::parse_str(id)?;
    app.db.cancel_dca_order(telegram_id, id).await?;
    app.bot.send_message(chat_id, "✅ DCA order cancelled.").await?;
    show(app, chat_id, telegram_id).await
}
