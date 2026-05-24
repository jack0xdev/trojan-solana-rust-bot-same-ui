use std::{sync::Arc, time::Duration};

use serde_json::Value;
use tracing::{error, info, warn};

use crate::{solana::token::TokenInfo, AppState};

pub async fn run(app: Arc<AppState>) {
    let mut tick = tokio::time::interval(Duration::from_secs(30));
    loop {
        tick.tick().await;
        if let Err(err) = refresh_trending(app.clone()).await {
            error!(error = ?err, "trenches trending refresh failed");
        }
    }
}

async fn refresh_trending(app: Arc<AppState>) -> anyhow::Result<()> {
    let mut tokens = fetch_dexscreener_trending(app.clone()).await.unwrap_or_else(|err| {
        warn!(error = ?err, "DexScreener trending endpoint failed; falling back to search");
        Vec::new()
    });

    if tokens.is_empty() {
        tokens = fetch_dexscreener_search(app.clone()).await?;
    }

    tokens.sort_by(|a, b| b.volume_24h.partial_cmp(&a.volume_24h).unwrap_or(std::cmp::Ordering::Equal));
    tokens.truncate(20);
    app.cache.set_json("trenches:trending", &tokens, 60).await?;
    info!(count = tokens.len(), "updated trenches:trending cache");
    Ok(())
}

async fn fetch_dexscreener_trending(app: Arc<AppState>) -> anyhow::Result<Vec<TokenInfo>> {
    let url = format!("{}/tokens/trending", app.config.dexscreener_api.trim_end_matches('/'));
    let v: Value = app.http.get(url).send().await?.error_for_status()?.json().await?;
    Ok(parse_dexscreener_tokens(&v))
}

async fn fetch_dexscreener_search(app: Arc<AppState>) -> anyhow::Result<Vec<TokenInfo>> {
    let url = format!("{}/search", app.config.dexscreener_api.trim_end_matches('/'));
    let v: Value = app
        .http
        .get(url)
        .query(&[("q", "solana")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(parse_dexscreener_tokens(&v))
}

fn parse_dexscreener_tokens(v: &Value) -> Vec<TokenInfo> {
    let pairs = v
        .get("pairs")
        .and_then(|p| p.as_array())
        .cloned()
        .or_else(|| v.get("results").and_then(|p| p.as_array()).cloned())
        .unwrap_or_default();

    pairs
        .into_iter()
        .filter(|pair| pair.get("chainId").and_then(|x| x.as_str()) == Some("solana"))
        .filter_map(|pair| {
            let base = pair.get("baseToken")?;
            let mint = base.get("address").and_then(|x| x.as_str())?;
            let symbol = base.get("symbol").and_then(|x| x.as_str()).unwrap_or("TOKEN");
            let name = base.get("name").and_then(|x| x.as_str()).unwrap_or("Unknown");
            Some(TokenInfo {
                mint: mint.to_string(),
                symbol: symbol.to_string(),
                name: name.to_string(),
                price_usd: pair.get("priceUsd").and_then(|x| x.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0),
                liquidity_usd: pair.pointer("/liquidity/usd").and_then(|x| x.as_f64()).unwrap_or(0.0),
                market_cap: pair.get("marketCap").and_then(|x| x.as_f64()).or_else(|| pair.get("fdv").and_then(|x| x.as_f64())).unwrap_or(0.0),
                volume_24h: pair.pointer("/volume/h24").and_then(|x| x.as_f64()).unwrap_or(0.0),
                pair_address: pair.get("pairAddress").and_then(|x| x.as_str()).map(str::to_string),
                dex_id: pair.get("dexId").and_then(|x| x.as_str()).map(str::to_string),
                age_label: None,
            })
        })
        .collect()
}
