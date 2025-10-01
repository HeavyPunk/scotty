use std::time::Duration;

use rig::{client::EmbeddingsClient as _, embeddings::EmbeddingModel, providers::ollama, vector_store::VectorStoreIndexDyn};
use rig_postgres::PostgresVectorStore;
use sqlx::{postgres::PgPoolOptions, PgPool};

pub fn make_ollama_embedding_model(model: String) -> impl EmbeddingModel {
    let ollama = ollama::Client::new();
    let model = ollama.embedding_model(&model);
    model
}

pub fn make_pgvector_vector_store(model: impl EmbeddingModel, pool: PgPool) -> impl VectorStoreIndexDyn {
    let vector_store = PostgresVectorStore::with_defaults(model, pool);
    vector_store
}

pub async fn make_pgvector_pool(pool_size: u32, connection_string: &str) -> PgPool {
    let pool = PgPoolOptions::new()
        .max_connections(pool_size)
        .idle_timeout(Duration::from_secs(5))
        .connect(connection_string)
        .await.unwrap();
    pool
}

