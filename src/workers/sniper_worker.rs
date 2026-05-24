use std::{collections::HashSet, sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use teloxide::prelude::*;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{error, info, warn};

use crate::{handlers::buy, solana::token::{self, TokenInfo}, AppState};

pub async fn run(app: Arc<AppState>) {
    loop {
        if let Err(err) = ws_loop(app.clone()).await {
            error!(error = ?err, "sniper websocket loop failed");
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
}

async fn ws_loop(app: Arc<AppState>) -> anyhow::Result<()> {
    let (mut ws, _) = connect_async(&app.config.pump_fun_ws_url).await?;
    info!(url = %app.config.pump_fun_ws_url, "connected to Pump.fun websocket");
    ws.send(Message::Text(serde_json::json!({"method":"subscribeNewToken"}).to_string())).await?;
    ws.send(Message::Text(serde_json::json!({"method":"subscribeMigration"}).to_string())).await.ok();
    let mut seen: HashSet<String> = HashSet::new();
    while let Some(msg) = ws.next().await {
        match msg? {
            Message::Text(text) => {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue; };
                let Some(mint) = v.get("mint").and_then(|m| m.as_str()).or_else(|| v.get("tokenMint").and_then(|m| m.as_str())) else { continue; };
                if !seen.insert(mint.to_string()) { continue; }
                let symbol = v.get("symbol").and_then(|m| m.as_str()).unwrap_or("PUMP").to_string();
                let name = v.get("name").and_then(|m| m.as_str()).unwrap_or("Pump.fun token").to_string();
                let mut latest = app.cache.get_json::<Vec<TokenInfo>>("trenches:latest").await?.unwrap_or_default();
                latest.insert(0, TokenInfo { mint: mint.to_string(), symbol: symbol.clone(), name: name.clone(), ..Default::default() });
                latest.truncate(50);
                app.cache.set_json("trenches:latest", &latest, 60).await?;
                if !app.config.live_trading { continue; }
                let snipers = app.db.active_auto_snipers().await?;
                for s in snipers {
                    if s.sniper_type != "auto" { continue; }
                    let info = token::cached_token_info(&app, mint).await.unwrap_or_default();
                    if info.liquidity_usd > 0.0 && info.liquidity_usd < app.config.sniper_min_liquidity_usd { continue; }
                    let _ = app.bot.send_message(ChatId(s.telegram_id), format!("🎯 Sniper detected ${symbol}\n{mint}\nExecuting {:.4} SOL...", s.buy_amount_sol)).await;
                    let _ = buy::execute(app.clone(), ChatId(s.telegram_id), s.telegram_id, mint, s.buy_amount_sol, s.slippage_bps.unwrap_or(1500) as u16).await;
                }
            }
            Message::Ping(v) => { ws.send(Message::Pong(v)).await.ok(); }
            Message::Close(_) => break,
            _ => {}
        }
    }
    warn!("pump websocket disconnected");
    Ok(())
}
