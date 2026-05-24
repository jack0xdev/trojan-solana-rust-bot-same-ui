use std::sync::atomic::{AtomicUsize, Ordering};

use futures_util::future::join_all;
use solana_client::{nonblocking::rpc_client::RpcClient, rpc_config::RpcSendTransactionConfig};
use solana_sdk::{commitment_config::CommitmentConfig, pubkey::Pubkey, signature::Signature};

#[derive(Debug)]
pub struct RpcPool {
    urls: Vec<String>,
    cursor: AtomicUsize,
}

impl Clone for RpcPool {
    fn clone(&self) -> Self {
        Self { urls: self.urls.clone(), cursor: AtomicUsize::new(self.cursor.load(Ordering::Relaxed)) }
    }
}

impl RpcPool {
    pub fn new(urls: Vec<String>) -> Self { Self { urls, cursor: AtomicUsize::new(0) } }

    pub fn client(&self) -> RpcClient {
        let idx = self.cursor.fetch_add(1, Ordering::Relaxed) % self.urls.len().max(1);
        let url = self.urls.get(idx).cloned().unwrap_or_else(|| "https://api.mainnet-beta.solana.com".to_string());
        RpcClient::new_with_commitment(url, CommitmentConfig::confirmed())
    }

    pub fn clients(&self) -> Vec<RpcClient> {
        if self.urls.is_empty() { return vec![self.client()]; }
        self.urls.iter().map(|u| RpcClient::new_with_commitment(u.clone(), CommitmentConfig::confirmed())).collect()
    }

    pub async fn send_raw_fast(&self, tx: Vec<u8>) -> anyhow::Result<Signature> {
        let client = self.client();
        Ok(client
            .send_raw_transaction_with_config(&tx, RpcSendTransactionConfig { skip_preflight: true, ..RpcSendTransactionConfig::default() })
            .await?)
    }

    pub async fn send_raw_bolt(&self, tx: Vec<u8>) -> anyhow::Result<Signature> {
        let cfg = RpcSendTransactionConfig { skip_preflight: true, ..RpcSendTransactionConfig::default() };
        let futures = self.clients().into_iter().map(|c| {
            let bytes = tx.clone();
            let cfg = cfg.clone();
            async move { c.send_raw_transaction_with_config(&bytes, cfg).await }
        });
        let results = join_all(futures).await;
        let mut last_err: Option<anyhow::Error> = None;
        for r in results {
            match r {
                Ok(sig) => return Ok(sig),
                Err(e) => last_err = Some(anyhow::anyhow!(e)),
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no RPC endpoints available")))
    }

    pub async fn sol_balance(&self, owner: &str) -> anyhow::Result<f64> {
        let pubkey = owner.parse::<Pubkey>()?;
        let lamports = self.client().get_balance(&pubkey).await?;
        Ok(lamports as f64 / 1_000_000_000.0)
    }
}
