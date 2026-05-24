use base64::{engine::general_purpose::STANDARD, Engine as _};
use rand::seq::SliceRandom;
use reqwest::Client;
use serde_json::Value;
use solana_sdk::{pubkey::Pubkey, signature::{Keypair, Signer}, system_instruction, transaction::Transaction};

use crate::solana::rpc::RpcPool;

pub const JITO_TIP_LAMPORTS: u64 = 100_000;
pub const JITO_TIP_ACCOUNTS: [&str; 8] = [
    "96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5",
    "HFqU5x63VTqvB8eLWL44as2KxxujKLLiQo3AStFcCEFF",
    "Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY",
    "ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1sMXCMt4PPo",
    "DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh",
    "ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt",
    "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL",
    "3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT",
];

fn random_tip_account() -> anyhow::Result<Pubkey> {
    let s = JITO_TIP_ACCOUNTS
        .choose(&mut rand::thread_rng())
        .ok_or_else(|| anyhow::anyhow!("no JITO tip account"))?;
    Ok(s.parse()?)
}

pub async fn build_tip_tx_base64(keypair: &Keypair, rpc: &RpcPool) -> anyhow::Result<String> {
    let recent_blockhash = rpc.client().get_latest_blockhash().await?;
    let ix = system_instruction::transfer(&keypair.pubkey(), &random_tip_account()?, JITO_TIP_LAMPORTS);
    let mut tx = Transaction::new_with_payer(&[ix], Some(&keypair.pubkey()));
    tx.sign(&[keypair], recent_blockhash);
    Ok(STANDARD.encode(bincode::serialize(&tx)?))
}

pub async fn send_bundle_with_tip(
    http: &Client,
    block_engine_url: &str,
    signed_swap_tx_b64: String,
    keypair: &Keypair,
    rpc: &RpcPool,
) -> anyhow::Result<String> {
    let tip_tx_b64 = build_tip_tx_base64(keypair, rpc).await?;
    send_bundle(http, block_engine_url, vec![signed_swap_tx_b64, tip_tx_b64]).await
}

pub async fn send_bundle(http: &Client, block_engine_url: &str, base64_transactions: Vec<String>) -> anyhow::Result<String> {
    let endpoint = format!("{}/api/v1/bundles", block_engine_url.trim_end_matches('/'));
    let payload = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "sendBundle",
        "params": [base64_transactions]
    });
    let res: Value = http.post(endpoint).json(&payload).send().await?.error_for_status()?.json().await?;
    if let Some(err) = res.get("error") { anyhow::bail!("jito bundle rejected: {err}"); }
    Ok(res.get("result").and_then(|v| v.as_str()).unwrap_or("bundle-submitted").to_string())
}
