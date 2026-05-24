use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct User { pub telegram_id: i64, pub username: Option<String>, pub first_name: Option<String>, pub created_at: DateTime<Utc>, pub is_banned: bool }

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Wallet {
    pub id: i32,
    pub telegram_id: i64,
    pub wallet_index: i16,
    pub sol_address: String,
    pub encrypted_privkey: String,
    pub eth_address: Option<String>,
    pub encrypted_eth_privkey: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Settings {
    pub telegram_id: i64,
    pub mode: String,
    pub gas_mode: String,
    pub custom_gas_lamports: Option<i64>,
    pub mev_protect_buys: bool,
    pub mev_protect_sells: bool,
    pub auto_buy: bool,
    pub auto_sell: bool,
    pub auto_sell_tp_pct: Option<f64>,
    pub auto_sell_sl_pct: Option<f64>,
    pub confirm_trades: bool,
    pub pnl_cards: bool,
    pub chart_previews: bool,
    pub show_tokens: bool,
    pub sell_protection: bool,
    pub bolt_enabled: bool,
    pub buy_amounts: serde_json::Value,
    pub sell_percents: serde_json::Value,
    pub slippage_buy: Option<f64>,
    pub slippage_sell: Option<f64>,
    pub language: Option<String>,
    pub sap_bcrypt: Option<String>,
    pub sap_hint: Option<String>,
    pub referrer_code: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Position {
    pub id: Uuid,
    pub telegram_id: i64,
    pub wallet_address: String,
    pub token_mint: String,
    pub token_symbol: Option<String>,
    pub token_name: Option<String>,
    pub buy_price_usd: f64,
    pub amount_tokens: f64,
    pub sol_spent: f64,
    pub tx_signature: String,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub close_price_usd: Option<f64>,
    pub realized_pnl_sol: Option<f64>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Reward {
    pub telegram_id: i64,
    pub referral_code: String,
    pub referred_by_code: Option<String>,
    pub total_volume_usd: Option<f64>,
    pub gold_balance: Option<f64>,
    pub arena_rank: Option<String>,
    pub cashback_earned_sol: Option<f64>,
    pub referral_earned_sol: Option<f64>,
    pub total_paid_sol: Option<f64>,
    pub users_referred_direct: Option<i32>,
    pub users_referred_indirect: Option<i32>,
    pub rewards_wallet: Option<String>,
    pub last_payout: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct LimitOrder {
    pub id: Uuid,
    pub telegram_id: i64,
    pub wallet_address: String,
    pub token_mint: String,
    pub token_symbol: Option<String>,
    pub order_type: String,
    pub trigger_price_usd: f64,
    pub amount_sol: Option<f64>,
    pub amount_tokens: Option<f64>,
    pub slippage_bps: Option<i32>,
    pub status: String,
    pub expiry: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct DcaOrder {
    pub id: Uuid,
    pub telegram_id: i64,
    pub wallet_address: String,
    pub token_mint: String,
    pub token_symbol: Option<String>,
    pub amount_per_interval_sol: f64,
    pub interval_seconds: i32,
    pub min_price_usd: Option<f64>,
    pub max_price_usd: Option<f64>,
    pub total_executions: Option<i32>,
    pub max_executions: Option<i32>,
    pub slippage_bps: Option<i32>,
    pub next_execution_at: DateTime<Utc>,
    pub status: String,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct CopyTrade {
    pub id: Uuid,
    pub telegram_id: i64,
    pub wallet_address: String,
    pub target_wallet: String,
    pub target_label: Option<String>,
    pub max_sol_per_trade: f64,
    pub min_mc_usd: Option<f64>,
    pub max_mc_usd: Option<f64>,
    pub min_liquidity_usd: Option<f64>,
    pub copy_sells: Option<bool>,
    pub is_active: Option<bool>,
    pub total_trades: Option<i32>,
    pub last_signature: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct WatchItem {
    pub telegram_id: i64,
    pub token_mint: String,
    pub token_symbol: Option<String>,
    pub token_name: Option<String>,
    pub added_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SniperConfig {
    pub id: Uuid,
    pub telegram_id: i64,
    pub wallet_address: String,
    pub sniper_type: String,
    pub buy_amount_sol: f64,
    pub slippage_bps: Option<i32>,
    pub min_liquidity_sol: Option<f64>,
    pub max_buy_tax: Option<i32>,
    pub max_sell_tax: Option<i32>,
    pub block_honeypots: Option<bool>,
    pub is_active: Option<bool>,
    pub enabled: Option<bool>,
    pub created_at: DateTime<Utc>,
}
