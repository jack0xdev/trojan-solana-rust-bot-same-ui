use teloxide::types::{InlineKeyboardButton, InlineKeyboardMarkup};

use crate::{
    db::models::{CopyTrade, DcaOrder, LimitOrder, Position, Settings, SniperConfig, Wallet, WatchItem},
    utils::format::{bool_dot, short_addr},
};

fn cb(text: impl Into<String>, data: impl Into<String>) -> InlineKeyboardButton {
    InlineKeyboardButton::callback(text.into(), data.into())
}

fn mark(selected: bool) -> &'static str { if selected { " ✅" } else { "" } }

/// Trojan-on-Solana exact menu layout.
pub fn main_menu(mode: &str) -> InlineKeyboardMarkup {
    if mode == "simple" {
        return InlineKeyboardMarkup::new(vec![
            vec![cb("Buy", "buy:open"), cb("Sell", "sell:open")],
            vec![cb("Positions", "pos:open"), cb("Withdraw", "withdraw:menu")],
            vec![cb("Settings", "settings:open"), cb("Help", "help:open")],
            vec![cb("🔄 Refresh", "main:refresh")],
        ]);
    }

    InlineKeyboardMarkup::new(vec![
        vec![cb("Buy", "buy:open"), cb("Sell", "sell:open")],
        vec![cb("Positions", "pos:open"), cb("Limit Orders", "limit:list"), cb("DCA Orders", "dca:list")],
        vec![cb("Copy Trade", "copy:list"), cb("Sniper 🆕", "sniper:menu")],
        vec![cb("Trenches", "trenches:open"), cb("🎁 Rewards", "rewards:open"), cb("⭐ Watchlist", "watch:list")],
        vec![cb("Withdraw", "withdraw:menu"), cb("Settings", "settings:open")],
        vec![cb("Help", "help:open"), cb("🔄 Refresh", "main:refresh")],
    ])
}

/// Trojan settings layout from screenshots/spec.
pub fn settings(s: &Settings) -> InlineKeyboardMarkup {
    let fast = format!("{} Fast 💨", if s.gas_mode == "fast" { "✅" } else { "" }).trim().to_string();
    let turbo = format!("{} Turbo 🚀", if s.gas_mode == "turbo" { "✅" } else { "" }).trim().to_string();
    let custom = s
        .custom_gas_lamports
        .map(|v| format!("{} SOL (Custom) ✏️", lamports_to_sol(v)))
        .unwrap_or_else(|| "Custom Fee ✏️".to_string());
    let next_mode = if s.mode == "simple" { "Advanced Mode ➔" } else { "Simple Mode ➔" };
    let next_mode_data = if s.mode == "simple" { "settings:mode:advanced" } else { "settings:mode:simple" };

    InlineKeyboardMarkup::new(vec![
        vec![cb("← Back", "back:main"), cb("🇺🇸 English ✏️", "settings:lang")],
        vec![cb("Set Referrer", "settings:referrer")],
        vec![cb(fast, "settings:gas:fast"), cb(turbo, "settings:gas:turbo"), cb(custom, "settings:gas:custom")],
        vec![cb("Buy Settings", "settings:buysettings"), cb("Sell Settings", "settings:sellsettings")],
        vec![
            cb(format!("{} MEV Protect (Buys)", bool_dot(s.mev_protect_buys)), "settings:toggle:mev_protect_buys"),
            cb(format!("{} MEV Protect (Sells)", bool_dot(s.mev_protect_sells)), "settings:toggle:mev_protect_sells"),
        ],
        vec![
            cb(format!("{} Auto Buy", bool_dot(s.auto_buy)), "settings:toggle:auto_buy"),
            cb(format!("{} Auto Sell", bool_dot(s.auto_sell)), "settings:toggle:auto_sell"),
        ],
        vec![cb(format!("{} Confirm Trades", bool_dot(s.confirm_trades)), "settings:toggle:confirm_trades")],
        vec![
            cb(format!("{} PnL Cards", bool_dot(s.pnl_cards)), "settings:toggle:pnl_cards"),
            cb(format!("{} Chart Previews", bool_dot(s.chart_previews)), "settings:toggle:chart_previews"),
        ],
        vec![
            cb(format!("{} Show/Hide Tokens", bool_dot(s.show_tokens)), "settings:toggle:show_tokens"),
            cb("Wallets", "settings:wallets"),
        ],
        vec![
            cb("🔐 Account Security", "security:open"),
            cb(format!("{} Sell Protection", bool_dot(s.sell_protection)), "settings:toggle:sell_protection"),
        ],
        vec![cb(format!("⚡ BOLT ⚡ {}", bool_dot(s.bolt_enabled)), "settings:toggle:bolt_enabled")],
        vec![cb(next_mode, next_mode_data)],
    ])
}

