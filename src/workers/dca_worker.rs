use std::{sync::Arc, time::Duration};

use teloxide::prelude::*;
use tracing::error;

use crate::{handlers::buy, solana::token, AppState};

pub async fn run(app: Arc<AppState>) {
    let mut tick = tokio::time::interval(Duration::from_secs(30));
    loop {
        tick.tick().await;
        if let Err(err) = cycle(app.clone()).await { error!(error = ?err, "dca worker cycle failed"); }
    }
}

async fn cycle(app: Arc<AppState>) -> anyhow::Result<()> {
    let orders = app.db.active_dca_due(100).await?;
    for order in orders {
        let info = token::cached_token_info(&app, &order.token_mint).await.unwrap_or_default();
        let min_ok = order.min_price_usd.map(|v| info.price_usd >= v).unwrap_or(true);
        let max_ok = order.max_price_usd.map(|v| info.price_usd <= v).unwrap_or(true);
        if min_ok && max_ok {
            let _ = app.bot.send_message(ChatId(order.telegram_id), format!("🔄 DCA execution due for ${}: {:.4} SOL", info.symbol, order.amount_per_interval_sol)).await;
            let _ = buy::execute(app.clone(), ChatId(order.telegram_id), order.telegram_id, &order.token_mint, order.amount_per_interval_sol, order.slippage_bps_or_default()).await;
            let _ = app.db.advance_dca(order.id, order.interval_seconds, order.max_executions, order.total_executions.unwrap_or(0)).await;
        }
    }
    Ok(())
}

trait DcaExt { fn slippage_bps_or_default(&self) -> u16; }
impl DcaExt for crate::db::models::DcaOrder { fn slippage_bps_or_default(&self) -> u16 { self.slippage_bps.unwrap_or(1500).clamp(1, 10_000) as u16 } }
