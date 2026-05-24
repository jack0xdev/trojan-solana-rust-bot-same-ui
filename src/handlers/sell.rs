use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::{jupiter, token}, utils::format::{money, short_addr}, AppState};

pub async fn show_empty(app: Arc<AppState>, chat_id: ChatId) -> anyhow::Result<()> {
    app.bot.send_message(chat_id, "Sell

Send a token mint from your positions/watchlist to open the Trojan-style sell panel, or open Positions and choose Sell 25% / 50% / 100%.").await?;
    Ok(())
}

pub async fn show_token(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str) -> anyhow::Result<()> { show_token_pct(app, chat_id, telegram_id, mint, 100).await }

pub async fn show_token_pct(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, pct: u16) -> anyhow::Result<()> {
    let settings = app.db.get_settings(telegram_id).await?;
    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();
    let balance = if let Some(w) = app.db.active_wallet(telegram_id).await? { token::fetch_token_balance(&app.http, &app.config, &w.sol_address, mint).await.unwrap_or_default() } else { Default::default() };
    let pos = app.db.open_position_for_token(telegram_id, mint).await?;
    let pnl = pos.as_ref().map(|p| if p.buy_price_usd > 0.0 { (info.price_usd - p.buy_price_usd) / p.buy_price_usd * 100.0 } else { 0.0 }).unwrap_or(0.0);
    let symbol = if info.symbol.is_empty() { "TOKEN" } else { &info.symbol };
    let pnl_sol = pos.as_ref().map(|p| p.sol_spent * pnl / 100.0).unwrap_or(0.0);
    let text = format!(
        "Sell ${}\n\
<code>{}</code>\n\
Balance: {:.6} tokens ({})\n\
Price: ${:.8} — MC: {}\n\
PnL: {:+.2}% ({:+.6} SOL)\n\n\
Selected: {}%",
        symbol,
        short_addr(mint),
        balance.ui_amount,
        money(balance.ui_amount * info.price_usd),
        info.price_usd,
        money(info.market_cap),
        pnl,
        pnl_sol,
        pct,
    );
    app.bot.send_message(chat_id, text).parse_mode(teloxide::types::ParseMode::Html).reply_markup(keyboards::sell_screen(mint, pct, settings.slippage_sell.unwrap_or(15.0))).await?;
    Ok(())
}

pub async fn prepare_execute(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, pct: u16, slippage_bps: u16) -> anyhow::Result<()> {
    if pct == 0 || pct > 100 { anyhow::bail!("sell percent must be 1-100"); }
    let settings = app.db.get_settings(telegram_id).await?;
    if settings.confirm_trades || settings.sell_protection {
        app.bot.send_message(chat_id, format!("Confirm sell\nToken: {mint}\nPercent: {pct}%\nSlippage: {:.2}%", slippage_bps as f64 / 100.0)).reply_markup(keyboards::confirm_sell(mint, pct, slippage_bps)).await?;
    } else { execute(app, chat_id, telegram_id, mint, pct, slippage_bps).await?; }
    Ok(())
}

pub async fn execute(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, pct: u16, slippage_bps: u16) -> anyhow::Result<()> {
    let _permit = app.trade_semaphore.clone().acquire_owned().await?;
    let Some(w) = app.db.active_wallet(telegram_id).await? else { app.bot.send_message(chat_id, "No active wallet.").await?; return Ok(()); };
    let settings = app.db.get_settings(telegram_id).await?;
    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();
    let bal = token::fetch_token_balance(&app.http, &app.config, &w.sol_address, mint).await?;
    let raw_sell = ((bal.raw_amount as f64) * (pct as f64 / 100.0)).floor() as u64;
    if raw_sell == 0 { app.bot.send_message(chat_id, "No token balance to sell.").await?; return Ok(()); }

    if !app.config.live_trading {
        app.bot.send_message(chat_id, format!("🧪 Dry-run SELL ready\nToken: {mint}\nPercent: {pct}%\nRaw amount: {raw_sell}\nWallet: {}\nSet LIVE_TRADING=true to broadcast.", w.sol_address)).await?;
        return Ok(());
    }

    let key = app.config.encryption_key()?;
    let kp = crate::solana::wallet::decrypt_keypair(&key, &w.encrypted_privkey)?;
    let quote = jupiter::quote_sell(&app.http, &app.config, mint, raw_sell, slippage_bps).await?;
    let gas = jupiter::gas_lamports(&settings.gas_mode, settings.custom_gas_lamports);
    let tx = jupiter::swap_tx(&app.http, &app.config, &quote, &w.sol_address, gas).await?;
    let sig = jupiter::sign_and_submit(&app.http, &app.config, &app.solana, tx, &kp, settings.mev_protect_sells, settings.bolt_enabled).await?;
    let sold_tokens = jupiter::raw_to_ui(raw_sell, bal.decimals);
    let sol_received = quote.out_amount_raw() as f64 / 1_000_000_000.0;
    app.db.record_sell_position(telegram_id, mint, sold_tokens, info.price_usd, sol_received).await?;
    app.bot.send_message(chat_id, format!("✅ Sell submitted\nToken: ${}\nSold: {:.6} ({pct}%)\nEst SOL: {:.6}\nSignature: {sig}", info.symbol, sold_tokens, sol_received)).await?;
    Ok(())
}
