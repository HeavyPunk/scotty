use async_trait::async_trait;
use redis::RedisError;
use rig::message::Message;

#[derive(Debug, PartialEq)]
pub enum StorageError {
    RedisError(RedisError),
    Serde(String),
    InvalidRole,
}

#[async_trait]
pub trait LLMChatStorage {
    async fn save_chat_history(&mut self, id: String, messages: &Vec<Message>) -> Result<(), StorageError>;
    async fn append_message(&mut self, id: String, message: &Message) -> Result<(), StorageError>;
    async fn get_chat_history(&self, id: String) -> Result<Vec<Message>, StorageError>;
    async fn get_all_chats(&self) ->  Result<Vec<String>, StorageError>;
    async fn clear(&mut self) -> Result<(), StorageError>;
}