fn lamports_to_sol(v: i64) -> String {
    format!("{:.6}", v as f64 / 1_000_000_000.0)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

pub fn buy_screen(mint: &str, selected_sol: f64, slippage_pct: f64) -> InlineKeyboardMarkup {
    let slip_bps = (slippage_pct * 100.0) as u16;
    InlineKeyboardMarkup::new(vec![
        vec![cb("← Back", "back:main"), cb("🔄 Refresh", format!("buy:amount:{mint}:{selected_sol}"))],
        vec![cb("W1 ✅", "settings:wallets"), cb("@ ✏️ Slippage", format!("buy:slippage:custom:{mint}:{selected_sol}"))],
        vec![cb("Swap ✅", "buy:mode:swap"), cb("Limit", format!("limit:create:{mint}")), cb("DCA", format!("dca:create:{mint}"))],
        vec![amount_btn(mint, selected_sol, 0.5), amount_btn(mint, selected_sol, 1.0), amount_btn(mint, selected_sol, 3.0)],
        vec![amount_btn(mint, selected_sol, 5.0), amount_btn(mint, selected_sol, 10.0), cb("X SOL ✏️", format!("buy:amount:custom:{mint}"))],
        vec![cb(format!("✅ {:.0}% Slip", slippage_pct), format!("buy:slippage:{slip_bps}:{mint}:{selected_sol}")), cb("X Slip ✏️", format!("buy:slippage:custom:{mint}:{selected_sol}"))],
        vec![cb("BUY", format!("buy:execute:{mint}:{selected_sol}:{slip_bps}"))],
    ])
}

pub fn limit_create_screen(mint: &str, selected_sol: f64, slippage_pct: f64) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![cb("← Back", format!("back:buy:{mint}")), cb("🔄 Refresh", format!("limit:create:{mint}"))],
        vec![cb("W1 ✅", "settings:wallets"), cb("@ ✏️ Slippage", format!("buy:slippage:custom:{mint}:{selected_sol}"))],
        vec![cb("Swap", format!("buy:token:{mint}")), cb("Limit ✅", format!("limit:create:{mint}")), cb("DCA", format!("dca:create:{mint}"))],
        vec![amount_btn(mint, selected_sol, 0.5), amount_btn(mint, selected_sol, 1.0), amount_btn(mint, selected_sol, 3.0)],
        vec![amount_btn(mint, selected_sol, 5.0), amount_btn(mint, selected_sol, 10.0), cb("X SOL ✏️", format!("buy:amount:custom:{mint}"))],
        vec![cb(format!("✅ {:.0}% Slip", slippage_pct), "noop"), cb("X Slip ✏️", format!("buy:slippage:custom:{mint}:{selected_sol}"))],
        vec![cb("✏️ Price", "limit:price:set"), cb("✏️ Schedule", "limit:schedule:set"), cb("✏️ Event", "limit:event:set")],
        vec![cb("CREATE ORDER", format!("limit:create:{mint}"))],
    ])
}

pub fn dca_create_screen(mint: &str, selected_sol: f64, slippage_pct: f64) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![cb("← Back", format!("back:buy:{mint}")), cb("🔄 Refresh", format!("dca:create:{mint}"))],
        vec![cb("W1 ✅", "settings:wallets"), cb("@ ✏️ Slippage", format!("buy:slippage:custom:{mint}:{selected_sol}"))],
        vec![cb("Swap", format!("buy:token:{mint}")), cb("Limit", format!("limit:create:{mint}")), cb("DCA ✅", format!("dca:create:{mint}"))],
        vec![amount_btn(mint, selected_sol, 0.5), amount_btn(mint, selected_sol, 1.0), amount_btn(mint, selected_sol, 3.0)],
        vec![amount_btn(mint, selected_sol, 5.0), amount_btn(mint, selected_sol, 10.0), cb("X SOL ✏️", format!("buy:amount:custom:{mint}"))],
        vec![cb("✏️ Interval", "dca:interval:set"), cb("✏️ Duration", "dca:duration:set")],
        vec![cb("✏️ Min Price", "dca:min:set"), cb("✏️ Max Price", "dca:max:set")],
        vec![cb("CREATE ORDER", format!("dca:create:{mint}"))],
    ])
}

