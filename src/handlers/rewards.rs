use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let r = app.db.get_rewards(telegram_id).await?;
    let unpaid = r.cashback_earned_sol.unwrap_or(0.0) + r.referral_earned_sol.unwrap_or(0.0) - r.total_paid_sol.unwrap_or(0.0);
    let text = format!(
        "Cashback and Referral Rewards paid every 12 hours.\nAll users: referral boost + cashback.\n\nReferral Rewards:\n  Users referred: {} | Direct: {} | Indirect: {}\n  Earned: {:.6} SOL\n\nCashback Rewards:\n  Earned: {:.6} SOL\n\nTotal Rewards:\n  Total paid: {:.6} SOL | Total unpaid: {:.6} SOL\n\nYour Referral Link: t.me/your_bot?start=r-{}\nRewards Wallet: {}",
        r.users_referred_direct.unwrap_or(0) + r.users_referred_indirect.unwrap_or(0),
        r.users_referred_direct.unwrap_or(0),
        r.users_referred_indirect.unwrap_or(0),
        r.referral_earned_sol.unwrap_or(0.0),
        r.cashback_earned_sol.unwrap_or(0.0),
        r.total_paid_sol.unwrap_or(0.0),
        unpaid.max(0.0),
        r.referral_code,
        r.rewards_wallet.unwrap_or_else(|| "not set".into()),
    );
    app.bot.send_message(chat_id, text).reply_markup(keyboards::rewards()).await?;
    Ok(())
}
