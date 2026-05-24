use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::wallet, AppState};

pub async fn show_main(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let settings = app.db.get_settings(telegram_id).await?;
    let active = app.db.active_wallet(telegram_id).await?;
    let (address, balance_sol) = match active {
        Some(w) => {
            let sol = app.solana.sol_balance(&w.sol_address).await.unwrap_or(0.0);
            (w.sol_address, sol)
        }
        None => ("No wallet yet — open Settings → Wallets → + Add Wallet".to_string(), 0.0),
    };
    let r = app.db.get_rewards(telegram_id).await?;

    let text = format!(
        "<code>{}</code>\n\
Balance: {:.6} SOL ($0.00)\n\n\
Welcome to Trojan on Solana. Use the buttons below to buy, sell, snipe, copy trade, manage wallets, and track meme/pump.fun tokens.\n\n\
Use only official Trojan links and always check the bot username. Never click sponsored/fake ads pretending to be Trojan.\n\n\
Your Referral Link:\n<code>t.me/your_bot?start=r-{}</code>\n\n\
Mode: {}",
        address,
        balance_sol,
        r.referral_code,
        if settings.mode == "simple" { "Simple" } else { "Advanced" }
    );

    app.bot
        .send_message(chat_id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .reply_markup(keyboards::main_menu(&settings.mode))
        .await?;
    Ok(())
}

pub async fn start(app: Arc<AppState>, msg: Message) -> anyhow::Result<()> {
    let chat_id = msg.chat.id;
    let from = msg.from();
    let telegram_id = from.map(|u| u.id.0 as i64).unwrap_or(chat_id.0);
    app.db.ensure_user_defaults(telegram_id, from.and_then(|u| u.username.as_deref()), from.map(|u| u.first_name.as_str())).await?;
    ensure_first_wallet(app.clone(), telegram_id).await?;
    show_main(app, chat_id, telegram_id).await
}

pub async fn ensure_first_wallet(app: Arc<AppState>, telegram_id: i64) -> anyhow::Result<()> {
    if app.db.active_wallet(telegram_id).await?.is_some() { return Ok(()); }
    let existing = app.db.list_wallets(telegram_id).await?;
    if let Some(first) = existing.first() {
        app.db.set_active_wallet(telegram_id, first.wallet_index).await?;
        return Ok(());
    }
    let key = app.config.encryption_key()?;
    let generated = wallet::generate_encrypted_wallet(&key)?;
    app.db.insert_wallet(telegram_id, 0, &generated.address, &generated.encrypted_keypair, true).await?;
    Ok(())
}

pub async fn text_main(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    show_main(app, chat_id, telegram_id).await
}
