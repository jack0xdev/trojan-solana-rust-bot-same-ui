use rand::{distributions::Alphanumeric, Rng};
use sqlx::Row;
use uuid::Uuid;

use super::{models::*, Db};

impl Db {
    pub async fn ensure_user_defaults(&self, telegram_id: i64, username: Option<&str>, first_name: Option<&str>) -> anyhow::Result<()> {
        sqlx::query(
            r#"INSERT INTO users (telegram_id, username, first_name)
               VALUES ($1,$2,$3)
               ON CONFLICT (telegram_id) DO UPDATE SET username = COALESCE(EXCLUDED.username, users.username), first_name = COALESCE(EXCLUDED.first_name, users.first_name)"#,
        )
        .bind(telegram_id).bind(username).bind(first_name).execute(&self.pool).await?;
        sqlx::query("INSERT INTO settings (telegram_id) VALUES ($1) ON CONFLICT DO NOTHING").bind(telegram_id).execute(&self.pool).await?;
        let code = make_ref_code(telegram_id);
        sqlx::query("INSERT INTO rewards (telegram_id, referral_code) VALUES ($1,$2) ON CONFLICT DO NOTHING")
            .bind(telegram_id).bind(code).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn get_settings(&self, telegram_id: i64) -> anyhow::Result<Settings> {
        self.ensure_user_defaults(telegram_id, None, None).await?;
        Ok(sqlx::query_as::<_, Settings>("SELECT * FROM settings WHERE telegram_id = $1").bind(telegram_id).fetch_one(&self.pool).await?)
    }

    pub async fn toggle_setting(&self, telegram_id: i64, field: &str) -> anyhow::Result<Settings> {
        let allowed = ["mev_protect_buys", "mev_protect_sells", "auto_buy", "auto_sell", "confirm_trades", "pnl_cards", "chart_previews", "show_tokens", "sell_protection", "bolt_enabled"];
        if !allowed.contains(&field) { anyhow::bail!("unsupported setting field"); }
        let sql = format!("UPDATE settings SET {field}=NOT {field}, updated_at=NOW() WHERE telegram_id=$1 RETURNING *");
        Ok(sqlx::query_as::<_, Settings>(&sql).bind(telegram_id).fetch_one(&self.pool).await?)
    }

    pub async fn set_mode(&self, telegram_id: i64, mode: &str) -> anyhow::Result<Settings> {
        if !matches!(mode, "simple" | "advanced") { anyhow::bail!("invalid mode"); }
        Ok(sqlx::query_as::<_, Settings>("UPDATE settings SET mode=$2, updated_at=NOW() WHERE telegram_id=$1 RETURNING *").bind(telegram_id).bind(mode).fetch_one(&self.pool).await?)
    }

    pub async fn set_gas_mode(&self, telegram_id: i64, mode: &str) -> anyhow::Result<Settings> {
        if !matches!(mode, "fast" | "turbo" | "eco" | "custom") { anyhow::bail!("invalid gas mode"); }
        Ok(sqlx::query_as::<_, Settings>("UPDATE settings SET gas_mode=$2, updated_at=NOW() WHERE telegram_id=$1 RETURNING *").bind(telegram_id).bind(mode).fetch_one(&self.pool).await?)
    }

    pub async fn set_custom_fee_lamports(&self, telegram_id: i64, lamports: i64) -> anyhow::Result<Settings> {
        if lamports < 0 { anyhow::bail!("custom fee cannot be negative"); }
        Ok(sqlx::query_as::<_, Settings>("UPDATE settings SET custom_gas_lamports=$2, gas_mode='custom', updated_at=NOW() WHERE telegram_id=$1 RETURNING *").bind(telegram_id).bind(lamports).fetch_one(&self.pool).await?)
    }

    pub async fn set_slippage(&self, telegram_id: i64, side: &str, pct: f64) -> anyhow::Result<Settings> {
        if !(0.1..=99.0).contains(&pct) { anyhow::bail!("slippage must be between 0.1 and 99"); }
        let col = match side { "buy" => "slippage_buy", "sell" => "slippage_sell", _ => anyhow::bail!("invalid side") };
        let sql = format!("UPDATE settings SET {col}=$2, updated_at=NOW() WHERE telegram_id=$1 RETURNING *");
        Ok(sqlx::query_as::<_, Settings>(&sql).bind(telegram_id).bind(pct).fetch_one(&self.pool).await?)
    }

    pub async fn active_wallet(&self, telegram_id: i64) -> anyhow::Result<Option<Wallet>> {
        Ok(sqlx::query_as::<_, Wallet>("SELECT * FROM wallets WHERE telegram_id=$1 AND is_active=true ORDER BY wallet_index LIMIT 1").bind(telegram_id).fetch_optional(&self.pool).await?)
    }

    pub async fn list_wallets(&self, telegram_id: i64) -> anyhow::Result<Vec<Wallet>> {
        Ok(sqlx::query_as::<_, Wallet>("SELECT * FROM wallets WHERE telegram_id=$1 ORDER BY wallet_index").bind(telegram_id).fetch_all(&self.pool).await?)
    }

    pub async fn get_wallet_by_index(&self, telegram_id: i64, wallet_index: i16) -> anyhow::Result<Option<Wallet>> {
        Ok(sqlx::query_as::<_, Wallet>("SELECT * FROM wallets WHERE telegram_id=$1 AND wallet_index=$2").bind(telegram_id).bind(wallet_index).fetch_optional(&self.pool).await?)
    }

    pub async fn set_active_wallet(&self, telegram_id: i64, wallet_index: i16) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        let exists: Option<(i32,)> = sqlx::query_as("SELECT id FROM wallets WHERE telegram_id=$1 AND wallet_index=$2").bind(telegram_id).bind(wallet_index).fetch_optional(&mut *tx).await?;
        if exists.is_none() { anyhow::bail!("wallet not found"); }
        sqlx::query("UPDATE wallets SET is_active=false WHERE telegram_id=$1").bind(telegram_id).execute(&mut *tx).await?;
        sqlx::query("UPDATE wallets SET is_active=true WHERE telegram_id=$1 AND wallet_index=$2").bind(telegram_id).bind(wallet_index).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete_wallet(&self, telegram_id: i64, wallet_index: i16) -> anyhow::Result<()> {
        let wallets = self.list_wallets(telegram_id).await?;
        if wallets.len() <= 1 { anyhow::bail!("cannot delete the only wallet"); }
        let was_active = wallets.iter().any(|w| w.wallet_index == wallet_index && w.is_active);
        sqlx::query("DELETE FROM wallets WHERE telegram_id=$1 AND wallet_index=$2").bind(telegram_id).bind(wallet_index).execute(&self.pool).await?;
        if was_active {
            if let Some(next) = self.list_wallets(telegram_id).await?.into_iter().next() { self.set_active_wallet(telegram_id, next.wallet_index).await?; }
        }
        Ok(())
    }

    pub async fn insert_wallet(&self, telegram_id: i64, wallet_index: i16, address: &str, encrypted_privkey: &str, active: bool) -> anyhow::Result<Wallet> {
        let mut tx = self.pool.begin().await?;
        if active { sqlx::query("UPDATE wallets SET is_active=false WHERE telegram_id=$1").bind(telegram_id).execute(&mut *tx).await?; }
        let wallet = sqlx::query_as::<_, Wallet>(r#"INSERT INTO wallets (telegram_id, wallet_index, sol_address, encrypted_privkey, is_active) VALUES ($1,$2,$3,$4,$5) RETURNING *"#)
            .bind(telegram_id).bind(wallet_index).bind(address).bind(encrypted_privkey).bind(active).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Ok(wallet)
    }

    pub async fn next_wallet_index(&self, telegram_id: i64) -> anyhow::Result<i16> {
        let row = sqlx::query("SELECT COALESCE(MAX(wallet_index), -1) + 1 AS next FROM wallets WHERE telegram_id=$1").bind(telegram_id).fetch_one(&self.pool).await?;
        let n: i64 = row.try_get("next")?;
        Ok(n as i16)
    }

    pub async fn set_sap(&self, telegram_id: i64, sap_hash: &str, hint: Option<&str>) -> anyhow::Result<Settings> {
        self.ensure_user_defaults(telegram_id, None, None).await?;
        Ok(sqlx::query_as::<_, Settings>("UPDATE settings SET sap_bcrypt=$2, sap_hint=$3, updated_at=NOW() WHERE telegram_id=$1 RETURNING *").bind(telegram_id).bind(sap_hash).bind(hint).fetch_one(&self.pool).await?)
    }

    pub async fn clear_sap(&self, telegram_id: i64) -> anyhow::Result<Settings> {
        self.ensure_user_defaults(telegram_id, None, None).await?;
        Ok(sqlx::query_as::<_, Settings>("UPDATE settings SET sap_bcrypt=NULL, sap_hint=NULL, updated_at=NOW() WHERE telegram_id=$1 RETURNING *").bind(telegram_id).fetch_one(&self.pool).await?)
    }

    pub async fn list_positions(&self, telegram_id: i64) -> anyhow::Result<Vec<Position>> {
        Ok(sqlx::query_as::<_, Position>("SELECT * FROM positions WHERE telegram_id=$1 AND status='open' ORDER BY opened_at DESC LIMIT 50").bind(telegram_id).fetch_all(&self.pool).await?)
    }

    pub async fn open_position_for_token(&self, telegram_id: i64, mint: &str) -> anyhow::Result<Option<Position>> {
        Ok(sqlx::query_as::<_, Position>("SELECT * FROM positions WHERE telegram_id=$1 AND token_mint=$2 AND status='open' ORDER BY opened_at DESC LIMIT 1").bind(telegram_id).bind(mint).fetch_optional(&self.pool).await?)
    }

    pub async fn record_buy_position(&self, telegram_id: i64, wallet: &str, mint: &str, symbol: &str, name: &str, price_usd: f64, amount_tokens: f64, sol_spent: f64, sig: &str) -> anyhow::Result<()> {
        if amount_tokens <= 0.0 { return Ok(()); }
        if let Some(p) = self.open_position_for_token(telegram_id, mint).await? {
            let new_amount = p.amount_tokens + amount_tokens;
            let new_sol = p.sol_spent + sol_spent;
            let avg_price = if new_amount > 0.0 { ((p.buy_price_usd * p.amount_tokens) + (price_usd * amount_tokens)) / new_amount } else { price_usd };
            sqlx::query("UPDATE positions SET amount_tokens=$3, token_amount=$3, sol_spent=$4, buy_price_usd=$5, tx_signature=$6 WHERE id=$1 AND telegram_id=$2")
                .bind(p.id).bind(telegram_id).bind(new_amount).bind(new_sol).bind(avg_price).bind(sig).execute(&self.pool).await?;
        } else {
            sqlx::query("INSERT INTO positions (telegram_id, wallet_address, token_mint, token_symbol, token_name, buy_price_usd, amount_tokens, token_amount, sol_spent, tx_signature) VALUES ($1,$2,$3,$4,$5,$6,$7,$7,$8,$9)")
                .bind(telegram_id).bind(wallet).bind(mint).bind(symbol).bind(name).bind(price_usd).bind(amount_tokens).bind(sol_spent).bind(sig).execute(&self.pool).await?;
        }
        Ok(())
    }

    pub async fn record_sell_position(&self, telegram_id: i64, mint: &str, sold_tokens: f64, price_usd: f64, sol_received: f64) -> anyhow::Result<()> {
        if let Some(p) = self.open_position_for_token(telegram_id, mint).await? {
            let remaining = (p.amount_tokens - sold_tokens).max(0.0);
            if remaining <= p.amount_tokens * 0.0001 || sold_tokens >= p.amount_tokens {
                sqlx::query("UPDATE positions SET status='closed', closed_at=NOW(), close_price_usd=$3, realized_pnl_sol=$4 WHERE id=$1 AND telegram_id=$2")
                    .bind(p.id).bind(telegram_id).bind(price_usd).bind(sol_received - p.sol_spent).execute(&self.pool).await?;
            } else {
                let proportional_cost = p.sol_spent * (sold_tokens / p.amount_tokens).clamp(0.0, 1.0);
                sqlx::query("UPDATE positions SET amount_tokens=$3, token_amount=$3, sol_spent=$4 WHERE id=$1 AND telegram_id=$2")
                    .bind(p.id).bind(telegram_id).bind(remaining).bind((p.sol_spent - proportional_cost).max(0.0)).execute(&self.pool).await?;
            }
        }
        Ok(())
    }

    pub async fn get_rewards(&self, telegram_id: i64) -> anyhow::Result<Reward> {
        self.ensure_user_defaults(telegram_id, None, None).await?;
        Ok(sqlx::query_as::<_, Reward>("SELECT * FROM rewards WHERE telegram_id=$1").bind(telegram_id).fetch_one(&self.pool).await?)
    }

    pub async fn list_limit_orders(&self, telegram_id: i64) -> anyhow::Result<Vec<LimitOrder>> {
        Ok(sqlx::query_as::<_, LimitOrder>("SELECT id, telegram_id, wallet_address, token_mint, token_symbol, order_type, trigger_price_usd, amount_sol, amount_tokens, slippage_bps, status, expiry, created_at FROM limit_orders WHERE telegram_id=$1 AND status='active' ORDER BY created_at DESC LIMIT 25").bind(telegram_id).fetch_all(&self.pool).await?)
    }

    pub async fn active_limit_orders(&self, limit: i64) -> anyhow::Result<Vec<LimitOrder>> {
        Ok(sqlx::query_as::<_, LimitOrder>("SELECT id, telegram_id, wallet_address, token_mint, token_symbol, order_type, trigger_price_usd, amount_sol, amount_tokens, slippage_bps, status, expiry, created_at FROM limit_orders WHERE status='active' AND (expiry IS NULL OR expiry > NOW()) ORDER BY created_at ASC LIMIT $1").bind(limit).fetch_all(&self.pool).await?)
    }

    pub async fn create_limit_buy(&self, telegram_id: i64, wallet: &str, mint: &str, symbol: &str, trigger_price: f64, amount_sol: f64, slippage_bps: i32, expiry_hours: Option<i64>) -> anyhow::Result<Uuid> {
        let expiry_expr = expiry_hours.map(|h| chrono::Utc::now() + chrono::Duration::hours(h));
        let row = sqlx::query("INSERT INTO limit_orders (telegram_id, wallet_address, token_mint, token_symbol, order_type, trigger_price_usd, amount_sol, slippage_bps, expiry) VALUES ($1,$2,$3,$4,'buy',$5,$6,$7,$8) RETURNING id")
            .bind(telegram_id).bind(wallet).bind(mint).bind(symbol).bind(trigger_price).bind(amount_sol).bind(slippage_bps).bind(expiry_expr).fetch_one(&self.pool).await?;
        Ok(row.try_get("id")?)
    }

    pub async fn mark_limit_filled(&self, id: Uuid, status: &str) -> anyhow::Result<()> {
        let status = match status { "filled" | "cancelled" | "expired" | "active" => status, _ => "filled" };
        sqlx::query("UPDATE limit_orders SET status=$2, filled_at=CASE WHEN $2='filled' THEN NOW() ELSE filled_at END WHERE id=$1")
            .bind(id).bind(status).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn mark_limit_filled_with_sig(&self, id: Uuid, sig: &str) -> anyhow::Result<()> {
        sqlx::query("UPDATE limit_orders SET status='filled', filled_at=NOW(), fill_tx=$2 WHERE id=$1")
            .bind(id).bind(sig).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn cancel_limit_order(&self, telegram_id: i64, id: Uuid) -> anyhow::Result<()> {
        sqlx::query("UPDATE limit_orders SET status='cancelled' WHERE id=$1 AND telegram_id=$2 AND status='active'")
            .bind(id).bind(telegram_id).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn list_dca_orders(&self, telegram_id: i64) -> anyhow::Result<Vec<DcaOrder>> {
        Ok(sqlx::query_as::<_, DcaOrder>("SELECT id, telegram_id, wallet_address, token_mint, token_symbol, amount_per_interval_sol, interval_seconds, min_price_usd, max_price_usd, total_executions, max_executions, slippage_bps, next_execution_at, status FROM dca_orders WHERE telegram_id=$1 AND status='active' ORDER BY created_at DESC LIMIT 25").bind(telegram_id).fetch_all(&self.pool).await?)
    }

    pub async fn active_dca_due(&self, limit: i64) -> anyhow::Result<Vec<DcaOrder>> {
        Ok(sqlx::query_as::<_, DcaOrder>("SELECT id, telegram_id, wallet_address, token_mint, token_symbol, amount_per_interval_sol, interval_seconds, min_price_usd, max_price_usd, total_executions, max_executions, slippage_bps, next_execution_at, status FROM dca_orders WHERE status='active' AND next_execution_at <= NOW() ORDER BY next_execution_at ASC LIMIT $1").bind(limit).fetch_all(&self.pool).await?)
    }

    pub async fn create_dca(&self, telegram_id: i64, wallet: &str, mint: &str, symbol: &str, amount_sol: f64, interval_seconds: i32, max_exec: Option<i32>, slippage_bps: i32) -> anyhow::Result<Uuid> {
        let row = sqlx::query("INSERT INTO dca_orders (telegram_id, wallet_address, token_mint, token_symbol, amount_per_interval_sol, interval_seconds, max_executions, slippage_bps, next_execution_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,NOW()) RETURNING id")
            .bind(telegram_id).bind(wallet).bind(mint).bind(symbol).bind(amount_sol).bind(interval_seconds).bind(max_exec).bind(slippage_bps).fetch_one(&self.pool).await?;
        Ok(row.try_get("id")?)
    }

    pub async fn advance_dca(&self, id: Uuid, interval_seconds: i32, max_executions: Option<i32>, total_executions: i32) -> anyhow::Result<()> {
        let completed = max_executions.map(|m| total_executions + 1 >= m).unwrap_or(false);
        if completed {
            sqlx::query("UPDATE dca_orders SET status='completed', total_executions=total_executions+1 WHERE id=$1").bind(id).execute(&self.pool).await?;
        } else {
            sqlx::query("UPDATE dca_orders SET total_executions=total_executions+1, next_execution_at=NOW()+($2 || ' seconds')::INTERVAL WHERE id=$1")
                .bind(id).bind(interval_seconds).execute(&self.pool).await?;
        }
        Ok(())
    }

    pub async fn list_copy_trades(&self, telegram_id: i64) -> anyhow::Result<Vec<CopyTrade>> {
        Ok(sqlx::query_as::<_, CopyTrade>("SELECT * FROM copy_trades WHERE telegram_id=$1 ORDER BY created_at DESC LIMIT 25").bind(telegram_id).fetch_all(&self.pool).await?)
    }

    pub async fn active_copy_trades(&self) -> anyhow::Result<Vec<CopyTrade>> {
        Ok(sqlx::query_as::<_, CopyTrade>("SELECT * FROM copy_trades WHERE COALESCE(is_active, enabled, true)=true ORDER BY created_at DESC LIMIT 1000").fetch_all(&self.pool).await?)
    }

    pub async fn create_copy_trade(&self, telegram_id: i64, wallet: &str, target: &str, max_sol: f64) -> anyhow::Result<Uuid> {
        let row = sqlx::query("INSERT INTO copy_trades (telegram_id, wallet_address, target_wallet, max_sol_per_trade, max_sol, enabled, is_active) VALUES ($1,$2,$3,$4,$4,true,true) RETURNING id")
            .bind(telegram_id).bind(wallet).bind(target).bind(max_sol).fetch_one(&self.pool).await?;
        Ok(row.try_get("id")?)
    }

    pub async fn list_watchlist(&self, telegram_id: i64) -> anyhow::Result<Vec<WatchItem>> {
        Ok(sqlx::query_as::<_, WatchItem>("SELECT * FROM watchlist WHERE telegram_id=$1 ORDER BY added_at DESC LIMIT 50").bind(telegram_id).fetch_all(&self.pool).await?)
    }

    pub async fn add_watchlist(&self, telegram_id: i64, mint: &str, symbol: &str, name: &str) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO watchlist (telegram_id, token_mint, token_symbol, token_name) VALUES ($1,$2,$3,$4) ON CONFLICT (telegram_id, token_mint) DO UPDATE SET token_symbol=EXCLUDED.token_symbol, token_name=EXCLUDED.token_name")
            .bind(telegram_id).bind(mint).bind(symbol).bind(name).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn delete_watchlist(&self, telegram_id: i64, mint: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM watchlist WHERE telegram_id=$1 AND token_mint=$2").bind(telegram_id).bind(mint).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn list_snipers(&self, telegram_id: i64) -> anyhow::Result<Vec<SniperConfig>> {
        Ok(sqlx::query_as::<_, SniperConfig>("SELECT * FROM sniper_configs WHERE telegram_id=$1 ORDER BY created_at DESC LIMIT 25").bind(telegram_id).fetch_all(&self.pool).await?)
    }

    pub async fn active_auto_snipers(&self) -> anyhow::Result<Vec<SniperConfig>> {
        Ok(sqlx::query_as::<_, SniperConfig>("SELECT * FROM sniper_configs WHERE COALESCE(is_active, enabled, true)=true AND sniper_type='auto' LIMIT 5000").fetch_all(&self.pool).await?)
    }

    pub async fn upsert_sniper(&self, telegram_id: i64, wallet: &str, sniper_type: &str, amount_sol: f64, slippage_bps: i32) -> anyhow::Result<Uuid> {
        let existing: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM sniper_configs WHERE telegram_id=$1 AND wallet_address=$2 AND sniper_type=$3 LIMIT 1")
            .bind(telegram_id).bind(wallet).bind(sniper_type).fetch_optional(&self.pool).await?;
        if let Some((id,)) = existing {
            sqlx::query("UPDATE sniper_configs SET is_active=NOT COALESCE(is_active,false), enabled=NOT COALESCE(enabled,false), buy_amount_sol=$2, slippage_bps=$3 WHERE id=$1")
                .bind(id).bind(amount_sol).bind(slippage_bps).execute(&self.pool).await?;
            Ok(id)
        } else {
            let row = sqlx::query("INSERT INTO sniper_configs (telegram_id, wallet_address, sniper_type, buy_amount_sol, slippage_bps, enabled, is_active) VALUES ($1,$2,$3,$4,$5,true,true) RETURNING id")
                .bind(telegram_id).bind(wallet).bind(sniper_type).bind(amount_sol).bind(slippage_bps).fetch_one(&self.pool).await?;
            Ok(row.try_get("id")?)
        }
    }

    pub async fn set_referrer_code(&self, telegram_id: i64, code: &str) -> anyhow::Result<Settings> {
        self.ensure_user_defaults(telegram_id, None, None).await?;
        Ok(sqlx::query_as::<_, Settings>("UPDATE settings SET referrer_code=$2, updated_at=NOW() WHERE telegram_id=$1 RETURNING *")
            .bind(telegram_id).bind(code.trim()).fetch_one(&self.pool).await?)
    }

    pub async fn update_copy_trade_last_signature(&self, target_wallet: &str, signature: &str) -> anyhow::Result<()> {
        sqlx::query("UPDATE copy_trades SET last_signature=$2 WHERE target_wallet=$1")
            .bind(target_wallet).bind(signature).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn cancel_dca_order(&self, telegram_id: i64, id: Uuid) -> anyhow::Result<()> {
        sqlx::query("UPDATE dca_orders SET status='cancelled' WHERE id=$1 AND telegram_id=$2 AND status IN ('active','paused')")
            .bind(id).bind(telegram_id).execute(&self.pool).await?;
        Ok(())
    }

}

fn make_ref_code(telegram_id: i64) -> String {
    let suffix: String = rand::thread_rng().sample_iter(&Alphanumeric).take(6).map(char::from).collect();
    format!("R{}{}", telegram_id.abs() % 100000, suffix).to_uppercase()
}
