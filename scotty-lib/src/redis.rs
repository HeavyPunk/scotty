use async_trait::async_trait;
use r2d2::Pool;
use redis::{Client, Commands as _, RedisError};
use rig::message::Message;

use crate::storage::{ChatMetadata, ChatState, LLMChatStorage, StorageError};

pub struct RedisLlmChatStorage {
    id: String,
    pool: Pool<Client>
}

#[derive(Clone)]
pub struct RedisConnectionPool {
    pool: Pool<Client>,
}

impl RedisConnectionPool {
    pub fn new(conn_string: String) -> Self {
        let client = redis::Client::open(conn_string).unwrap();
        let pool = r2d2::Pool::builder().build(client).unwrap();
        Self { pool }
    }

    pub fn get_pool(&self) -> Pool<Client> {
        self.pool.clone()
    }
}

impl RedisLlmChatStorage {
    pub fn new(id: String, pool: Pool<Client>) -> Self {
        Self {
            id,
            pool,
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

impl From<r2d2::Error> for StorageError {
    fn from(value: r2d2::Error) -> Self {
        Self::R2D2Error(value.to_string())
    }
}

#[async_trait]
impl LLMChatStorage for RedisLlmChatStorage {

    async fn save_chat_history(&mut self, messages: &Vec<Message>) -> Result<(), StorageError> {
        if messages.len() == 0 {
            return Ok(());
        }
        let mut conn = self.pool.get()?;

        let chat_key = make_chat_history_key(&self.id);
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

    async fn append_message(&mut self, message: &Message) -> Result<(), StorageError> {
        let serialized = serde_json::to_string(message)?;
        let chat_key = make_chat_history_key(&self.id);
        let mut conn = self.pool.get()?;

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
    
    async fn get_chat_history(&self) -> Result<Vec<Message>, StorageError> {
        let mut conn = self.pool.get()?;
        let chat_key = make_chat_history_key(&self.id);
        let list: Vec<String> = conn.lrange(chat_key, 0, -1)?;
        let mut res = Vec::new();
        for m in list {
            let msg = serde_json::from_str::<Message>(&m)?;
            res.push(msg);
        }
        Ok(res)
    }

    async fn get_all_chats(&self) -> Result<Vec<String>, StorageError> {
        let mut conn = self.pool.get()?;
        let mut cursor: u64 = 0;
        let mut chat_ids = Vec::new();
        loop {
            let (next_cursor, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg("chat-history:*")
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

    async fn get_chat_metadata(&self) -> Result<ChatMetadata, StorageError> {
        let chat_metadata_key = make_chat_metadata_key(&self.id);
        let mut conn = self.pool.get()?;
        let metadata: Option<String> = conn.get(&chat_metadata_key)?;
        let metadata = match metadata {
            Some(m) => serde_json::from_str::<ChatMetadata>(&m)?,
            None => {
                //TODO: make it in transaction
                let metadata = ChatMetadata { chat_state: ChatState::Ready };
                let metadata_serialized = serde_json::to_string(&metadata)?;
                let _: () = conn.set(&chat_metadata_key, metadata_serialized)?;
                metadata
            },
        };
        return Ok(metadata);
    }

    async fn update_chat_metadata(&mut self, metadata: &ChatMetadata) -> Result<(), StorageError> {
        let chat_metadata_key = make_chat_metadata_key(&self.id);
        let mut conn = self.pool.get()?;
        let metadata_serialized = serde_json::to_string(&metadata)?;
        let _: () = redis::transaction(&mut conn, &[&chat_metadata_key], |con, pipe| {
            let current: Vec<String> = pipe.get(&chat_metadata_key).query(con).unwrap();
            let current = current.first().unwrap();
            let current = serde_json::from_str::<ChatMetadata>(&current).unwrap();
            if resolve_chat_metadata_statemachine(&current, &metadata) {
                return pipe
                    .set(&chat_metadata_key, &metadata_serialized).ignore()
                    .query(con);
            }
            return pipe.ping().query(con);
        })?;
        Ok(())
    }

    async fn clear(&mut self) -> Result<(), StorageError> {
        let mut conn = self.pool.get()?;
        let keys: Vec<String> = redis::cmd("KEYS")
            .arg("chat-history:*")
            .query(&mut conn)?;
        if !keys.is_empty() {
            let _: () = redis::cmd("DEL")
                .arg(keys)
                .query(&mut conn)?;
        }
        Ok(())
    }
}

fn make_chat_history_key(id: &String) -> String {
    return format!("chat-history:{id}");
}

fn make_chat_metadata_key(id: &String) -> String {
    return format!("chat-metadata:{id}")
}


fn resolve_chat_metadata_statemachine(current: &ChatMetadata, new: &ChatMetadata) -> bool {
    match (&current.chat_state, &new.chat_state) {
        (ChatState::Ready, ChatState::Ready) => true,
        (ChatState::Ready, ChatState::Working) => true,
        (ChatState::Ready, ChatState::Stopped) => false,
        (ChatState::Ready, ChatState::Archived) => true,
        (ChatState::Working, ChatState::Ready) => true,
        (ChatState::Working, ChatState::Working) => true,
        (ChatState::Working, ChatState::Stopped) => true,
        (ChatState::Working, ChatState::Archived) => false,
        (ChatState::Stopped, ChatState::Ready) => false,
        (ChatState::Stopped, ChatState::Working) => true,
        (ChatState::Stopped, ChatState::Stopped) => true,
        (ChatState::Stopped, ChatState::Archived) => true,
        (ChatState::Archived, ChatState::Ready) => false,
        (ChatState::Archived, ChatState::Working) => false,
        (ChatState::Archived, ChatState::Stopped) => false,
        (ChatState::Archived, ChatState::Archived) => false,
    }
}

#[cfg(test)]
mod tests {
    use ::redis::Client;
    use rig::message::Message;

    use crate::{redis::RedisLlmChatStorage, storage::{LLMChatStorage, StorageError}};


    #[tokio::test]
    async fn test_push_all_history() {
        let client = Client::open("redis://127.0.0.1/").unwrap();
        let pool = r2d2::Pool::builder().build(client).unwrap();
        let id = "1".to_string();
        let mut storage = RedisLlmChatStorage::new(id, pool.clone());
        assert_eq!(storage.clear().await, Ok(()));

        let messages = vec![
            Message::user("First user message"),
            Message::assistant("Answer"),
            Message::user("Second user message"),
        ];
        let res = storage.save_chat_history(&messages).await;
        assert_eq!(res, Ok(()));

        let id = "2".to_string();
        let mut storage = RedisLlmChatStorage::new(id, pool.clone());
        let res = storage.append_message(&Message::assistant("Answer")).await;
        assert_eq!(res, Ok(()));

        let id = "1".to_string();
        let mut storage = RedisLlmChatStorage::new(id, pool);
        let messages = storage.get_chat_history().await;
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
        let client = Client::open("redis://127.0.0.1/").unwrap();
        let pool = r2d2::Pool::builder().build(client).unwrap();
        let id = "1".to_string();
        let mut storage = RedisLlmChatStorage::new(id, pool);
        storage.clear().await?;

        storage.save_chat_history(&start_messages).await?;

        let result = storage.append_message(&new_mes).await?;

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

