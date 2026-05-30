// src/socket.rs

use axum::{
    extract::{ws::{Message, WebSocket, WebSocketUpgrade}, State},
    response::Response,
};
use tracing::{info, error};
use serde::{Deserialize, Serialize};
use tokio::fs::{File, create_dir_all};
use tokio::io::AsyncWriteExt;
use base64::{Engine as _, engine::general_purpose};
use uuid::Uuid;
use tokio::sync::mpsc;
use std::env;

use crate::AppState;
use crate::crypto::{encrypt_message, decrypt_message}; // Encryption module

// ==========================================
// 1. DATA MODEL (JSON Dabba)
// ==========================================
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub sender: String,
    pub target_user: Option<String>,  // Private message ke liye
    pub content: String,
    pub image_url: Option<String>,    // DB se aane wali image ka link
    pub base64_image: Option<String>, // Frontend se aane wali image (Base64)
    pub audio_url: Option<String>,    // DB se aane wala audio link
    pub base64_audio: Option<String>, // Frontend se aane wali audio (Base64)
    pub is_typing: Option<bool>,      // Typing indicator
    
    // WebRTC (Video Call) Signals
    pub webrtc_type: Option<String>,  // "offer", "answer", ya "ice"
    pub webrtc_data: Option<String>,  // Asal Biodata (JSON string)
}

pub async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

