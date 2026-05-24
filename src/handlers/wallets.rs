use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::wallet, utils::format::short_addr, state::State, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let wallets = app.db.list_wallets(telegram_id).await?;
    let mut text = String::from("Your Wallets\n\n");
    if wallets.is_empty() { text.push_str("No wallets yet. Tap + Add Wallet."); }
    else {
        for w in &wallets {
            let sol = app.solana.sol_balance(&w.sol_address).await.unwrap_or(0.0);
            text.push_str(&format!("W{}: {} {} — {:.6} SOL\n", w.wallet_index + 1, short_addr(&w.sol_address), if w.is_active { "✅ (active)" } else { "" }, sol));
        }
        text.push_str("\nExport path: Settings → Wallets → Export 🔑");
    }
    app.bot.send_message(chat_id, text).reply_markup(keyboards::wallets(&wallets)).await?;
    Ok(())
}

pub async fn add(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let wallets = app.db.list_wallets(telegram_id).await?;
    if wallets.len() >= 10 { app.bot.send_message(chat_id, "Wallet limit reached (10).").await?; return Ok(()); }
    let key = app.config.encryption_key()?;
    let generated = wallet::generate_encrypted_wallet(&key)?;
    let next = app.db.next_wallet_index(telegram_id).await?;
    let active = wallets.is_empty();
    app.db.insert_wallet(telegram_id, next, &generated.address, &generated.encrypted_keypair, active).await?;
    app.bot.send_message(chat_id, format!("✅ Wallet added: {}", generated.address)).await?;
    show(app, chat_id, telegram_id).await
}

pub async fn request_export(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, index: i16) -> anyhow::Result<()> {
    let settings = app.db.get_settings(telegram_id).await?;
    if settings.sap_bcrypt.is_none() {
        app.cache.set_state(telegram_id, &State::AwaitingSapCreate).await?;
        app.bot.send_message(chat_id, "🔐 Create SAP first, then export. Enter a new SAP password now:").await?;
        return Ok(());
    }
    app.cache.set_state(telegram_id, &State::AwaitingSapVerify { action: format!("export_wallet:{}", index) }).await?;
    app.bot.send_message(chat_id, "🔐 Enter SAP password to export this wallet:").await?;
    Ok(())
}

pub async fn request_select(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, index: i16) -> anyhow::Result<()> {
    let settings = app.db.get_settings(telegram_id).await?;
    if settings.sap_bcrypt.is_some() {
        app.cache.set_state(telegram_id, &State::AwaitingSapVerify { action: format!("select_wallet:{}", index) }).await?;
        app.bot.send_message(chat_id, "🔐 Enter SAP password to switch wallet:").await?;
    } else {
        app.db.set_active_wallet(telegram_id, index).await?;
        app.bot.send_message(chat_id, format!("✅ W{} is active.", index + 1)).await?;
        show(app, chat_id, telegram_id).await?;
    }
    Ok(())
}

pub async fn request_delete(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, index: i16) -> anyhow::Result<()> {
    let settings = app.db.get_settings(telegram_id).await?;
    if settings.sap_bcrypt.is_none() { app.bot.send_message(chat_id, "🔐 Set SAP first before deleting wallets.").await?; return Ok(()); }
    app.cache.set_state(telegram_id, &State::AwaitingSapVerify { action: format!("delete_wallet:{}", index) }).await?;
    app.bot.send_message(chat_id, "🔐 Enter SAP password to delete this wallet:").await?;
    Ok(())
}

pub async fn export_after_sap(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, index: i16) -> anyhow::Result<()> {
    let Some(w) = app.db.get_wallet_by_index(telegram_id, index).await? else { app.bot.send_message(chat_id, "Wallet not found.").await?; return Ok(()); };
    let key = app.config.encryption_key()?;
    let exported = wallet::export_keypair_base58(&key, &w.encrypted_privkey)?;
    app.bot.send_message(chat_id, format!("🔑 Private Key Export\n\nWallet: W{}\nAddress: {}\n\nNEVER SHARE THIS WITH ANYONE. Anyone with this key can drain the wallet.\n\n{}", index + 1, w.sol_address, exported)).await?;
    Ok(())
}
