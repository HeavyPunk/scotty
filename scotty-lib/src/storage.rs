use async_trait::async_trait;
use redis::RedisError;
use rig::message::Message;

#[derive(Debug, PartialEq)]
pub enum StorageError {
    RedisError(RedisError),
    R2D2Error(String),
    Serde(String),
    InvalidRole,
}

#[async_trait]
pub trait LLMChatStorage: Send + Sync {
    async fn save_chat_history(&mut self, messages: &Vec<Message>) -> Result<(), StorageError>;
    async fn append_message(&mut self, message: &Message) -> Result<(), StorageError>;
    async fn get_chat_history(&self) -> Result<Vec<Message>, StorageError>;
    async fn get_all_chats(&self) ->  Result<Vec<String>, StorageError>;
    async fn clear(&mut self) -> Result<(), StorageError>;
}
