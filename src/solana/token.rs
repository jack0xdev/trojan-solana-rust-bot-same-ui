use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::Config;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TokenInfo {
    pub mint: String,
    pub name: String,
    pub symbol: String,
    pub price_usd: f64,
    pub liquidity_usd: f64,
    pub market_cap: f64,
    pub volume_24h: f64,
    pub pair_address: Option<String>,
    pub dex_id: Option<String>,
    pub age_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TokenBalance {
    pub raw_amount: u64,
    pub decimals: u8,
    pub ui_amount: f64,
}

pub async fn fetch_token_info(http: &Client, cfg: &Config, mint: &str) -> anyhow::Result<TokenInfo> {
    let url = format!("{}/tokens/{}", cfg.dexscreener_api.trim_end_matches('/'), mint);
    let data: Value = http.get(url).send().await?.error_for_status()?.json().await?;
    let pairs = data.get("pairs").and_then(|p| p.as_array()).cloned().unwrap_or_default();
    let pair = pairs
        .iter()
        .filter(|p| p.get("chainId").and_then(|v| v.as_str()) == Some("solana"))
        .max_by(|a, b| {
            let la = a.pointer("/liquidity/usd").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let lb = b.pointer("/liquidity/usd").and_then(|v| v.as_f64()).unwrap_or(0.0);
            la.partial_cmp(&lb).unwrap_or(std::cmp::Ordering::Equal)
        })
        .cloned()
        .unwrap_or(Value::Null);
    let base = pair.get("baseToken").cloned().unwrap_or(Value::Null);
    Ok(TokenInfo {
        mint: mint.to_string(),
        name: base.get("name").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string(),
        symbol: base.get("symbol").and_then(|v| v.as_str()).unwrap_or("TOKEN").to_string(),
        price_usd: pair.get("priceUsd").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0),
        liquidity_usd: pair.pointer("/liquidity/usd").and_then(|v| v.as_f64()).unwrap_or(0.0),
        market_cap: pair.get("marketCap").and_then(|v| v.as_f64()).or_else(|| pair.get("fdv").and_then(|v| v.as_f64())).unwrap_or(0.0),
        volume_24h: pair.pointer("/volume/h24").and_then(|v| v.as_f64()).unwrap_or(0.0),
        pair_address: pair.get("pairAddress").and_then(|v| v.as_str()).map(str::to_string),
        dex_id: pair.get("dexId").and_then(|v| v.as_str()).map(str::to_string),
        age_label: None,
    })
}

pub async fn cached_token_info(app: &crate::AppState, mint: &str) -> anyhow::Result<TokenInfo> {
    let key = format!("token:{}", mint);
    if let Some(info) = app.cache.get_json::<TokenInfo>(&key).await? { return Ok(info); }
    let info = fetch_token_info(&app.http, &app.config, mint).await?;
    app.cache.set_json(&key, &info, 5).await?;
    Ok(info)
}

pub async fn fetch_token_decimals(http: &Client, cfg: &Config, mint: &str) -> anyhow::Result<u8> {
    let payload = serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"getTokenSupply","params":[mint]
    });
    let v: Value = http.post(&cfg.solana_rpc_url).json(&payload).send().await?.error_for_status()?.json().await?;
    Ok(v.pointer("/result/value/decimals").and_then(|x| x.as_u64()).unwrap_or(9) as u8)
}

pub async fn fetch_token_balance(http: &Client, cfg: &Config, owner: &str, mint: &str) -> anyhow::Result<TokenBalance> {
    let payload = serde_json::json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"getTokenAccountsByOwner",
        "params":[
            owner,
            {"mint": mint},
            {"encoding":"jsonParsed"}
        ]
    });
    let v: Value = http.post(&cfg.solana_rpc_url).json(&payload).send().await?.error_for_status()?.json().await?;
    let accounts = v.pointer("/result/value").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let mut raw_total: u128 = 0;
    let mut decimals: u8 = 0;
    for acc in accounts {
        let amount = acc.pointer("/account/data/parsed/info/tokenAmount/amount").and_then(|x| x.as_str()).and_then(|s| s.parse::<u128>().ok()).unwrap_or(0);
        decimals = acc.pointer("/account/data/parsed/info/tokenAmount/decimals").and_then(|x| x.as_u64()).unwrap_or(decimals as u64) as u8;
        raw_total = raw_total.saturating_add(amount);
    }
    if decimals == 0 { decimals = fetch_token_decimals(http, cfg, mint).await.unwrap_or(9); }
    let raw_amount = raw_total.min(u64::MAX as u128) as u64;
    let ui_amount = raw_amount as f64 / 10_f64.powi(decimals as i32);
    Ok(TokenBalance { raw_amount, decimals, ui_amount })
}
