use aes_gcm::{aead::{Aead, KeyInit}, Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rand::RngCore;

pub fn encrypt_secret(key: &[u8; 32], plaintext: &[u8]) -> anyhow::Result<String> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| anyhow::anyhow!("invalid encryption key"))?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher.encrypt(nonce, plaintext).map_err(|_| anyhow::anyhow!("encryption failed"))?;
    Ok(format!("{}:{}", hex::encode(nonce_bytes), STANDARD.encode(ciphertext)))
}

pub fn decrypt_secret(key: &[u8; 32], stored: &str) -> anyhow::Result<Vec<u8>> {
    let (nonce_hex, ct_b64) = stored.split_once(':').ok_or_else(|| anyhow::anyhow!("bad encrypted secret format"))?;
    let nonce_bytes = hex::decode(nonce_hex)?;
    if nonce_bytes.len() != 12 { anyhow::bail!("bad nonce length"); }
    let ct = STANDARD.decode(ct_b64)?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| anyhow::anyhow!("invalid encryption key"))?;
    let plaintext = cipher.decrypt(Nonce::from_slice(&nonce_bytes), ct.as_ref()).map_err(|_| anyhow::anyhow!("decryption failed"))?;
    Ok(plaintext)
}

pub fn hash_sap(password: &str) -> anyhow::Result<String> {
    Ok(bcrypt::hash(password, bcrypt::DEFAULT_COST)?)
}

pub fn verify_sap(password: &str, hash: &str) -> anyhow::Result<bool> {
    Ok(bcrypt::verify(password, hash)?)
}
