use anyhow::{anyhow, Context};

#[derive(Debug, Clone)]
pub struct Config {
    pub teloxide_token: String,
    pub webhook_url: String,
    pub webhook_addr: String,
    pub database_url: String,
    pub redis_url: String,
    pub solana_rpc_url: String,
    pub solana_rpc_url_2: String,
    pub solana_rpc_url_3: String,
    pub jito_block_engine_url: String,
    pub jupiter_api_url: String,
    pub encryption_key_hex: String,
    pub bot_fee_wallet: String,
    pub bot_fee_bps: u16,
    pub pump_fun_ws_url: String,
    pub dexscreener_api: String,
    pub birdeye_api_key: Option<String>,
    pub birdeye_api_url: String,
    pub live_trading: bool,
    pub max_parallel_trades: usize,
    pub default_buy_sol: f64,
    pub sniper_min_liquidity_usd: f64,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            teloxide_token: required("TELOXIDE_TOKEN")?,
            webhook_url: required("WEBHOOK_URL")?,
            webhook_addr: std::env::var("WEBHOOK_ADDR").unwrap_or_else(|_| "0.0.0.0:8443".to_string()),
            database_url: required("DATABASE_URL")?,
            redis_url: required("REDIS_URL")?,
            solana_rpc_url: required("SOLANA_RPC_URL")?,
            solana_rpc_url_2: std::env::var("SOLANA_RPC_URL_2").unwrap_or_default(),
            solana_rpc_url_3: std::env::var("SOLANA_RPC_URL_3").unwrap_or_default(),
            jito_block_engine_url: std::env::var("JITO_BLOCK_ENGINE_URL").unwrap_or_else(|_| "https://mainnet.block-engine.jito.wtf".to_string()),
            jupiter_api_url: std::env::var("JUPITER_API_URL").unwrap_or_else(|_| "https://quote-api.jup.ag/v6".to_string()),
            encryption_key_hex: required("ENCRYPTION_KEY")?,
            bot_fee_wallet: std::env::var("BOT_FEE_WALLET").unwrap_or_default(),
            bot_fee_bps: std::env::var("BOT_FEE_BPS").unwrap_or_else(|_| "100".into()).parse().context("BOT_FEE_BPS invalid")?,
            pump_fun_ws_url: std::env::var("PUMP_FUN_WS_URL").unwrap_or_else(|_| "wss://pumpportal.fun/api/data".to_string()),
            dexscreener_api: std::env::var("DEXSCREENER_API").unwrap_or_else(|_| "https://api.dexscreener.com/latest/dex".to_string()),
            birdeye_api_key: std::env::var("BIRDEYE_API_KEY").ok().filter(|s| !s.is_empty()),
            birdeye_api_url: std::env::var("BIRDEYE_API_URL").unwrap_or_else(|_| "https://public-api.birdeye.so".to_string()),
            live_trading: std::env::var("LIVE_TRADING").unwrap_or_else(|_| "false".into()).eq_ignore_ascii_case("true"),
            max_parallel_trades: std::env::var("MAX_PARALLEL_TRADES").unwrap_or_else(|_| "512".into()).parse().context("MAX_PARALLEL_TRADES invalid")?,
            default_buy_sol: std::env::var("DEFAULT_BUY_SOL").unwrap_or_else(|_| "0.05".into()).parse().context("DEFAULT_BUY_SOL invalid")?,
            sniper_min_liquidity_usd: std::env::var("SNIPER_MIN_LIQUIDITY_USD").unwrap_or_else(|_| "10000".into()).parse().context("SNIPER_MIN_LIQUIDITY_USD invalid")?,
        })
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        if self.teloxide_token.contains("replace_me") || self.teloxide_token.trim().is_empty() {
            return Err(anyhow!("TELOXIDE_TOKEN is required"));
        }
        let key = hex::decode(&self.encryption_key_hex).context("ENCRYPTION_KEY must be hex")?;
        if key.len() != 32 {
            return Err(anyhow!("ENCRYPTION_KEY must decode to exactly 32 bytes"));
        }
        if self.bot_fee_bps > 1000 {
            return Err(anyhow!("BOT_FEE_BPS must be <= 1000"));
        }
        if self.rpc_urls().is_empty() {
            return Err(anyhow!("at least one SOLANA_RPC_URL is required"));
        }
        Ok(())
    }

    pub fn encryption_key(&self) -> anyhow::Result<[u8; 32]> {
        let bytes = hex::decode(&self.encryption_key_hex)?;
        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        Ok(key)
    }

    pub fn rpc_urls(&self) -> Vec<String> {
        [&self.solana_rpc_url, &self.solana_rpc_url_2, &self.solana_rpc_url_3]
            .iter()
            .filter(|s| !s.trim().is_empty())
            .map(|s| (*s).clone())
            .collect()
    }
}

fn required(name: &str) -> anyhow::Result<String> {
    let v = std::env::var(name).with_context(|| format!("missing {name}"))?;
    if v.trim().is_empty() { Err(anyhow!("{name} cannot be empty")) } else { Ok(v) }
}
