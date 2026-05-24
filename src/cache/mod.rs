use redis::{aio::ConnectionManager, AsyncCommands};

use crate::state::State;

#[derive(Clone)]
pub struct Cache {
    manager: ConnectionManager,
}

impl Cache {
    pub async fn connect(redis_url: &str) -> anyhow::Result<Self> {
        let client = redis::Client::open(redis_url)?;
        let manager = ConnectionManager::new(client).await?;
        Ok(Self { manager })
    }

    pub async fn check_rate_limit(&self, telegram_id: i64, max: i64, window_secs: usize) -> anyhow::Result<bool> {
        let mut con = self.manager.clone();
        let key = format!("ratelimit:{telegram_id}");
        let count: i64 = con.incr(&key, 1).await?;
        if count == 1 {
            let _: () = con.expire(&key, window_secs).await?;
        }
        Ok(count <= max)
    }

    pub async fn get_state(&self, telegram_id: i64) -> anyhow::Result<State> {
        let mut con = self.manager.clone();
        let key = format!("state:{telegram_id}");
        let val: Option<String> = con.get(key).await?;
        Ok(match val {
            Some(v) => serde_json::from_str(&v).unwrap_or_default(),
            None => State::Idle,
        })
    }

    pub async fn set_state(&self, telegram_id: i64, state: &State) -> anyhow::Result<()> {
        let mut con = self.manager.clone();
        let key = format!("state:{telegram_id}");
        let val = serde_json::to_string(state)?;
        let _: () = con.set_ex(key, val, 60 * 60 * 24).await?;
        Ok(())
    }

    pub async fn clear_state(&self, telegram_id: i64) -> anyhow::Result<()> {
        let mut con = self.manager.clone();
        let key = format!("state:{telegram_id}");
        let _: () = con.del(key).await?;
        Ok(())
    }

    pub async fn get_json<T: serde::de::DeserializeOwned>(&self, key: &str) -> anyhow::Result<Option<T>> {
        let mut con = self.manager.clone();
        let val: Option<String> = con.get(key).await?;
        Ok(match val { Some(v) => Some(serde_json::from_str(&v)?), None => None })
    }

    pub async fn set_json<T: serde::Serialize>(&self, key: &str, value: &T, ttl_secs: usize) -> anyhow::Result<()> {
        let mut con = self.manager.clone();
        let val = serde_json::to_string(value)?;
        let _: () = con.set_ex(key, val, ttl_secs).await?;
        Ok(())
    }

    pub async fn set_str(&self, key: &str, value: &str, ttl_secs: usize) -> anyhow::Result<()> {
        let mut con = self.manager.clone();
        let _: () = con.set_ex(key, value, ttl_secs).await?;
        Ok(())
    }

    pub async fn get_str(&self, key: &str) -> anyhow::Result<Option<String>> {
        let mut con = self.manager.clone();
        Ok(con.get(key).await?)
    }
    pub async fn del(&self, key: &str) -> anyhow::Result<()> {
        let mut con = self.manager.clone();
        let _: () = con.del(key).await?;
        Ok(())
    }
}
