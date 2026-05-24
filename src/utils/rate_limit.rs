use crate::cache::Cache;

pub async fn check(cache: &Cache, telegram_id: i64) -> anyhow::Result<bool> {
    cache.check_rate_limit(telegram_id, 30, 60).await
}