// ==========================================
// 2. MAIN SOCKET LOGIC
// ==========================================
async fn handle_socket(mut socket: WebSocket, state: AppState) {
    info!("Naya connection bana! Username ka intezar hai...");

    // Naya Private Channel (Wire) banana is user ke liye
    let (tx, mut rx) = mpsc::unbounded_channel::<ChatMessage>();
    let mut my_username = String::new();

    // OS se apni 32 characters ki khufiya chabi load karna
    let secret_key = env::var("AES_SECRET_KEY").expect("AES_SECRET_KEY .env mein nahi hai!");

    loop {
        tokio::select! {
            // ------------------------------------------
            // KAAM A: Frontend se naya message aaya
            // ------------------------------------------
            msg_result = socket.recv() => {
                let msg = match msg_result {
                    Some(Ok(m)) => m,
                    Some(Err(e)) => { error!("Socket error: {}", e); break; }
                    None => { info!("User chala gaya."); break; }
                };

                if let Message::Text(text) = msg {
                    if let Ok(mut parsed_msg) = serde_json::from_str::<ChatMessage>(&text) {
                        
                        // 1. REGISTRATION LOGIC (Pehla Message)
                        if my_username.is_empty() {
                            my_username = parsed_msg.sender.clone();
                            {
                                let mut registry = state.registry.lock().unwrap();
                                registry.insert(my_username.clone(), tx.clone());
                            }
                            info!("User '{}' Registry mein save ho gaya!", my_username);
                            
                            // HISTORY LOAD KARNA (Aur Decrypt karna)
                            let history_result = sqlx::query!(
                                "SELECT sender, content, image_url, audio_url FROM (
                                    SELECT sender, content, image_url, audio_url, created_at FROM messages ORDER BY created_at DESC LIMIT 50
                                 ) sub ORDER BY created_at ASC"
                            )
                            .fetch_all(&state.pool)
                            .await;

                            if let Ok(records) = history_result {
                                for record in records {
                                    let decrypted_content = decrypt_message(&record.content, &secret_key)
                                        .unwrap_or_else(|_| "[Encrypted Message]".to_string()); 

                                    let old_msg = ChatMessage {
                                        sender: record.sender,
                                        target_user: None,
                                        content: decrypted_content,
                                        image_url: record.image_url,
                                        base64_image: None,
                                        audio_url: record.audio_url,
                                        base64_audio: None,
                                        is_typing: None,
                                        webrtc_type: None, // Naya field None rakho
                                        webrtc_data: None, // Naya field None rakho
                                    };
                                    if let Ok(json_text) = serde_json::to_string(&old_msg) {
                                        let _ = socket.send(Message::Text(json_text)).await;
                                    }
                                }
                            }
                            continue; // Agli loop par jao
                        }

                        // 2. TYPING AUR WEBRTC INDICATOR (Database Bypass)
                        // Agar typing signal hai, ya Video call ka signal hai, toh DB mein save mat karo!
                        if parsed_msg.is_typing.is_some() || parsed_msg.webrtc_type.is_some() {
                            route_message(&state, parsed_msg);
                            continue; 
                        }

                        // 3. MULTIMEDIA HANDLING (Image & Audio)
                        let _ = create_dir_all("uploads").await;
                        
                        // Image Save
                        if let Some(base64_str) = &parsed_msg.base64_image {
                            if let Some(pure_base64) = base64_str.split(',').nth(1) {
                                if let Ok(image_bytes) = general_purpose::STANDARD.decode(pure_base64) {
                                    let file_name = format!("{}.png", Uuid::new_v4());
                                    let file_path = format!("uploads/{}", file_name);
                                    if let Ok(mut file) = File::create(&file_path).await {
                                        let _ = file.write_all(&image_bytes).await;
                                        parsed_msg.image_url = Some(format!("/uploads/{}", file_name));
                                    }
                                }
                            }
                            parsed_msg.base64_image = None; 
                        }

                        // Audio Save
                        if let Some(base64_str) = &parsed_msg.base64_audio {
                            if let Some(pure_base64) = base64_str.split(',').nth(1) {
                                if let Ok(audio_bytes) = general_purpose::STANDARD.decode(pure_base64) {
                                    let file_name = format!("{}.webm", Uuid::new_v4());
                                    let file_path = format!("uploads/{}", file_name);
                                    if let Ok(mut file) = File::create(&file_path).await {
                                        let _ = file.write_all(&audio_bytes).await;
                                        parsed_msg.audio_url = Some(format!("/uploads/{}", file_name));
                                    }
                                }
                            }
                            parsed_msg.base64_audio = None; 
                        }

                        // 4. DATABASE MEIN SAVE KARNA (Taala Laga Kar)
                        let encrypted_content = encrypt_message(&parsed_msg.content, &secret_key)
                            .unwrap_or_else(|_| "Encryption Failed".to_string());

                        let _ = sqlx::query!(
                            "INSERT INTO messages (sender, content, image_url, audio_url) VALUES ($1, $2, $3, $4)",
                            parsed_msg.sender,
                            encrypted_content, 
                            parsed_msg.image_url,
                            parsed_msg.audio_url
                        )
                        .execute(&state.pool)
                        .await;

                        // 5. ROUTING (Message Bhejna)
                        route_message(&state, parsed_msg);
                    }
                }
            }

            // ------------------------------------------
            // KAAM B: Meri Private Wire (rx) par koi message aaya
            // ------------------------------------------
            channel_result = rx.recv() => {
                if let Some(msg_struct) = channel_result {
                    if let Ok(json_text) = serde_json::to_string(&msg_struct) {
                        if let Err(e) = socket.send(Message::Text(json_text)).await {
                            error!("Message bhejne mein masla: {}", e);
                            break;
                        }
                    }
                }
            }
        }
    }

    // 6. CLEANUP (Jab user browser band kare)
    if !my_username.is_empty() {
        let mut registry = state.registry.lock().unwrap();
        registry.remove(&my_username);
        info!("User '{}' Registry se nikal gaya.", my_username);
    }
}

// ==========================================
// 3. THE OPERATOR (Routing Logic)
// ==========================================
fn route_message(state: &AppState, msg: ChatMessage) {
    let registry = state.registry.lock().unwrap();

    if let Some(target) = &msg.target_user {
        if let Some(target_tx) = registry.get(target) {
            let _ = target_tx.send(msg);
        }
    } else {
        for (_, tx) in registry.iter() {
            let _ = tx.send(msg.clone());
        }
    }
}