# Trojan Sol Bot Final Merge — Rust Telegram Solana Trading Bot

This is the merged build from the strict UI foundation plus the more functional trading modules. It is designed around webhook-mode Telegram handling, PostgreSQL, Redis, encrypted wallet custody, Jupiter swaps, JITO MEV bundle submission, Pump.fun websocket sniping/trenches, DCA, limit orders, watchlist, copy-trade configuration, and easy wallet export after SAP verification.

## Safety default

`LIVE_TRADING=false` by default. In this mode the bot runs, shows the exact Trojan-style screens, creates wallets/orders/configs, fetches token data, and returns dry-run transaction messages instead of broadcasting.

Enable `LIVE_TRADING=true` only after code review, a throwaway wallet test, RPC/JITO configuration, and an independent security audit.

## Quick start

```bash
cp .env.example .env
python3 scripts/generate_key.py
# paste the generated ENCRYPTION_KEY into .env
# set TELOXIDE_TOKEN and WEBHOOK_URL

docker compose up --build
```

For local webhook testing, expose the port with ngrok/cloudflared and set:

```env
WEBHOOK_URL=https://your-tunnel.example/webhook
WEBHOOK_ADDR=0.0.0.0:8443
```

## Production architecture

- Rust 2021, Tokio multi-thread runtime
- Teloxide webhook via Axum `/webhook`
- PostgreSQL 15+ via SQLx pool with 100 max connections
- Redis state/cache/rate limit with async ConnectionManager
- Reqwest pooled HTTP client
- Solana nonblocking RPC pool with round-robin and BOLT parallel broadcast
- Jupiter quote/swap VersionedTransaction signing
- JITO bundle submission with random tip account and tip transaction
- Pump.fun websocket worker for new-token/migration feed
- Redis 5-second token cache
- Redis 30 requests / 60 seconds per-user rate limit

## Implemented modules

1. Exact Trojan-style UI foundation: main menu, settings, buy, sell, wallets, security, positions, rewards, trenches, watchlist, copy trade, sniper, withdraw.
2. Wallet system: auto-create first wallet, add wallet, set active wallet, delete wallet, AES-GCM encrypted private key, SAP-protected base58 private-key export.
3. Trading: buy/sell via Jupiter, VersionedTransaction signing, optional JITO MEV bundle, optional BOLT multi-RPC raw broadcast, dry-run safety gate.
4. Meme/Pump.fun: Pump websocket listener updates Trenches cache and triggers active auto-snipers when live trading is enabled.
5. Orders: limit buy creation/worker, DCA creation/worker.
6. Portfolio: open position records after buys and partial/full sell position updates.
7. Security: bcrypt SAP, Telegram password-message deletion attempts, SAP required for export/withdraw/switch/delete.

## Wallet export

Path in Telegram:

`Settings → Wallets → Export 🔑 → enter SAP`

The export returns the Solana base58 private key. Never share it.

## Scaling notes

20k concurrent users requires a real production stack: HTTPS load balancer, enough app replicas, managed Postgres/Redis, premium low-latency Solana RPC, webhook retry monitoring, and queue/backpressure. This code includes the async webhook/state foundation and a trade semaphore (`MAX_PARALLEL_TRADES`) to prevent overload during spikes.

## Build commands

```bash
cargo fmt
cargo build --release
```

The ChatGPT sandbox used to package this project does not include `cargo`/`rustc`, so compile it on your server or in Docker.
