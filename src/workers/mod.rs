pub mod copy_trade_worker;
pub mod dca_worker;
pub mod order_monitor;
pub mod sniper_worker;
pub mod trenches_worker;

use std::sync::Arc;

use crate::AppState;

pub fn spawn_all(app: Arc<AppState>) {
    tokio::spawn(order_monitor::run(app.clone()));
    tokio::spawn(dca_worker::run(app.clone()));
    tokio::spawn(copy_trade_worker::run(app.clone()));
    tokio::spawn(sniper_worker::run(app.clone()));
    tokio::spawn(trenches_worker::run(app));
}
