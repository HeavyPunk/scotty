use async_trait::async_trait;
use redis::{Client, Commands as _, RedisError};
use rig::message::Message;

use crate::storage::{LLMChatStorage, StorageError};

pub struct RedisLlmChatStorage {
    conn_string: String
}

impl RedisLlmChatStorage {
    pub fn new(conn_string: String) -> Self {
        Self {
            conn_string
        }
    }
}

impl From<RedisError> for StorageError {
    fn from(value: RedisError) -> Self {
        Self::RedisError(value)
    }
}

impl From<serde_json::Error> for StorageError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serde(value.to_string())
    }
}

#[async_trait]
impl LLMChatStorage for RedisLlmChatStorage {

    async fn save_chat_history(&mut self, id: String, messages: &Vec<Message>) -> Result<(), StorageError> {
        if messages.len() == 0 {
            return Ok(());
        }
        let client = Client::open(self.conn_string.clone())?;
        let mut conn = client.get_connection()?;
        let chat_key = make_chat_key(&id);
        let mut mes_log = vec![];
        for m in messages.iter() {
            let serialized = serde_json::to_string(m)?;
            mes_log.push(serialized);
        }

        let _: () = redis::pipe()
            .atomic()
            .rpush(chat_key, mes_log)
            .query(&mut conn)?;
        
        Ok(())
    }

    async fn append_message(&mut self, id: String, message: &Message) -> Result<(), StorageError> {
        let serialized = serde_json::to_string(message)?;
        let chat_key = make_chat_key(&id);
        let client = Client::open(self.conn_string.clone())?;
        let mut conn = client.get_connection()?;

        //TODO: make check and write at one atomic operation
        let m: Vec<String> = conn.lrange(chat_key.clone(), -1, -1)?;
        let m = m.get(0);
        match m {
            Some(m) => {
                let m = serde_json::from_str::<Message>(&m)?;
                match (m, message) {
                    (Message::Assistant { .. }, Message::Assistant { .. }) | (Message::User { .. }, Message::User { .. }) => Err(StorageError::InvalidRole),
                    (Message::User { .. }, Message::Assistant { .. }) | (Message::Assistant { .. }, Message::User { .. }) => {
                        let _: () = redis::pipe()
                            .atomic()
                            .rpush(chat_key, serialized)
                            .query(&mut conn)?;
                        Ok(())
                    },
                }
            },
            None => {
                let _: () = redis::pipe()
                    .atomic()
                    .rpush(chat_key, serialized)
                    .query(&mut conn)?;
                Ok(())
            },
        }
    }
    
    async fn get_chat_history(&self, id: String) -> Result<Vec<Message>, StorageError> {
        let client = Client::open(self.conn_string.clone())?;
        let mut conn = client.get_connection()?;
        let chat_key = make_chat_key(&id);
        let list: Vec<String> = conn.lrange(chat_key, 0, -1)?;
        let mut res = Vec::new();
        for m in list {
            let msg = serde_json::from_str::<Message>(&m)?;
            res.push(msg);
        }
        Ok(res)
    }

    async fn get_all_chats(&self) -> Result<Vec<String>, StorageError> {
        let client = Client::open(self.conn_string.clone())?;
        let mut conn = client.get_connection()?;
        let mut cursor: u64 = 0;
        let mut chat_ids = Vec::new();
        loop {
            let (next_cursor, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg("chat:*")
                .arg("COUNT")
                .arg(100)
                .query(&mut conn)?;
            for k in keys {
                if let Some(pos) = k.find(":") {
                    chat_ids.push(k[(pos+1)..].to_string());
                }
            }
            if next_cursor == 0 {
                break;
            }
            cursor = next_cursor;
        }
        Ok(chat_ids)
    }

    async fn clear(&mut self) -> Result<(), StorageError> {
        let client = Client::open(self.conn_string.clone())?;
        let mut conn = client.get_connection()?;
        let keys: Vec<String> = redis::cmd("KEYS")
            .arg("chat:*")
            .query(&mut conn)?;
        if !keys.is_empty() {
            let _: () = redis::cmd("DEL")
                .arg(keys)
                .query(&mut conn)?;
        }
        Ok(())
    }
}

fn make_chat_key(id: &String) -> String {
    return format!("chat:{id}");
}

#[cfg(test)]
mod tests {
    use rig::message::Message;

    use crate::{redis::RedisLlmChatStorage, storage::{LLMChatStorage, StorageError}};


    #[tokio::test]
    async fn test_push_all_history() {
        let mut storage = RedisLlmChatStorage::new("redis://127.0.0.1/".to_string());
        assert_eq!(storage.clear().await, Ok(()));

        let id = "1".to_string();
        let messages = vec![
            Message::user("First user message"),
            Message::assistant("Answer"),
            Message::user("Second user message"),
        ];
        let res = storage.save_chat_history(id, &messages).await;
        assert_eq!(res, Ok(()));

        let id = "2".to_string();
        let res = storage.append_message(id, &Message::assistant("Answer")).await;
        assert_eq!(res, Ok(()));

        let id = "1".to_string();
        let messages = storage.get_chat_history(id).await;
        assert_eq!(messages, Ok(vec![
            Message::user("First user message"),
            Message::assistant("Answer"),
            Message::user("Second user message"),
        ]));

        let chats = storage.get_all_chats().await;
        assert_eq!(chats, Ok(vec!["1".to_string(), "2".to_string()]));

        assert_eq!(storage.clear().await, Ok(()));
    }

    async fn test_append_message(start_messages: Vec<Message>, new_mes: Message) -> Result<(), StorageError> {
        let mut storage = RedisLlmChatStorage::new("redis://127.0.0.1/".to_string());
        storage.clear().await?;

        let id = "1".to_string();
        storage.save_chat_history(id.clone(), &start_messages).await?;

        let result = storage.append_message(id, &new_mes).await?;

        storage.clear().await?;
        return Ok(result);
    }

    #[tokio::test]
    async fn test_append_message_if_current_user() {
        let messages = vec![];
        let res = test_append_message(messages, Message::user("First user message")).await;
        assert_eq!(res, Ok(()));
    }

    #[tokio::test]
    async fn test_append_message_if_last_user_current_user() {
        let messages = vec![
            Message::user("First user message"),
        ];
        let res = test_append_message(messages, Message::user("Second user message")).await;
        assert_eq!(res, Err(StorageError::InvalidRole));
    }

    #[tokio::test]
    async fn test_append_message_if_last_user_current_assistant() {
        let messages = vec![
            Message::user("First user message"),
        ];
        let res = test_append_message(messages, Message::assistant("Answer")).await;
        assert_eq!(res, Ok(()));
    }
}

