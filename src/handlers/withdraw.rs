use std::sync::Arc;

use solana_sdk::{signature::Signer, system_instruction, transaction::Transaction, pubkey::Pubkey};
use teloxide::prelude::*;

use crate::{keyboards, solana::{jupiter::sol_to_lamports, wallet::validate_pubkey}, state::State, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let active = app.db.active_wallet(telegram_id).await?;
    let text = match active {
        Some(w) => format!("Withdraw\nSOL Balance: {:.6} SOL\nWallet: {}\n\nSAP verification is required before withdrawals.", app.solana.sol_balance(&w.sol_address).await.unwrap_or(0.0), w.sol_address),
        None => "Withdraw\nNo active wallet.".to_string(),
    };
    app.bot.send_message(chat_id, text).reply_markup(keyboards::withdraw()).await?;
    Ok(())
}

pub async fn start_sol(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    app.cache.set_state(telegram_id, &State::AwaitingWithdrawAddress { token: None }).await?;
    app.bot.send_message(chat_id, "Enter destination Solana address:").await?;
    Ok(())
}

pub async fn receive_address(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, token: Option<String>, dest: &str) -> anyhow::Result<()> {
    if !validate_pubkey(dest) { anyhow::bail!("invalid destination"); }
    app.cache.set_state(telegram_id, &State::AwaitingWithdrawAmount { destination: dest.to_string(), token }).await?;
    app.bot.send_message(chat_id, "Enter withdraw amount in SOL:").await?;
    Ok(())
}

pub async fn receive_amount(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, dest: &str, _token: Option<String>, text: &str) -> anyhow::Result<()> {
    let amount: f64 = text.parse()?;
    if amount <= 0.0 { anyhow::bail!("amount must be positive"); }
    let settings = app.db.get_settings(telegram_id).await?;
    if settings.sap_bcrypt.is_none() { app.bot.send_message(chat_id, "Set SAP first in Account Security.").await?; app.cache.clear_state(telegram_id).await?; return Ok(()); }
    app.cache.set_state(telegram_id, &State::AwaitingSapVerify { action: format!("withdraw_sol:{}:{}", dest, amount) }).await?;
    app.bot.send_message(chat_id, "🔐 Enter SAP password to confirm withdrawal:").await?;
    Ok(())
}

pub async fn execute_sol_withdraw(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64, dest: &str, amount: f64) -> anyhow::Result<()> {
    let Some(w) = app.db.active_wallet(telegram_id).await? else { app.bot.send_message(chat_id, "No active wallet.").await?; return Ok(()); };
    if !app.config.live_trading { app.bot.send_message(chat_id, format!("🧪 Dry-run withdraw ready\nTo: {dest}\nAmount: {amount} SOL\nSet LIVE_TRADING=true to broadcast.")).await?; return Ok(()); }
    let key = app.config.encryption_key()?;
    let kp = crate::solana::wallet::decrypt_keypair(&key, &w.encrypted_privkey)?;
    let to = dest.parse::<Pubkey>()?;
    let ix = system_instruction::transfer(&kp.pubkey(), &to, sol_to_lamports(amount));
    let recent = app.solana.client().get_latest_blockhash().await?;
    let mut tx = Transaction::new_with_payer(&[ix], Some(&kp.pubkey()));
    tx.sign(&[&kp], recent);
    let sig = app.solana.send_raw_fast(bincode::serialize(&tx)?).await?;
    app.bot.send_message(chat_id, format!("✅ Withdraw submitted\nSignature: {sig}")).await?;
    Ok(())
}
