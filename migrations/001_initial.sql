CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE IF NOT EXISTS users (
    telegram_id BIGINT PRIMARY KEY,
    username TEXT,
    first_name TEXT,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    is_banned BOOLEAN DEFAULT FALSE
);

CREATE TABLE IF NOT EXISTS wallets (
    id SERIAL PRIMARY KEY,
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    wallet_index SMALLINT NOT NULL DEFAULT 0,
    sol_address TEXT NOT NULL,
    encrypted_privkey TEXT NOT NULL,
    eth_address TEXT,
    encrypted_eth_privkey TEXT,
    is_active BOOLEAN DEFAULT FALSE,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(telegram_id, wallet_index)
);

CREATE TABLE IF NOT EXISTS settings (
    telegram_id BIGINT PRIMARY KEY REFERENCES users(telegram_id) ON DELETE CASCADE,
    mode TEXT NOT NULL DEFAULT 'advanced',
    gas_mode TEXT NOT NULL DEFAULT 'fast',
    custom_gas_lamports BIGINT,
    mev_protect_buys BOOLEAN DEFAULT FALSE,
    mev_protect_sells BOOLEAN DEFAULT FALSE,
    auto_buy BOOLEAN DEFAULT FALSE,
    auto_sell BOOLEAN DEFAULT FALSE,
    auto_sell_tp_pct FLOAT DEFAULT 100.0,
    auto_sell_sl_pct FLOAT DEFAULT 20.0,
    confirm_trades BOOLEAN DEFAULT FALSE,
    pnl_cards BOOLEAN DEFAULT FALSE,
    chart_previews BOOLEAN DEFAULT FALSE,
    show_tokens BOOLEAN DEFAULT TRUE,
    sell_protection BOOLEAN DEFAULT FALSE,
    bolt_enabled BOOLEAN DEFAULT TRUE,
    buy_amounts JSONB DEFAULT '[0.5,1.0,3.0,5.0,10.0]',
    sell_percents JSONB DEFAULT '[25,50,75,100]',
    slippage_buy FLOAT DEFAULT 15.0,
    slippage_sell FLOAT DEFAULT 15.0,
    language TEXT DEFAULT 'en',
    sap_bcrypt TEXT,
    sap_hint TEXT,
    referrer_code TEXT,
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS limit_orders (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    wallet_address TEXT NOT NULL,
    token_mint TEXT NOT NULL,
    token_symbol TEXT,
    order_type TEXT NOT NULL CHECK (order_type IN ('buy','sell','tp','sl')),
    trigger_price_usd FLOAT NOT NULL,
    amount_sol FLOAT,
    amount_tokens FLOAT,
    slippage_bps INT DEFAULT 1500,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','filled','cancelled','expired')),
    expiry TIMESTAMPTZ,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    filled_at TIMESTAMPTZ,
    fill_tx TEXT
);
CREATE INDEX IF NOT EXISTS idx_limit_orders_active ON limit_orders(status) WHERE status = 'active';
CREATE INDEX IF NOT EXISTS idx_limit_orders_token ON limit_orders(token_mint) WHERE status = 'active';

CREATE TABLE IF NOT EXISTS dca_orders (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    wallet_address TEXT NOT NULL,
    token_mint TEXT NOT NULL,
    token_symbol TEXT,
    amount_per_interval_sol FLOAT NOT NULL,
    interval_seconds INT NOT NULL,
    min_price_usd FLOAT,
    max_price_usd FLOAT,
    total_executions INT DEFAULT 0,
    max_executions INT,
    slippage_bps INT DEFAULT 1500,
    next_execution TIMESTAMPTZ DEFAULT NOW(),
    next_execution_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    end_time TIMESTAMPTZ,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','paused','completed','cancelled')),
    created_at TIMESTAMPTZ DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_dca_next ON dca_orders(next_execution_at) WHERE status = 'active';

CREATE TABLE IF NOT EXISTS copy_trades (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    wallet_address TEXT NOT NULL,
    target_wallet TEXT NOT NULL,
    target_label TEXT,
    max_sol_per_trade FLOAT NOT NULL DEFAULT 0.1,
    max_sol FLOAT NOT NULL DEFAULT 0.1,
    min_mc_usd FLOAT,
    max_mc_usd FLOAT,
    min_liquidity_usd FLOAT,
    copy_sells BOOLEAN DEFAULT TRUE,
    is_active BOOLEAN DEFAULT TRUE,
    enabled BOOLEAN DEFAULT TRUE,
    total_trades INT DEFAULT 0,
    last_signature TEXT,
    created_at TIMESTAMPTZ DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_copy_target ON copy_trades(target_wallet) WHERE is_active = TRUE;

CREATE TABLE IF NOT EXISTS watchlist (
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    token_mint TEXT NOT NULL,
    token_symbol TEXT,
    token_name TEXT,
    added_at TIMESTAMPTZ DEFAULT NOW(),
    PRIMARY KEY (telegram_id, token_mint)
);

CREATE TABLE IF NOT EXISTS rewards (
    telegram_id BIGINT PRIMARY KEY REFERENCES users(telegram_id) ON DELETE CASCADE,
    referral_code TEXT UNIQUE NOT NULL,
    referred_by_code TEXT,
    total_volume_usd FLOAT DEFAULT 0,
    gold_balance FLOAT DEFAULT 0,
    arena_rank TEXT DEFAULT 'degen',
    cashback_earned_sol FLOAT DEFAULT 0,
    referral_earned_sol FLOAT DEFAULT 0,
    total_paid_sol FLOAT DEFAULT 0,
    users_referred_direct INT DEFAULT 0,
    users_referred_indirect INT DEFAULT 0,
    rewards_wallet TEXT,
    last_payout TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS positions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    wallet_address TEXT NOT NULL,
    token_mint TEXT NOT NULL,
    token_symbol TEXT,
    token_name TEXT,
    buy_price_usd FLOAT NOT NULL,
    amount_tokens FLOAT NOT NULL,
    sol_spent FLOAT NOT NULL,
    tx_signature TEXT NOT NULL,
    opened_at TIMESTAMPTZ DEFAULT NOW(),
    closed_at TIMESTAMPTZ,
    close_price_usd FLOAT,
    realized_pnl_sol FLOAT,
    status TEXT DEFAULT 'open' CHECK (status IN ('open','closed'))
);
CREATE INDEX IF NOT EXISTS idx_positions_open ON positions(telegram_id, status) WHERE status = 'open';

CREATE TABLE IF NOT EXISTS sniper_configs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    wallet_address TEXT NOT NULL,
    sniper_type TEXT NOT NULL CHECK (sniper_type IN ('auto','migration')),
    buy_amount_sol FLOAT NOT NULL DEFAULT 0.1,
    slippage_bps INT DEFAULT 1500,
    min_liquidity_sol FLOAT DEFAULT 1.0,
    max_buy_tax INT DEFAULT 10,
    max_sell_tax INT DEFAULT 10,
    block_honeypots BOOLEAN DEFAULT TRUE,
    is_active BOOLEAN DEFAULT TRUE,
    enabled BOOLEAN DEFAULT TRUE,
    created_at TIMESTAMPTZ DEFAULT NOW()
);


-- Compatibility columns for deployments that already created an earlier schema.
ALTER TABLE dca_orders ADD COLUMN IF NOT EXISTS slippage_bps INT DEFAULT 1500;
ALTER TABLE dca_orders ADD COLUMN IF NOT EXISTS next_execution_at TIMESTAMPTZ DEFAULT NOW();
UPDATE dca_orders SET next_execution_at = COALESCE(next_execution_at, next_execution, NOW());
ALTER TABLE copy_trades ADD COLUMN IF NOT EXISTS max_sol FLOAT DEFAULT 0.1;
ALTER TABLE copy_trades ADD COLUMN IF NOT EXISTS enabled BOOLEAN DEFAULT TRUE;
ALTER TABLE copy_trades ADD COLUMN IF NOT EXISTS last_signature TEXT;
ALTER TABLE sniper_configs ADD COLUMN IF NOT EXISTS enabled BOOLEAN DEFAULT TRUE;
ALTER TABLE positions ADD COLUMN IF NOT EXISTS token_amount FLOAT;
UPDATE positions SET token_amount = COALESCE(token_amount, amount_tokens);

CREATE TABLE IF NOT EXISTS trade_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    wallet_address TEXT NOT NULL,
    side TEXT NOT NULL CHECK (side IN ('buy','sell','copy_buy','copy_sell','dca','limit','sniper')),
    input_mint TEXT,
    output_mint TEXT,
    amount_in_raw TEXT,
    amount_out_raw TEXT,
    amount_sol FLOAT,
    slippage_bps INT,
    tx_signature TEXT,
    status TEXT NOT NULL DEFAULT 'submitted',
    error_message TEXT,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS withdrawals (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    wallet_address TEXT NOT NULL,
    destination TEXT NOT NULL,
    token_mint TEXT,
    amount FLOAT NOT NULL,
    tx_signature TEXT,
    status TEXT NOT NULL DEFAULT 'requested',
    created_at TIMESTAMPTZ DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS sap_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    telegram_id BIGINT NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    action TEXT NOT NULL,
    success BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ DEFAULT NOW()
);
