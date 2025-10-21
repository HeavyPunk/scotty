use axum::{extract::Path, response::IntoResponse, Json};
use rig::message::Message;
use scotty_lib::{redis::{RedisConnectionPool, RedisLlmChatStorage}, storage::{ChatState, LLMChatStorage}};
use serde::Serialize;

#[derive(Debug, Serialize)]
struct ChatListDTO {
    chats: Vec<ChatMetadataDTO>,
}

#[derive(Debug, Serialize)]
struct ChatMetadataDTO {
    id: String,
    state: ChatState,
}

#[derive(Debug, Serialize)]
struct ChatDTO {
    id: String,
    messages: Vec<ChatMessage>,
}

#[derive(Debug, Serialize)]
struct ChatMessage {
    message: Message,
}

pub async fn get_chat_list(storage_pool: RedisConnectionPool) -> impl IntoResponse {
    let storage = RedisLlmChatStorage::new("".to_string(), storage_pool.get_pool());
    let chats: Vec<_> = storage.get_all_chats().await.unwrap().iter().map(|id| ChatMetadataDTO {
        id: id.clone(),
        state: ChatState::Ready,
    }).collect();
    let res = ChatListDTO {
        chats: chats
    };
    Json(res)
}

pub async fn get_chat_messages(storage_pool: RedisConnectionPool, chat_id: Path<String>) -> impl IntoResponse {
    let storage = RedisLlmChatStorage::new(chat_id.to_string(), storage_pool.get_pool());
    let chat: Vec<_> = storage.get_chat_history().await.unwrap().iter().map(|m| ChatMessage { message: m.clone() }).collect();
    Json(ChatDTO {
        id: chat_id.to_string(),
        messages: chat,
    })
}

pub async fn get_chat_metadata(storage_pool: RedisConnectionPool, chat_id: Path<String>) -> impl IntoResponse {
    let storage = RedisLlmChatStorage::new(chat_id.to_string(), storage_pool.get_pool());
    let metadata = storage.get_chat_metadata().await.unwrap();
    Json(ChatMetadataDTO {
        id: chat_id.to_string(),
        state: metadata.chat_state,
    })
}

