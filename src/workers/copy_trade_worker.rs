use std::{collections::HashMap, sync::Arc, time::Duration};

use serde_json::Value;
use teloxide::prelude::*;
use tracing::{error, info, warn};

use crate::{db::models::CopyTrade, handlers::{buy, sell}, solana::jupiter::SOL_MINT, AppState};

const JUPITER_PROGRAM_ID: &str = "JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4";

#[derive(Debug, Clone)]
struct SignatureInfo {
    signature: String,
}

#[derive(Debug, Clone)]
enum ParsedSwap {
    Buy { output_mint: String, sol_spent: f64 },
    Sell { input_mint: String, pct: u16 },
}

pub async fn run(app: Arc<AppState>) {
    let mut tick = tokio::time::interval(Duration::from_secs(10));
    loop {
        tick.tick().await;
        if let Err(err) = cycle(app.clone()).await {
            error!(error = ?err, "copy trade worker cycle failed");
        }
    }
}

async fn cycle(app: Arc<AppState>) -> anyhow::Result<()> {
    let configs = app.db.active_copy_trades().await?;
    if configs.is_empty() { return Ok(()); }

    let mut by_target: HashMap<String, Vec<CopyTrade>> = HashMap::new();
    for cfg in configs {
        by_target.entry(cfg.target_wallet.clone()).or_default().push(cfg);
    }

    for (target, followers) in by_target {
        if let Err(err) = process_target(app.clone(), &target, &followers).await {
            warn!(target = %target, error = ?err, "copy target processing failed");
        }
    }
    Ok(())
}

async fn process_target(app: Arc<AppState>, target: &str, followers: &[CopyTrade]) -> anyhow::Result<()> {
    let signatures = recent_signatures(app.clone(), target).await?;
    if signatures.is_empty() { return Ok(()); }

    let redis_key = format!("copy:lastsig:{target}");
    let last_seen = app.cache.get_str(&redis_key).await?;

    if last_seen.is_none() {
        app.cache.set_str(&redis_key, &signatures[0].signature, 86_400).await?;
        app.db.update_copy_trade_last_signature(target, &signatures[0].signature).await.ok();
        info!(target = %target, "initialized copy trade cursor");
        return Ok(());
    }

    let mut new_sigs = Vec::new();
    for item in &signatures {
        if Some(item.signature.as_str()) == last_seen.as_deref() { break; }
        new_sigs.push(item.signature.clone());
    }
    new_sigs.reverse();

    for sig in &new_sigs {
        let tx = transaction_json(app.clone(), sig).await?;
        let Some(parsed) = detect_jupiter_swap(&tx, target) else { continue; };
        for cfg in followers {
            if let Err(err) = execute_copy(app.clone(), cfg, &parsed, sig).await {
                warn!(signature = %sig, user = cfg.telegram_id, error = ?err, "copy trade execution failed");
            }
        }
    }

    if let Some(latest) = signatures.first() {
        app.cache.set_str(&redis_key, &latest.signature, 86_400).await?;
        app.db.update_copy_trade_last_signature(target, &latest.signature).await.ok();
    }
    Ok(())
}

async fn execute_copy(app: Arc<AppState>, cfg: &CopyTrade, parsed: &ParsedSwap, source_sig: &str) -> anyhow::Result<()> {
    match parsed {
        ParsedSwap::Buy { output_mint, sol_spent } => {
            let amount = sol_spent.min(cfg.max_sol_per_trade).max(0.0);
            if amount <= 0.0 { return Ok(()); }
            app.bot
                .send_message(ChatId(cfg.telegram_id), format!("👥 Copy buy detected\nTarget: {}\nToken: {}\nAmount: {:.4} SOL\nSource: {}", cfg.target_wallet, output_mint, amount, source_sig))
                .await
                .ok();
            buy::execute(app, ChatId(cfg.telegram_id), cfg.telegram_id, output_mint, amount, 1500).await?;
        }
        ParsedSwap::Sell { input_mint, pct } => {
            if !cfg.copy_sells.unwrap_or(true) { return Ok(()); }
            app.bot
                .send_message(ChatId(cfg.telegram_id), format!("👥 Copy sell detected\nTarget: {}\nToken: {}\nPercent: {}%\nSource: {}", cfg.target_wallet, input_mint, pct, source_sig))
                .await
                .ok();
            sell::execute(app, ChatId(cfg.telegram_id), cfg.telegram_id, input_mint, *pct, 1500).await?;
        }
    }
    Ok(())
}

async fn recent_signatures(app: Arc<AppState>, target: &str) -> anyhow::Result<Vec<SignatureInfo>> {
    let payload = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getSignaturesForAddress",
        "params": [target, {"limit": 20}]
    });
    let v: Value = app.http.post(&app.config.solana_rpc_url).json(&payload).send().await?.error_for_status()?.json().await?;
    let arr = v.get("result").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    Ok(arr
        .into_iter()
        .filter_map(|x| x.get("signature").and_then(|s| s.as_str()).map(|s| SignatureInfo { signature: s.to_string() }))
        .collect())
}

