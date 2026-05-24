use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use solana_sdk::{signature::Keypair, transaction::VersionedTransaction};

use crate::{config::Config, solana::{jito, rpc::RpcPool}};

pub const SOL_MINT: &str = "So11111111111111111111111111111111111111112";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuoteResponse(pub Value);

impl QuoteResponse {
    pub fn out_amount_raw(&self) -> u64 { self.0.get("outAmount").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0) }
    pub fn in_amount_raw(&self) -> u64 { self.0.get("inAmount").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0) }
    pub fn price_impact_pct(&self) -> f64 { self.0.get("priceImpactPct").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0) }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapTransactionResponse {
    #[serde(rename = "swapTransaction")]
    pub swap_transaction: String,
    #[serde(flatten)]
    pub extra: Value,
}

pub async fn quote_buy(http: &Client, cfg: &Config, output_mint: &str, sol_amount: f64, slippage_bps: u16) -> anyhow::Result<QuoteResponse> {
    let lamports = sol_to_lamports(sol_amount);
    quote(http, cfg, SOL_MINT, output_mint, lamports, slippage_bps).await
}

pub async fn quote_sell(http: &Client, cfg: &Config, input_mint: &str, raw_amount: u64, slippage_bps: u16) -> anyhow::Result<QuoteResponse> {
    quote(http, cfg, input_mint, SOL_MINT, raw_amount, slippage_bps).await
}

pub async fn quote(http: &Client, cfg: &Config, input_mint: &str, output_mint: &str, amount: u64, slippage_bps: u16) -> anyhow::Result<QuoteResponse> {
    let res = http
        .get(format!("{}/quote", cfg.jupiter_api_url.trim_end_matches('/')))
        .query(&[
            ("inputMint", input_mint.to_string()),
            ("outputMint", output_mint.to_string()),
            ("amount", amount.to_string()),
            ("slippageBps", slippage_bps.to_string()),
            ("restrictIntermediateTokens", "true".to_string()),
            ("dynamicSlippage", "false".to_string()),
        ])
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    Ok(QuoteResponse(res))
}

pub async fn swap_tx(http: &Client, cfg: &Config, quote: &QuoteResponse, user_pubkey: &str, priority_fee_lamports: u64) -> anyhow::Result<SwapTransactionResponse> {
    let body = serde_json::json!({
        "quoteResponse": quote.0,
        "userPublicKey": user_pubkey,
        "wrapAndUnwrapSol": true,
        "dynamicComputeUnitLimit": true,
        "prioritizationFeeLamports": priority_fee_lamports,
        "asLegacyTransaction": false
    });
    Ok(http
        .post(format!("{}/swap", cfg.jupiter_api_url.trim_end_matches('/')))
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json::<SwapTransactionResponse>()
        .await?)
}

pub async fn sign_and_submit(
    http: &Client,
    cfg: &Config,
    rpc: &RpcPool,
    swap_tx: SwapTransactionResponse,
    keypair: &Keypair,
    mev_protect: bool,
    bolt: bool,
) -> anyhow::Result<String> {
    let tx_bytes = STANDARD.decode(swap_tx.swap_transaction)?;
    let unsigned: VersionedTransaction = bincode::deserialize(&tx_bytes)?;
    let signed = VersionedTransaction::try_new(unsigned.message, &[keypair])?;
    let signed_bytes = bincode::serialize(&signed)?;

    if mev_protect {
        return jito::send_bundle_with_tip(http, &cfg.jito_block_engine_url, STANDARD.encode(&signed_bytes), keypair, rpc).await;
    }

    let sig = if bolt { rpc.send_raw_bolt(signed_bytes).await? } else { rpc.send_raw_fast(signed_bytes).await? };
    Ok(sig.to_string())
}

pub fn gas_lamports(mode: &str, custom: Option<i64>) -> u64 {
    match mode {
        "turbo" => 7_500_000,
        "eco" => 500_000,
        "fast" => 2_000_000,
        _ => custom.unwrap_or(2_000_000).max(0) as u64,
    }
}

pub fn sol_to_lamports(sol: f64) -> u64 { (sol.max(0.0) * 1_000_000_000.0).round() as u64 }
pub fn raw_to_ui(raw: u64, decimals: u8) -> f64 { raw as f64 / 10_f64.powi(decimals as i32) }
