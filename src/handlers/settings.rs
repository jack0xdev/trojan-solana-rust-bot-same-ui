use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, utils::format::bool_dot, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let s = app.db.get_settings(telegram_id).await?;
    let text = format!(
        "⚙️ <b>Settings</b>\n\n\
Language: 🇺🇸 English\n\
Priority Fee: {}\n\
Buy Slippage: {:.2}% | Sell Slippage: {:.2}%\n\
MEV Protect: Buys {} | Sells {}\n\
Auto Buy: {} | Auto Sell: {}\n\
Confirm Trades: {}\n\
PnL Cards: {} | Chart Previews: {}\n\
Show Tokens: {} | Sell Protection: {}\n\
BOLT multi-RPC: {}\n\
Mode: {}\n\n\
Configure your Trojan bot below.",
        s.gas_mode.to_uppercase(),
        s.slippage_buy.unwrap_or(15.0),
        s.slippage_sell.unwrap_or(15.0),
        bool_dot(s.mev_protect_buys),
        bool_dot(s.mev_protect_sells),
        bool_dot(s.auto_buy),
        bool_dot(s.auto_sell),
        bool_dot(s.confirm_trades),
        bool_dot(s.pnl_cards),
        bool_dot(s.chart_previews),
        bool_dot(s.show_tokens),
        bool_dot(s.sell_protection),
        bool_dot(s.bolt_enabled),
        s.mode,
    );
    app.bot
        .send_message(chat_id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .reply_markup(keyboards::settings(&s))
        .await?;
    Ok(())
}

pub async fn toggle(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, field: &str) -> anyhow::Result<()> {
    app.db.toggle_setting(telegram_id, field).await?;
    show(app, chat_id, telegram_id).await
}

pub async fn gas(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mode: &str) -> anyhow::Result<()> {
    app.db.set_gas_mode(telegram_id, mode).await?;
    show(app, chat_id, telegram_id).await
}

pub async fn mode(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, mode: &str) -> anyhow::Result<()> {
    app.db.set_mode(telegram_id, mode).await?;
    show(app, chat_id, telegram_id).await
}

pub async fn security(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let s = app.db.get_settings(telegram_id).await?;
    let has_sap = s.sap_bcrypt.is_some();
    let text = if has_sap {
        format!(
            "Your account is protected by SAP 🟢\nLast Changed: {}\nHint: {}\n\nSAP protects wallet export, withdrawals, wallet delete, and active-wallet switching.",
            s.updated_at.format("%Y-%m-%d %H:%M UTC"),
            s.sap_hint.unwrap_or_else(|| "none".into())
        )
    } else {
        "You have not yet setup your Secure Action Password (SAP).\n\nSAP is required for:\n• Withdraw SOL or tokens\n• Export private key\n• Switch active wallet\n• Delete wallet".to_string()
    };
    app.bot
        .send_message(chat_id, text)
        .reply_markup(keyboards::security(has_sap))
        .await?;
    Ok(())
}

pub async fn clear_sap(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    app.db.clear_sap(telegram_id).await?;
    app.bot.send_message(chat_id, "🔓 SAP deleted.").await?;
    security(app, chat_id, telegram_id).await
}

pub async fn buy_settings(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let s = app.db.get_settings(telegram_id).await?;
    let text = format!(
        "💰 <b>Buy Settings</b>\n\nBuy Slippage: {:.2}%\nAuto Buy: {}\nPreset amounts are shown directly on the Trojan buy screen.\n\nTap the slippage button to edit, or go back to Settings.",
        s.slippage_buy.unwrap_or(15.0),
        bool_dot(s.auto_buy),
    );
    app.bot
        .send_message(chat_id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .reply_markup(keyboards::buy_settings(&s))
        .await?;
    Ok(())
}

pub async fn sell_settings(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let s = app.db.get_settings(telegram_id).await?;
    let text = format!(
        "💸 <b>Sell Settings</b>\n\nSell Slippage: {:.2}%\nAuto Sell: {}\nSell Protection: {}\n\nTap a setting below to edit/toggle, or go back to Settings.",
        s.slippage_sell.unwrap_or(15.0),
        bool_dot(s.auto_sell),
        bool_dot(s.sell_protection),
    );
    app.bot
        .send_message(chat_id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .reply_markup(keyboards::sell_settings(&s))
        .await?;
    Ok(())
}

pub async fn language(app: Arc<AppState>, chat_id: ChatId) -> anyhow::Result<()> {
    app.bot
        .send_message(chat_id, "🇺🇸 Only English is supported currently.")
        .reply_markup(keyboards::back_main())
        .await?;
    Ok(())
}
