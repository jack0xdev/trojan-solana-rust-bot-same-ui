use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::token, utils::format::money, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId, telegram_id: i64) -> anyhow::Result<()> {
    let positions = app.db.list_positions(telegram_id).await?;
    let mut text = String::from("Your Positions\n\n");
    if positions.is_empty() {
        text.push_str("No open positions found. Paste a token address or tap Buy to start trading.");
    } else {
        for p in &positions {
            let info = token::cached_token_info(&app, &p.token_mint).await.unwrap_or_default();
            let pnl = if p.buy_price_usd > 0.0 { (info.price_usd - p.buy_price_usd) / p.buy_price_usd * 100.0 } else { 0.0 };
            let pnl_sol = p.sol_spent * pnl / 100.0;
            text.push_str(&format!(
                "${} | {:.6} tokens\nBought @ ${:.8} | Now @ ${:.8}\nPnL: {:+.2}% ({:+.6} SOL)\nValue: {}\n\n",
                p.token_symbol.clone().unwrap_or_else(|| "TOKEN".into()),
                p.amount_tokens,
                p.buy_price_usd,
                info.price_usd,
                pnl,
                pnl_sol,
                money(p.amount_tokens * info.price_usd)
            ));
        }
    }
    app.bot
        .send_message(chat_id, text)
        .reply_markup(keyboards::positions(&positions))
        .await?;
    Ok(())
}
