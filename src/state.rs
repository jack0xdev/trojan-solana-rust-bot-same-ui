use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
pub enum State {
    #[default]
    Idle,
    AwaitingBuyToken,
    AwaitingBuyAmountCustom { token_mint: String, mode: String },
    AwaitingBuySlippageCustom { token_mint: String, sol_amount: f64 },
    AwaitingLimitPrice { token_mint: String, sol_amount: f64 },
    AwaitingLimitExpiry { token_mint: String, sol_amount: f64, price: f64 },
    AwaitingDcaInterval { token_mint: String, sol_amount: f64 },
    AwaitingDcaDuration { token_mint: String, sol_amount: f64, interval: u64 },
    AwaitingDcaMinPrice { token_mint: String, sol_amount: f64, interval: u64, duration: Option<u64> },
    AwaitingDcaMaxPrice { token_mint: String, sol_amount: f64, interval: u64, duration: Option<u64>, min: Option<f64> },
    AwaitingCopyWalletAddress,
    AwaitingCopyMaxSol { target: String },
    AwaitingWatchlistToken,
    AwaitingWithdrawAddress { token: Option<String> },
    AwaitingWithdrawAmount { destination: String, token: Option<String> },
    AwaitingCustomFee,
    AwaitingCustomSlippage { side: String },
    AwaitingCustomBuyAmount { slot: u8 },
    AwaitingSapCreate,
    AwaitingSapCreateConfirm { hash: String },
    AwaitingSapVerify { action: String },
    AwaitingSapHintEdit,
    AwaitingReferralCodeUpdate,
    AwaitingReferralCodeSet,
}
