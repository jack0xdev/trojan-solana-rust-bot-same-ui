use std::{sync::Arc, time::Duration};

use teloxide::prelude::*;
use tracing::{error, info};

use crate::{handlers::buy, solana::token, AppState};

pub async fn run(app: Arc<AppState>) {
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    loop {
        tick.tick().await;
        if let Err(err) = cycle(app.clone()).await { error!(error = ?err, "order monitor cycle failed"); }
    }
}

async fn cycle(app: Arc<AppState>) -> anyhow::Result<()> {
    let orders = app.db.active_limit_orders(100).await?;
    for order in orders {
        let info = token::cached_token_info(&app, &order.token_mint).await.unwrap_or_default();
        let trigger = match order.order_type.as_str() {
            "buy" => info.price_usd <= order.trigger_price_usd,
            "sell" | "tp" => info.price_usd >= order.trigger_price_usd,
            "sl" => info.price_usd <= order.trigger_price_usd,
            _ => false,
        };
        if trigger {
            info!(order_id = %order.id, token = %order.token_mint, "limit order trigger detected");
            let amount = order.amount_sol.unwrap_or(0.0);
            if amount > 0.0 {
                let _ = app.bot.send_message(ChatId(order.telegram_id), format!("⚡ Limit order triggered for ${} at ${:.8}", info.symbol, info.price_usd)).await;
                let _ = buy::execute(app.clone(), ChatId(order.telegram_id), order.telegram_id, &order.token_mint, amount, order.slippage_bps.unwrap_or(1500) as u16).await;
                let _ = app.db.mark_limit_filled(order.id, "filled").await;
            }
        }
    }
    Ok(())
}
