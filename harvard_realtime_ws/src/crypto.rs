// src/crypto.rs

use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use base64::{engine::general_purpose, Engine as _};
use rand::RngCore;

// ==========================================
// 1. ENCRYPTION (Taala Lagana)
// ==========================================
// Yeh function text lega, aur ek khufiya (encrypted) Base64 string wapas karega
pub fn encrypt_message(plain_text: &str, secret_key: &str) -> Result<String, String> {
    // 1. Key (Chabi) ko tayar karna (AES ko 32 bytes ki chabi chahiye hoti hai)
    let key = Key::<Aes256Gcm>::from_slice(secret_key.as_bytes());
    let cipher = Aes256Gcm::new(key);

    // 2. Nonce banana (Yeh ek random kachra hai jo har message ko unique banata hai)
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng); // 12 bytes ka random number

    // 3. Taala lagana (Encrypt karna)
    let cipher_text = cipher
        .encrypt(&nonce, plain_text.as_bytes())
        .map_err(|e| format!("Encryption fail ho gayi: {}", e))?;

    // 4. Nonce aur Encrypted Text ko jor kar Base64 mein badalna taake DB mein save ho sake
    let mut combined_data = nonce.to_vec();
    combined_data.extend_from_slice(&cipher_text);

    let final_base64 = general_purpose::STANDARD.encode(combined_data);
    Ok(final_base64)
}

// ==========================================
// 2. DECRYPTION (Taala Kholna)
// ==========================================
// Yeh function encrypted Base64 lega, aur wapas asli text dega
pub fn decrypt_message(encrypted_base64: &str, secret_key: &str) -> Result<String, String> {
    // 1. Base64 ko wapas Bytes mein badalna
    let combined_data = general_purpose::STANDARD
        .decode(encrypted_base64)
        .map_err(|e| format!("Base64 decode fail: {}", e))?;

    // Agar data boht chota hai toh error de do
    if combined_data.len() < 12 {
        return Err("Data boht chota hai, yeh encrypted nahi lagta!".to_string());
    }

    // 2. Data mein se Nonce (shuru ke 12 bytes) aur Asal Encrypted Text ko alag karna
    let (nonce_bytes, cipher_text) = combined_data.split_at(12);
    let nonce = Nonce::from_slice(nonce_bytes);

    // 3. Chabi tayar karna
    let key = Key::<Aes256Gcm>::from_slice(secret_key.as_bytes());
    let cipher = Aes256Gcm::new(key);

    // 4. Taala kholna (Decrypt karna)
    let plain_text_bytes = cipher
        .decrypt(nonce, cipher_text)
        .map_err(|e| format!("Decryption fail (Shayad chabi ghalat hai): {}", e))?;

    // 5. Bytes ko wapas String mein badalna
    let plain_text = String::from_utf8(plain_text_bytes)
        .map_err(|e| format!("Text ko parhne mein masla: {}", e))?;

    Ok(plain_text)
}