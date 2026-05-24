pub fn short_addr(addr: &str) -> String {
    if addr.len() <= 10 { return addr.to_string(); }
    format!("{}...{}", &addr[..4], &addr[addr.len()-4..])
}

pub fn money(value: f64) -> String {
    if value >= 1_000_000_000.0 {
        format!("${:.2}B", value / 1_000_000_000.0)
    } else if value >= 1_000_000.0 {
        format!("${:.2}M", value / 1_000_000.0)
    } else if value >= 1_000.0 {
        format!("${:.2}K", value / 1_000.0)
    } else {
        format!("${:.4}", value)
    }
}

pub fn bool_dot(v: bool) -> &'static str {
    if v { "🟢" } else { "🔴" }
}
