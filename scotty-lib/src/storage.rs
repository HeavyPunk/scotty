use async_trait::async_trait;
use redis::RedisError;
use rig::message::Message;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq)]
pub enum StorageError {
    RedisError(RedisError),
    R2D2Error(String),
    Serde(String),
    InvalidRole,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum ChatState {
    Ready,
    Working,
    Stopped,
    Archived,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ChatMetadata {
    pub chat_state: ChatState,
}

#[async_trait]
pub trait LLMChatStorage: Send + Sync {
    async fn save_chat_history(&mut self, messages: &Vec<Message>) -> Result<(), StorageError>;
    async fn append_message(&mut self, message: &Message) -> Result<(), StorageError>;
    async fn get_chat_history(&self) -> Result<Vec<Message>, StorageError>;
    async fn get_chat_metadata(&self) -> Result<ChatMetadata, StorageError>;
    async fn update_chat_metadata(&mut self, metadata: &ChatMetadata) -> Result<(), StorageError>;
    async fn get_all_chats(&self) ->  Result<Vec<String>, StorageError>;
    async fn clear(&mut self) -> Result<(), StorageError>;
}

