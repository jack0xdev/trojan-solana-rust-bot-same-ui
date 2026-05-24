use std::sync::Arc;

use teloxide::{prelude::*, types::CallbackQuery};

use crate::{error, handlers::{buy, copy_trade, dca_orders, limit_orders, positions, rewards, sell, settings, sniper, start, trenches, wallets, watchlist, withdraw}, state::State, AppState};

pub async fn handle(app: Arc<AppState>, q: CallbackQuery) -> anyhow::Result<()> {
    let telegram_id = q.from.id.0 as i64;
    let chat_id = q.message.as_ref().map(|m| m.chat.id).unwrap_or(ChatId(telegram_id));
    if let Err(err) = app.bot.answer_callback_query(q.id.clone()).await { tracing::warn!(error = ?err, "answer callback failed"); }
    let data = q.data.unwrap_or_default();
    let result = route(app.clone(), chat_id, telegram_id, &data).await;
    if let Err(err) = result { error::notify_friendly(&app.bot, chat_id, err).await; }
    Ok(())
}

async fn route(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, data: &str) -> anyhow::Result<()> {
    let parts: Vec<&str> = data.split(':').collect();
    match parts.as_slice() {
        ["main", "menu"] | ["main", "refresh"] | ["back", "main"] => start::text_main(app, chat_id, telegram_id).await,
        ["buy", "open"] => {
            app.cache.set_state(telegram_id, &State::AwaitingBuyToken).await?;
            app.bot.send_message(chat_id, "Enter a token symbol or address to buy").await?;
            Ok(())
        },
        ["buy", "token", mint] => buy::show_token(app, chat_id, telegram_id, mint).await,
        ["buy", "amount", "custom", mint] => {
            app.cache.set_state(telegram_id, &State::AwaitingBuyAmountCustom { token_mint: (*mint).to_string(), mode: "swap".into() }).await?;
            app.bot.send_message(chat_id, "Enter custom SOL amount.").await?;
            Ok(())
        },
        ["buy", "amount", mint, amount] => {
            let default_buy_sol = app.config.default_buy_sol;
            let amount = amount.parse::<f64>().unwrap_or(default_buy_sol);
            buy::show_token_amount(app, chat_id, telegram_id, mint, amount).await
        },
        ["buy", "slippage", "custom", mint, amount] => {
            app.cache.set_state(telegram_id, &State::AwaitingBuySlippageCustom { token_mint: (*mint).to_string(), sol_amount: amount.parse().unwrap_or(app.config.default_buy_sol) }).await?;
            app.bot.send_message(chat_id, "Enter buy slippage percent, for example 12").await?;
            Ok(())
        },
        ["buy", "slippage", bps, mint, amount] => {
            let default_buy_sol = app.config.default_buy_sol;
            app.db.set_slippage(telegram_id, "buy", bps.parse::<f64>().unwrap_or(1500.0) / 100.0).await?;
            let amount = amount.parse::<f64>().unwrap_or(default_buy_sol);
            buy::show_token_amount(app, chat_id, telegram_id, mint, amount).await
        },
        ["buy", "mode", "swap"] => Ok(()),
        ["buy", "execute", mint, amount, slippage] => buy::prepare_execute(app, chat_id, telegram_id, mint, amount.parse::<f64>().unwrap_or(0.0), slippage.parse::<u16>().unwrap_or(1500)).await,
        ["buy", "confirm", mint, amount, slippage] => buy::execute(app, chat_id, telegram_id, mint, amount.parse::<f64>().unwrap_or(0.0), slippage.parse::<u16>().unwrap_or(1500)).await,
        ["back", "buy", mint] => buy::show_token(app, chat_id, telegram_id, mint).await,
        ["sell", "open"] => sell::show_empty(app, chat_id).await,
        ["sell", "open", mint] => sell::show_token(app, chat_id, telegram_id, mint).await,
        ["sell", "pct", pct, mint] => sell::show_token_pct(app, chat_id, telegram_id, mint, pct.parse::<u16>().unwrap_or(100)).await,
        ["sell", "execute", mint, pct, slippage] => sell::prepare_execute(app, chat_id, telegram_id, mint, pct.parse::<u16>().unwrap_or(100), slippage.parse::<u16>().unwrap_or(1500)).await,
        ["sell", "confirm", mint, pct, slippage] => sell::execute(app, chat_id, telegram_id, mint, pct.parse::<u16>().unwrap_or(100), slippage.parse::<u16>().unwrap_or(1500)).await,
        ["sell", "slippage", "custom", mint, pct] => {
            app.cache.set_state(telegram_id, &State::AwaitingCustomSlippage { side: "sell".into() }).await?;
            app.bot.send_message(chat_id, format!("Enter sell slippage percent for {mint} / {pct}% sell")).await?;
            Ok(())
        },
        ["sell", "slippage", bps, mint, pct] => {
            app.db.set_slippage(telegram_id, "sell", bps.parse::<f64>().unwrap_or(1500.0) / 100.0).await?;
            sell::show_token_pct(app, chat_id, telegram_id, mint, pct.parse::<u16>().unwrap_or(100)).await
        },
        ["settings", "open"] | ["back", "settings"] => settings::show(app, chat_id, telegram_id).await,
        ["settings", "toggle", field] => settings::toggle(app, chat_id, telegram_id, field).await,
        ["settings", "gas", "custom"] => {
            app.cache.set_state(telegram_id, &State::AwaitingCustomFee).await?;
            app.bot.send_message(chat_id, "Enter custom priority fee in lamports.").await?;
            Ok(())
        },
        ["settings", "gas", mode] => settings::gas(app, chat_id, telegram_id, mode).await,
        ["settings", "mode", mode] => settings::mode(app, chat_id, telegram_id, mode).await,
        ["settings", "buysettings"] => settings::buy_settings(app, chat_id, telegram_id).await,
        ["settings", "sellsettings"] => settings::sell_settings(app, chat_id, telegram_id).await,
        ["settings", "lang"] => settings::language(app, chat_id).await,
        ["settings", "referrer"] => {
            app.cache.set_state(telegram_id, &State::AwaitingReferralCodeSet).await?;
            app.bot.send_message(chat_id, "Enter your referrer code, or type cancel.").await?;
            Ok(())
        },
        ["settings", "wallets"] => wallets::show(app, chat_id, telegram_id).await,
        ["wallets", "add"] => wallets::add(app, chat_id, telegram_id).await,
        ["wallets", "select", index] => wallets::request_select(app, chat_id, telegram_id, index.parse::<i16>().unwrap_or(0)).await,
        ["wallets", "export", index] => wallets::request_export(app, chat_id, telegram_id, index.parse::<i16>().unwrap_or(0)).await,
        ["wallets", "delete", index] => wallets::request_delete(app, chat_id, telegram_id, index.parse::<i16>().unwrap_or(0)).await,
        ["security", "open"] => settings::security(app, chat_id, telegram_id).await,
        ["security", "create"] => {
            app.cache.set_state(telegram_id, &State::AwaitingSapCreate).await?;
            app.bot.send_message(chat_id, "🔐 Enter your new Secure Action Password (SAP):").await?;
            Ok(())
        },
        ["security", "delete"] => settings::clear_sap(app, chat_id, telegram_id).await,
        ["security", "edithint"] => {
            app.cache.set_state(telegram_id, &State::AwaitingSapHintEdit).await?;
            app.bot.send_message(chat_id, "✏️ Enter new SAP hint:").await?;
            Ok(())
        },
        ["pos", "open"] => positions::show(app, chat_id, telegram_id).await,
        ["pos", "sell", mint, pct] => sell::show_token_pct(app, chat_id, telegram_id, mint, pct.parse::<u16>().unwrap_or(100)).await,
        ["pos", "setsl", mint] => {
            app.bot.send_message(chat_id, format!("TP/SL setup prepared for {mint}. Send target profit and stop loss values, for example: 100,20")).await?;
            Ok(())
        },
        ["limit", "list"] => limit_orders::show(app, chat_id, telegram_id).await,
        ["limit", "create", mint] => limit_orders::create_flow(app, chat_id, telegram_id, mint).await,
        ["limit", "cancel", id] => limit_orders::cancel(app, chat_id, telegram_id, id).await,
        ["limit", "price", "set"] => { app.bot.send_message(chat_id, "Send trigger price in USD, for example 0.00123").await?; Ok(()) },
        ["limit", "schedule", "set"] => { app.bot.send_message(chat_id, "Send expiry: 1h, 6h, 1d, 7d, or never").await?; Ok(()) },
        ["limit", "event", "set"] => { app.bot.send_message(chat_id, "Event-based limit orders are prepared; use price trigger for this build.").await?; Ok(()) },
        ["dca", "list"] => dca_orders::show(app, chat_id, telegram_id).await,
        ["dca", "create", mint] => dca_orders::create_flow(app, chat_id, telegram_id, mint).await,
        ["dca", "cancel", id] => dca_orders::cancel(app, chat_id, telegram_id, id).await,
        ["dca", "interval", "set"] => { app.bot.send_message(chat_id, "Send interval: 30s, 5m, 1h, or 1d").await?; Ok(()) },
        ["dca", "duration", "set"] => { app.bot.send_message(chat_id, "Send number of executions, or 0 for unlimited.").await?; Ok(()) },
        ["dca", "min", "set"] => { app.bot.send_message(chat_id, "Min price filter is prepared; send it during DCA creation flow.").await?; Ok(()) },
        ["dca", "max", "set"] => { app.bot.send_message(chat_id, "Max price filter is prepared; send it during DCA creation flow.").await?; Ok(()) },
        ["copy", "list"] => copy_trade::show(app, chat_id, telegram_id).await,
        ["copy", "new"] => copy_trade::new_flow(app, chat_id, telegram_id).await,
        ["copy", "toggle", id] => copy_trade::toggle(app, chat_id, telegram_id, id).await,
        ["copy", "delete", id] => copy_trade::delete(app, chat_id, telegram_id, id).await,
        ["copy", "resumeall"] => copy_trade::resume_all(app, chat_id, telegram_id).await,
        ["sniper", "menu"] => sniper::show(app, chat_id, telegram_id).await,
        ["sniper", "auto"] => sniper::toggle_type(app, chat_id, telegram_id, "auto").await,
        ["sniper", "migration"] => sniper::toggle_type(app, chat_id, telegram_id, "migration").await,
        ["trenches", "open"] | ["trenches", "refresh"] => trenches::show(app, chat_id).await,
        ["trenches", "buy", mint] => buy::quick_buy(app, chat_id, telegram_id, mint).await,
        ["trenches", "filter", _mode] => trenches::show(app, chat_id).await,
        ["watch", "list"] | ["watch", "refresh"] => watchlist::show(app, chat_id, telegram_id).await,
        ["watch", "add"] => watchlist::add_flow(app, chat_id, telegram_id).await,
        ["watch", "buy", mint] => buy::quick_buy(app, chat_id, telegram_id, mint).await,
        ["watch", "chart", mint] | ["trenches", "chart", mint] => {
            app.bot.send_message(chat_id, format!("Chart: https://dexscreener.com/solana/{mint}")).await?;
            Ok(())
        },
        ["watch", "delete", mint] => watchlist::delete(app, chat_id, telegram_id, mint).await,
        ["rewards", "open"] => rewards::show(app, chat_id, telegram_id).await,
        ["rewards", "close"] => start::text_main(app, chat_id, telegram_id).await,
        ["rewards", "updatelink"] => {
            app.cache.set_state(telegram_id, &State::AwaitingReferralCodeUpdate).await?;
            app.bot.send_message(chat_id, "Send the new custom referral code you want to use.").await?;
            Ok(())
        },
        ["withdraw", "menu"] => withdraw::show(app, chat_id, telegram_id).await,
        ["withdraw", "sol"] => withdraw::start_sol(app, chat_id, telegram_id).await,
        ["noop"] => Ok(()),
        ["help", "open"] => {
            app.bot.send_message(chat_id, "Help: /start, /buy, paste token mint, use Settings for trading options. Never share your SAP or private keys.").await?;
            Ok(())
        },
        _ => {
            app.bot.send_message(chat_id, "This action is not wired yet or the callback data is invalid.").await?;
            Ok(())
        },
    }
}
