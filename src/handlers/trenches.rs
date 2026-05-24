use std::sync::Arc;

use teloxide::prelude::*;

use crate::{keyboards, solana::token::TokenInfo, utils::format::money, AppState};

pub async fn show(app: Arc<AppState>, chat_id: ChatId) -> anyhow::Result<()> {
    let mut tokens = app.cache.get_json::<Vec<TokenInfo>>("trenches:latest").await?.unwrap_or_default();
    let trending = app.cache.get_json::<Vec<TokenInfo>>("trenches:trending").await?.unwrap_or_default();
    for item in trending {
        if !tokens.iter().any(|t| t.mint == item.mint) { tokens.push(item); }
    }
    tokens.truncate(50);
    let mut text = String::from("Trenches\n\n");
    if tokens.is_empty() { text.push_str("No live trench tokens cached yet. Sniper/Trenches workers will populate this from Pump.fun and DexScreener."); }
    else {
        for t in &tokens {
            text.push_str(&format!("${} | {}\nLIQ: {} | MC: {} | VOL: {}\n{}\n\n", t.symbol, t.name, money(t.liquidity_usd), money(t.market_cap), money(t.volume_24h), t.mint));
        }
    }
    let buttons: Vec<(String, String)> = tokens.iter().map(|t| (t.mint.clone(), t.symbol.clone())).collect();
    app.bot.send_message(chat_id, text).reply_markup(keyboards::trenches(&buttons)).await?;
    Ok(())
}
