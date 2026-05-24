use bip39::{Language, Mnemonic};
use solana_sdk::{pubkey::Pubkey, signature::{keypair_from_seed_phrase_and_passphrase, Keypair, Signer}};

use crate::crypto;

pub struct GeneratedWallet {
    pub address: String,
    pub encrypted_keypair: String,
}

pub fn generate_encrypted_wallet(encryption_key: &[u8; 32]) -> anyhow::Result<GeneratedWallet> {
    let mnemonic = Mnemonic::generate_in(Language::English, 12)?;
    let phrase = mnemonic.to_string();
    let keypair = keypair_from_seed_phrase_and_passphrase(&phrase, "").map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let address = keypair.pubkey().to_string();
    let bytes = keypair.to_bytes();
    let encrypted_keypair = crypto::encrypt_secret(encryption_key, &bytes)?;
    Ok(GeneratedWallet { address, encrypted_keypair })
}

pub fn decrypt_keypair(encryption_key: &[u8; 32], encrypted: &str) -> anyhow::Result<Keypair> {
    let bytes = crypto::decrypt_secret(encryption_key, encrypted)?;
    let arr: [u8; 64] = bytes.as_slice().try_into().map_err(|_| anyhow::anyhow!("bad keypair length"))?;
    Ok(Keypair::from_bytes(&arr)?)
}

pub fn validate_pubkey(s: &str) -> bool { s.parse::<Pubkey>().is_ok() }

pub fn export_keypair_base58(encryption_key: &[u8; 32], encrypted: &str) -> anyhow::Result<String> {
    let keypair = decrypt_keypair(encryption_key, encrypted)?;
    Ok(bs58::encode(keypair.to_bytes()).into_string())
}
