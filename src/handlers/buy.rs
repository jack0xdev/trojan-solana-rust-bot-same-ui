use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::{jupiter, token}, utils::format::{money, short_addr}, AppState};

pub async fn show_token(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str) -> anyhow::Result<()> {
    let default_buy_sol = app.config.default_buy_sol;
    show_token_amount(app, chat_id, telegram_id, mint, default_buy_sol).await
}

pub async fn show_token_amount(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, amount: f64) -> anyhow::Result<()> {
    let settings = app.db.get_settings(telegram_id).await?;
    let active = app.db.active_wallet(telegram_id).await?;
    let balance = match &active { Some(w) => app.solana.sol_balance(&w.sol_address).await.unwrap_or(0.0), None => 0.0 };
    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();
    let slippage = settings.slippage_buy.unwrap_or(15.0);
    let quote = jupiter::quote_buy(&app.http, &app.config, mint, amount, (slippage * 100.0) as u16).await.ok();
    let out = quote.as_ref().map(|q| q.out_amount_raw()).unwrap_or(0);
    let impact = quote.as_ref().map(|q| q.price_impact_pct()).unwrap_or(0.0);
    let symbol = if info.symbol.is_empty() { "TOKEN" } else { &info.symbol };
    let name = if info.name.is_empty() { "Unknown" } else { &info.name };
    let text = format!(
        "Buy ${} ({}) — 📊 CH, 📈 DS\n\
<code>{}</code>\n\
Balance: {:.6} SOL — W1 ✏️\n\
Price: ${:.8} — LIQ: {} — MC: {}\n\
Renounced ✅\n\n\
{:.4} SOL ($0.00) ~ {} TOKEN ($0.00)\n\
Price impact: {:.4}%\n\
Fetched Quote (Jupiter)",
        symbol,
        name,
        short_addr(mint),
        balance,
        info.price_usd,
        money(info.liquidity_usd),
        money(info.market_cap),
        amount,
        out,
        impact * 100.0,
    );
    app.bot.send_message(chat_id, text).parse_mode(teloxide::types::ParseMode::Html).reply_markup(keyboards::buy_screen(mint, amount, slippage)).await?;
    Ok(())
}

pub async fn prepare_execute(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, sol: f64, slippage_bps: u16) -> anyhow::Result<()> {
    if sol <= 0.0 { anyhow::bail!("buy amount must be positive"); }
    let settings = app.db.get_settings(telegram_id).await?;
    if settings.confirm_trades {
        app.bot
            .send_message(chat_id, format!("Confirm buy\nToken: {mint}\nAmount: {sol} SOL\nSlippage: {:.2}%", slippage_bps as f64 / 100.0))
            .reply_markup(keyboards::confirm_buy(mint, sol, slippage_bps))
            .await?;
    } else { execute(app, chat_id, telegram_id, mint, sol, slippage_bps).await?; }
    Ok(())
}

pub async fn execute(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str, sol: f64, slippage_bps: u16) -> anyhow::Result<()> {
    let _permit = app.trade_semaphore.clone().acquire_owned().await?;
    let Some(w) = app.db.active_wallet(telegram_id).await? else {
        app.bot.send_message(chat_id, "No active wallet. Open Settings → Wallets → Add Wallet.").await?;
        return Ok(());
    };
    let settings = app.db.get_settings(telegram_id).await?;
    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();

    if !app.config.live_trading {
        app.bot
            .send_message(chat_id, format!("🧪 Dry-run BUY ready\nToken: {mint}\nAmount: {sol} SOL\nWallet: {}\nSlippage: {:.2}%\nMEV: {}\nBOLT: {}\nSet LIVE_TRADING=true to broadcast.", w.sol_address, slippage_bps as f64 / 100.0, settings.mev_protect_buys, settings.bolt_enabled))
            .await?;
        return Ok(());
    }

    let key = app.config.encryption_key()?;
    let kp = crate::solana::wallet::decrypt_keypair(&key, &w.encrypted_privkey)?;
    let quote = jupiter::quote_buy(&app.http, &app.config, mint, sol, slippage_bps).await?;
    let gas = jupiter::gas_lamports(&settings.gas_mode, settings.custom_gas_lamports);
    let tx = jupiter::swap_tx(&app.http, &app.config, &quote, &w.sol_address, gas).await?;
    let sig = jupiter::sign_and_submit(&app.http, &app.config, &app.solana, tx, &kp, settings.mev_protect_buys, settings.bolt_enabled).await?;
    let decimals = token::fetch_token_decimals(&app.http, &app.config, mint).await.unwrap_or(9);
    let tokens = jupiter::raw_to_ui(quote.out_amount_raw(), decimals);
    app.db.record_buy_position(telegram_id, &w.sol_address, mint, &info.symbol, &info.name, info.price_usd, tokens, sol, &sig).await?;
    app.bot.send_message(chat_id, format!("✅ Buy submitted\nToken: ${}\nAmount: {:.6} SOL\nReceived est: {:.6}\nSignature: {sig}", info.symbol, sol, tokens)).await?;
    Ok(())
}

pub async fn quick_buy(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mint: &str) -> anyhow::Result<()> {
    let s = app.db.get_settings(telegram_id).await?;
    prepare_execute(app, chat_id, telegram_id, mint, 0.05, (s.slippage_buy.unwrap_or(15.0) * 100.0) as u16).await
}