fn amount_btn(mint: &str, selected: f64, amount: f64) -> InlineKeyboardButton {
    cb(format!("{} SOL{}", trim_float(amount), mark((selected - amount).abs() < 0.000_001)), format!("buy:amount:{mint}:{amount}"))
}

fn trim_float(v: f64) -> String {
    if (v.fract()).abs() < f64::EPSILON { format!("{}", v as i64) } else { format!("{:.3}", v).trim_end_matches('0').trim_end_matches('.').to_string() }
}

pub fn sell_screen(mint: &str, pct: u16, slippage_pct: f64) -> InlineKeyboardMarkup {
    let slip_bps = (slippage_pct * 100.0) as u16;
    InlineKeyboardMarkup::new(vec![
        vec![cb("← Back", "back:main"), cb("🔄 Refresh", format!("sell:open:{mint}"))],
        vec![sell_pct(mint, pct, 25), sell_pct(mint, pct, 50), sell_pct(mint, pct, 75), sell_pct(mint, pct, 100)],
        vec![cb("X% ✏️", format!("sell:pct:custom:{mint}"))],
        vec![cb(format!("✅ {:.0}% Slip", slippage_pct), format!("sell:slippage:{slip_bps}:{mint}:{pct}")), cb("X Slip ✏️", format!("sell:slippage:custom:{mint}:{pct}"))],
        vec![cb("SELL", format!("sell:execute:{mint}:{pct}:{slip_bps}"))],
    ])
}

fn sell_pct(mint: &str, selected: u16, pct: u16) -> InlineKeyboardButton {
    cb(format!("{}%{}", pct, mark(selected == pct)), format!("sell:pct:{pct}:{mint}"))
}

pub fn confirm_buy(mint: &str, amount: f64, slippage: u16) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![cb("✅ Confirm", format!("buy:confirm:{mint}:{amount}:{slippage}")), cb("❌ Cancel", "back:main")]])
}

pub fn confirm_sell(mint: &str, pct: u16, slippage: u16) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![cb("✅ Confirm", format!("sell:confirm:{mint}:{pct}:{slippage}")), cb("❌ Cancel", "back:main")]])
}

pub fn back_main() -> InlineKeyboardMarkup { InlineKeyboardMarkup::new(vec![vec![cb("← Back", "back:main")]]) }

pub fn wallets(wallets: &[Wallet]) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    for w in wallets {
        rows.push(vec![
            cb(format!("W{}: {}", w.wallet_index + 1, short_addr(&w.sol_address)), format!("wallets:select:{}", w.wallet_index)),
            cb(if w.is_active { "✅ Active" } else { "Set Active" }, format!("wallets:select:{}", w.wallet_index)),
            cb("Export 🔑", format!("wallets:export:{}", w.wallet_index)),
            cb("Delete", format!("wallets:delete:{}", w.wallet_index)),
        ]);
    }
    if wallets.len() < 10 { rows.push(vec![cb("+ Add Wallet", "wallets:add")]); }
    rows.push(vec![cb("← Back", "settings:open")]);
    InlineKeyboardMarkup::new(rows)
}

pub fn security(has_sap: bool) -> InlineKeyboardMarkup {
    if has_sap {
        InlineKeyboardMarkup::new(vec![vec![cb("Delete", "security:delete")], vec![cb("Edit Hint", "security:edithint")], vec![cb("← Back", "settings:open")]])
    } else {
        InlineKeyboardMarkup::new(vec![vec![cb("Create", "security:create")], vec![cb("← Back", "settings:open")]])
    }
}

pub fn positions(items: &[Position]) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    for p in items.iter().take(15) {
        rows.push(vec![
            cb("Sell 25%", format!("pos:sell:{}:25", p.token_mint)),
            cb("Sell 50%", format!("pos:sell:{}:50", p.token_mint)),
            cb("Sell 100%", format!("pos:sell:{}:100", p.token_mint)),
            cb("Set TP/SL", format!("pos:setsl:{}", p.token_mint)),
        ]);
    }
    rows.push(vec![cb("← Back", "back:main"), cb("🔄 Refresh", "pos:open")]);
    InlineKeyboardMarkup::new(rows)
}