async fn transaction_json(app: Arc<AppState>, signature: &str) -> anyhow::Result<Value> {
    let payload = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getTransaction",
        "params": [signature, {"encoding":"jsonParsed", "maxSupportedTransactionVersion":0}]
    });
    let v: Value = app.http.post(&app.config.solana_rpc_url).json(&payload).send().await?.error_for_status()?.json().await?;
    Ok(v.get("result").cloned().unwrap_or(Value::Null))
}

fn detect_jupiter_swap(tx: &Value, owner: &str) -> Option<ParsedSwap> {
    if !contains_jupiter_program(tx) { return None; }

    let pre_sol = account_lamports(tx, owner, "preBalances")?;
    let post_sol = account_lamports(tx, owner, "postBalances")?;
    let sol_delta = (post_sol as i128 - pre_sol as i128) as f64 / 1_000_000_000.0;

    let token_deltas = token_balance_deltas(tx, owner);
    if sol_delta < -0.000001 {
        let (mint, _delta) = token_deltas.into_iter().find(|(_, delta, _pre)| *delta > 0.0)?;
        return Some(ParsedSwap::Buy { output_mint: mint, sol_spent: sol_delta.abs() });
    }

    if sol_delta > 0.000001 {
        let (mint, delta, pre_amount) = token_deltas.into_iter().find(|(_, delta, _pre)| *delta < 0.0)?;
        let pct = if pre_amount > 0.0 { ((delta.abs() / pre_amount) * 100.0).round().clamp(1.0, 100.0) as u16 } else { 100 };
        return Some(ParsedSwap::Sell { input_mint: mint, pct });
    }

    None
}

fn contains_jupiter_program(v: &Value) -> bool {
    match v {
        Value::String(s) => s == JUPITER_PROGRAM_ID,
        Value::Array(items) => items.iter().any(contains_jupiter_program),
        Value::Object(map) => map.values().any(contains_jupiter_program),
        _ => false,
    }
}

fn account_lamports(tx: &Value, owner: &str, balance_field: &str) -> Option<u64> {
    let keys = tx.pointer("/transaction/message/accountKeys")?.as_array()?;
    let index = keys.iter().position(|k| {
        k.get("pubkey").and_then(|p| p.as_str()).map(|s| s == owner).unwrap_or_else(|| k.as_str() == Some(owner))
    })?;
    tx.pointer(&format!("/meta/{balance_field}/{index}")).and_then(|v| v.as_u64())
}

fn token_balance_deltas(tx: &Value, owner: &str) -> Vec<(String, f64, f64)> {
    let mut pre: HashMap<String, f64> = HashMap::new();
    let mut post: HashMap<String, f64> = HashMap::new();

    for item in tx.pointer("/meta/preTokenBalances").and_then(|x| x.as_array()).into_iter().flatten() {
        if item.get("owner").and_then(|x| x.as_str()) != Some(owner) { continue; }
        if let Some(mint) = item.get("mint").and_then(|x| x.as_str()) {
            if mint == SOL_MINT { continue; }
            let amount = ui_token_amount(item);
            pre.insert(mint.to_string(), amount);
        }
    }

    for item in tx.pointer("/meta/postTokenBalances").and_then(|x| x.as_array()).into_iter().flatten() {
        if item.get("owner").and_then(|x| x.as_str()) != Some(owner) { continue; }
        if let Some(mint) = item.get("mint").and_then(|x| x.as_str()) {
            if mint == SOL_MINT { continue; }
            let amount = ui_token_amount(item);
            post.insert(mint.to_string(), amount);
        }
    }

    let mut keys: Vec<String> = pre.keys().chain(post.keys()).cloned().collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter_map(|mint| {
            let a = *pre.get(&mint).unwrap_or(&0.0);
            let b = *post.get(&mint).unwrap_or(&0.0);
            let delta = b - a;
            if delta.abs() > f64::EPSILON { Some((mint, delta, a)) } else { None }
        })
        .collect()
}

fn ui_token_amount(item: &Value) -> f64 {
    item.pointer("/uiTokenAmount/uiAmount")
        .and_then(|x| x.as_f64())
        .or_else(|| {
            let amount = item.pointer("/uiTokenAmount/amount").and_then(|x| x.as_str())?.parse::<f64>().ok()?;
            let decimals = item.pointer("/uiTokenAmount/decimals").and_then(|x| x.as_u64()).unwrap_or(0) as i32;
            Some(amount / 10_f64.powi(decimals))
        })
        .unwrap_or(0.0)
}
