use std::sync::Arc;

use teloxide::prelude::*;

use crate::{crypto, error, handlers::{buy, copy_trade, dca_orders, limit_orders, settings, start, wallets, watchlist, withdraw}, solana::wallet::validate_pubkey, state::State, utils::rate_limit, AppState};

pub async fn handle(app: Arc<AppState>, msg: Message) -> anyhow::Result<()> {
    let chat_id = msg.chat.id;
    let telegram_id = msg.from().map(|u| u.id.0 as i64).unwrap_or(chat_id.0);
    if !rate_limit::check(&app.cache, telegram_id).await? {
        app.bot.send_message(chat_id, "Too many requests. Please wait a minute and try again.").await?;
        return Ok(());
    }
    let Some(text) = msg.text().map(str::trim).map(str::to_string) else { return Ok(()); };

    let result = async {
        app.db.ensure_user_defaults(telegram_id, msg.from().and_then(|u| u.username.as_deref()), msg.from().map(|u| u.first_name.as_str())).await?;
        if text.starts_with("/start") { return start::start(app.clone(), msg).await; }
        if text == "/buy" || text.eq_ignore_ascii_case("buy") {
            app.cache.set_state(telegram_id, &State::AwaitingBuyToken).await?;
            app.bot.send_message(chat_id, "Enter a token symbol or address to buy").await?;
            return Ok(());
        }
        if text == "/settings" || text.eq_ignore_ascii_case("settings") { return settings::show(app.clone(), chat_id, telegram_id).await; }
        if text == "/positions" { return crate::handlers::positions::show(app.clone(), chat_id, telegram_id).await; }

        match app.cache.get_state(telegram_id).await? {
            State::AwaitingBuyToken => {
                app.cache.clear_state(telegram_id).await?;
                buy::show_token(app.clone(), chat_id, telegram_id, &text).await
            },
            State::AwaitingBuyAmountCustom { token_mint, .. } => {
                let amount: f64 = text.parse()?;
                app.cache.clear_state(telegram_id).await?;
                buy::show_token_amount(app.clone(), chat_id, telegram_id, &token_mint, amount).await
            },
            State::AwaitingBuySlippageCustom { token_mint, sol_amount } => {
                let pct: f64 = text.parse()?;
                app.db.set_slippage(telegram_id, "buy", pct).await?;
                app.cache.clear_state(telegram_id).await?;
                buy::show_token_amount(app.clone(), chat_id, telegram_id, &token_mint, sol_amount).await
            },
            State::AwaitingCustomFee => {
                let lamports: i64 = text.parse()?;
                app.db.set_custom_fee_lamports(telegram_id, lamports).await?;
                app.bot.send_message(chat_id, format!("✅ Custom fee set to {lamports} lamports.")).await?;
                app.cache.clear_state(telegram_id).await?;
                settings::show(app.clone(), chat_id, telegram_id).await
            },
            State::AwaitingCustomSlippage { side } => {
                let pct: f64 = text.parse()?;
                app.db.set_slippage(telegram_id, &side, pct).await?;
                app.bot.send_message(chat_id, format!("✅ {} slippage set to {:.2}%", side, pct)).await?;
                app.cache.clear_state(telegram_id).await?;
                settings::show(app.clone(), chat_id, telegram_id).await
            },
            State::AwaitingLimitPrice { token_mint, sol_amount } => limit_orders::receive_price(app.clone(), chat_id, telegram_id, &token_mint, sol_amount, &text).await,
            State::AwaitingLimitExpiry { token_mint, sol_amount, price } => limit_orders::receive_expiry(app.clone(), chat_id, telegram_id, &token_mint, sol_amount, price, &text).await,
            State::AwaitingDcaInterval { token_mint, sol_amount } => dca_orders::receive_interval(app.clone(), chat_id, telegram_id, &token_mint, sol_amount, &text).await,
            State::AwaitingDcaDuration { token_mint, sol_amount, interval } => dca_orders::receive_duration(app.clone(), chat_id, telegram_id, &token_mint, sol_amount, interval, &text).await,
            State::AwaitingCopyWalletAddress => copy_trade::receive_wallet(app.clone(), chat_id, telegram_id, &text).await,
            State::AwaitingCopyMaxSol { target } => copy_trade::receive_max_sol(app.clone(), chat_id, telegram_id, &target, &text).await,
            State::AwaitingWatchlistToken => watchlist::receive_token(app.clone(), chat_id, telegram_id, &text).await,
            State::AwaitingWithdrawAddress { token } => withdraw::receive_address(app.clone(), chat_id, telegram_id, token, &text).await,
            State::AwaitingWithdrawAmount { destination, token } => withdraw::receive_amount(app.clone(), chat_id, telegram_id, &destination, token, &text).await,
            State::AwaitingSapCreate => {
                if text.len() < 6 {
                    app.bot.send_message(chat_id, "❌ SAP must be at least 6 characters. Try again.").await?;
                } else {
                    let hash = crypto::hash_sap(&text)?;
                    app.cache.set_state(telegram_id, &State::AwaitingSapCreateConfirm { hash }).await?;
                    app.bot.send_message(chat_id, "🔐 Re-enter SAP to confirm:").await?;
                }
                let _ = app.bot.delete_message(chat_id, msg.id).await;
                Ok(())
            },
            State::AwaitingSapCreateConfirm { hash } => {
                if crypto::verify_sap(&text, &hash)? {
                    app.db.set_sap(telegram_id, &hash, None).await?;
                    app.bot.send_message(chat_id, "✅ SAP created. Wallet export is now enabled from Settings → Wallets → Export 🔑.").await?;
                } else {
                    app.bot.send_message(chat_id, "❌ SAP confirmation did not match. Start again from Account Security.").await?;
                }
                app.cache.clear_state(telegram_id).await?;
                let _ = app.bot.delete_message(chat_id, msg.id).await;
                Ok(())
            },
            State::AwaitingSapVerify { action } => {
                let s = app.db.get_settings(telegram_id).await?;
                let Some(hash) = s.sap_bcrypt else {
                    app.bot.send_message(chat_id, "SAP is not set.").await?;
                    app.cache.clear_state(telegram_id).await?;
                    return Ok(());
                };
                if !crypto::verify_sap(&text, &hash)? {
                    app.bot.send_message(chat_id, "❌ Incorrect SAP password.").await?;
                    app.cache.clear_state(telegram_id).await?;
                    let _ = app.bot.delete_message(chat_id, msg.id).await;
                    return Ok(());
                }
                run_sap_action(app.clone(), chat_id, telegram_id, &action).await?;
                app.cache.clear_state(telegram_id).await?;
                let _ = app.bot.delete_message(chat_id, msg.id).await;
                Ok(())
            },
            State::AwaitingSapHintEdit => {
                let s = app.db.get_settings(telegram_id).await?;
                if let Some(hash) = s.sap_bcrypt {
                    app.db.set_sap(telegram_id, &hash, Some(&text)).await?;
                    app.bot.send_message(chat_id, "✅ SAP hint updated.").await?;
                } else {
                    app.bot.send_message(chat_id, "Create SAP first.").await?;
                }
                app.cache.clear_state(telegram_id).await?;
                Ok(())
            },
            State::AwaitingReferralCodeSet | State::AwaitingReferralCodeUpdate => {
                if text.eq_ignore_ascii_case("cancel") {
                    app.cache.clear_state(telegram_id).await?;
                    app.bot.send_message(chat_id, "Cancelled.").await?;
                    return Ok(());
                }
                let code = text.trim();
                if code.len() < 3 || code.len() > 32 || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    anyhow::bail!("referrer code must be 3-32 characters and contain only letters, numbers, - or _");
                }
                app.db.set_referrer_code(telegram_id, code).await?;
                app.cache.clear_state(telegram_id).await?;
                app.bot.send_message(chat_id, "✅ Referrer code saved.").await?;
                settings::show(app.clone(), chat_id, telegram_id).await
            },
            _ => {
                if validate_pubkey(&text) { buy::show_token(app.clone(), chat_id, telegram_id, &text).await }
                else {
                    app.bot.send_message(chat_id, "Use /start, /buy, or paste a Solana token mint address.").await?;
                    Ok(())
                }
            },
        }
    }.await;

    if let Err(err) = result { error::notify_friendly(&app.bot, chat_id, err).await; }
    Ok(())
}

async fn run_sap_action(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, action: &str) -> anyhow::Result<()> {
    let parts: Vec<&str> = action.split(':').collect();
    match parts.as_slice() {
        ["export_wallet", index] => wallets::export_after_sap(app.clone(), chat_id, telegram_id, index.parse::<i16>().unwrap_or(0)).await?,
        ["select_wallet", index] => {
            let index = index.parse::<i16>().unwrap_or(0);
            app.db.set_active_wallet(telegram_id, index).await?;
            app.bot.send_message(chat_id, format!("✅ W{} is active.", index + 1)).await?;
        },
        ["delete_wallet", index] => {
            let index = index.parse::<i16>().unwrap_or(0);
            app.db.delete_wallet(telegram_id, index).await?;
            app.bot.send_message(chat_id, format!("🗑 W{} deleted.", index + 1)).await?;
        },
        ["withdraw_sol", dest, amount] => withdraw::execute_sol_withdraw(app.clone(), chat_id, telegram_id, dest, amount.parse().unwrap_or(0.0)).await?,
        _ => { app.bot.send_message(chat_id, "✅ SAP verified.").await?; },
    }
    Ok(())
}