pub fn limit_orders(items: &[LimitOrder]) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    for o in items.iter().take(10) { rows.push(vec![cb(format!("Cancel {}", short_addr(&o.id.to_string())), format!("limit:cancel:{}", o.id))]); }
    rows.push(vec![cb("← Back", "back:main"), cb("🔄 Refresh", "limit:list")]);
    InlineKeyboardMarkup::new(rows)
}

pub fn dca_orders(items: &[DcaOrder]) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    for o in items.iter().take(10) { rows.push(vec![cb(format!("Cancel {}", short_addr(&o.id.to_string())), format!("dca:cancel:{}", o.id))]); }
    rows.push(vec![cb("← Back", "back:main"), cb("🔄 Refresh", "dca:list")]);
    InlineKeyboardMarkup::new(rows)
}

pub fn copy_trade(items: &[CopyTrade]) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    for c in items.iter().take(10) {
        let status = if c.is_active.unwrap_or(true) { "🟢" } else { "🔴" };
        rows.push(vec![
            cb(format!("{} {}", status, short_addr(&c.target_wallet)), format!("copy:toggle:{}", c.id)),
            cb(if c.is_active.unwrap_or(true) { "⏸" } else { "▶️" }, format!("copy:toggle:{}", c.id)),
            cb("🗑️", format!("copy:delete:{}", c.id)),
        ]);
    }
    rows.push(vec![cb("+ New", "copy:new")]);
    rows.push(vec![cb("Resume All", "copy:resumeall")]);
    rows.push(vec![cb("← Back", "back:main")]);
    InlineKeyboardMarkup::new(rows)
}

pub fn sniper(items: &[SniperConfig]) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    for s in items.iter().take(10) {
        rows.push(vec![cb(format!("{} {} {:.3} SOL", if s.is_active.unwrap_or(true) { "🟢" } else { "🔴" }, s.sniper_type, s.buy_amount_sol), format!("sniper:toggle:{}", s.id))]);
    }
    rows.push(vec![cb("Auto Sniper", "sniper:auto"), cb("Migration Sniper", "sniper:migration")]);
    rows.push(vec![cb("← Back", "back:main")]);
    InlineKeyboardMarkup::new(rows)
}

pub fn watchlist(items: &[WatchItem]) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    for item in items.iter().take(15) {
        rows.push(vec![cb("View Chart", format!("watch:chart:{}", item.token_mint)), cb("Quick Buy", format!("watch:buy:{}", item.token_mint)), cb("Delete", format!("watch:delete:{}", item.token_mint))]);
    }
    rows.push(vec![cb("+ Add Token", "watch:add")]);
    rows.push(vec![cb("← Back", "back:main"), cb("🔄 Refresh", "watch:refresh")]);
    InlineKeyboardMarkup::new(rows)
}

pub fn trenches(tokens: &[(String, String)]) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    for (mint, symbol) in tokens.iter().take(8) { rows.push(vec![cb("Quick Buy ⚡", format!("trenches:buy:{mint}")), cb(format!("Chart 📊 ${symbol}"), format!("trenches:chart:{mint}"))]); }
    rows.push(vec![cb("📝", "trenches:filter:new"), cb("⚡", "trenches:filter:fast"), cb("✅", "trenches:filter:safe")]);
    rows.push(vec![cb("← Back", "back:main"), cb("🔄 Refresh", "trenches:refresh")]);
    InlineKeyboardMarkup::new(rows)
}

pub fn buy_settings(s: &Settings) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![cb(format!("Buy Slippage: {:.2}% ✏️", s.slippage_buy.unwrap_or(15.0)), "settings:buysettings")],
        vec![cb(format!("{} Auto Buy", bool_dot(s.auto_buy)), "settings:toggle:auto_buy")],
        vec![cb("← Back", "settings:open")],
    ])
}

pub fn sell_settings(s: &Settings) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![cb(format!("Sell Slippage: {:.2}% ✏️", s.slippage_sell.unwrap_or(15.0)), "settings:sellsettings")],
        vec![cb(format!("{} Auto Sell", bool_dot(s.auto_sell)), "settings:toggle:auto_sell")],
        vec![cb(format!("{} Sell Protection", bool_dot(s.sell_protection)), "settings:toggle:sell_protection")],
        vec![cb("← Back", "settings:open")],
    ])
}


pub fn rewards() -> InlineKeyboardMarkup { InlineKeyboardMarkup::new(vec![vec![cb("Close", "rewards:close")], vec![cb("Update Your Referral Link", "rewards:updatelink")]]) }

pub fn withdraw() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![cb("Withdraw SOL", "withdraw:sol")], vec![cb("← Back", "back:main")]])
}
