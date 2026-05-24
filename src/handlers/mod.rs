pub mod buy;
pub mod callbacks;
pub mod commands;
pub mod copy_trade;
pub mod dca_orders;
pub mod limit_orders;
pub mod messages;
pub mod positions;
pub mod rewards;
pub mod sell;
pub mod settings;
pub mod sniper;
pub mod start;
pub mod trenches;
pub mod wallets;
pub mod watchlist;
pub mod withdraw;

use std::sync::Arc;

use teloxide::types::{Update, UpdateKind};

use crate::AppState;

pub async fn dispatch_update(app: Arc<AppState>, update: Update) -> anyhow::Result<()> {
    match update.kind {
        UpdateKind::Message(msg) => messages::handle(app, msg).await,
        UpdateKind::CallbackQuery(q) => callbacks::handle(app, q).await,
        _ => Ok(()),
    }
}
