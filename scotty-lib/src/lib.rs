pub mod rag;
pub mod storage;
pub mod redis;

pub mod tasks {
    #[derive(Debug, serde::Deserialize, serde::Serialize)]
    pub struct CreateMoiraTaskPayload {
        pub trigger: MoiraTrigger,
        pub events: Vec<MoiraEvent>,
    }

    #[derive(Debug, serde::Deserialize, serde::Serialize)]
    pub struct MoiraTrigger {
        pub id: String,
        pub name: String,
        pub description: String,
        pub tags: Vec<String>,
    }

    #[derive(Debug, serde::Deserialize, serde::Serialize)]
    pub struct MoiraEvent {
        pub metric: String,
        pub value: i64,
        pub timestamp: i64,
        pub trigger_event: bool,
        pub state: String,
        pub old_state: String,
    }
}

