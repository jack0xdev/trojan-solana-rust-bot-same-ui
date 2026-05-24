use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let items = app.db.list_snipers(telegram_id).await?;
    let mut text = String::from("Sniper\n\nAuto Sniper listens to Pump.fun new-token feed. Migration Sniper listens to migration feed.\n\n");
    if items.is_empty() { text.push_str("No sniper configs yet. Tap Auto Sniper or Migration Sniper to create/toggle."); }
    else { for s in &items { text.push_str(&format!("{} {} | {:.4} SOL | slippage {} bps\n", if s.is_active.unwrap_or(true) { "🟢" } else { "🔴" }, s.sniper_type, s.buy_amount_sol, s.slippage_bps.unwrap_or(1500))); } }
    app.bot.send_message(chat_id, text).reply_markup(keyboards::sniper(&items)).await?;
    Ok(())
}

pub async fn toggle_type(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, sniper_type: &str) -> anyhow::Result<()> {
    let Some(w) = app.db.active_wallet(telegram_id).await? else { app.bot.send_message(chat_id, "No active wallet.").await?; return Ok(()); };
    let s = app.db.get_settings(telegram_id).await?;
    let id = app.db.upsert_sniper(telegram_id, &w.sol_address, sniper_type, app.config.default_buy_sol, (s.slippage_buy.unwrap_or(15.0) * 100.0) as i32).await?;
    app.bot.send_message(chat_id, format!("✅ Sniper {sniper_type} toggled/created\nID: {id}\nAmount: {:.4} SOL", app.config.default_buy_sol)).await?;
    show(app, chat_id, telegram_id).await
}
