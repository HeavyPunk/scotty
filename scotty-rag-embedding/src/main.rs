use std::{path::PathBuf, time::Duration};
use rig::{client::EmbeddingsClient, embeddings::EmbeddingsBuilder, providers::ollama};
use rig_postgres::PostgresVectorStore;
use rig::vector_store::InsertDocuments;
use sqlx::postgres::PgPoolOptions;

use crate::config::{Config, Model, Source, SourceSettings, TxtSource};
use std::fs;

mod config;

#[tokio::main]
async fn main() {
    let config = Config {
        postgres_connection_string: "postgresql://postgres:example@localhost:5432/mydatabase".to_string(),
        model: Model {
            model: "mxbai-embed-large".to_string(),

        },
        sources: vec![
            Source::Txt(TxtSource {
                settings: SourceSettings {
                    indexing_interval: Duration::from_secs(10)
                },
                file_path: PathBuf::from("./test-context.txt")
            }),
        ],
    };

    let model = ollama::Client::new();
    let model = model.embedding_model(&config.model.model);
    
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .idle_timeout(Duration::from_secs(5))
        .connect(&config.postgres_connection_string)
        .await
        .unwrap();

    let mut handlers = vec![];
    for source in config.sources {
        match source {
            Source::Http(http_source) => todo!(),
            Source::Txt(txt_source) => {
                let mut ticker = tokio::time::interval(txt_source.settings.indexing_interval);
                let model = model.clone();
                let pool = pool.clone();
                let task = tokio::spawn(async move {
                    loop {
                        let model = model.clone();
                        let pool = pool.clone();
                        ticker.tick().await;
                        let file_path = txt_source.file_path.clone();
                        match fs::read_to_string(&file_path) {
                            Ok(content) => {
                                let vector_store = PostgresVectorStore::with_defaults(model.clone(), pool);
                                let documents = EmbeddingsBuilder::new(model)
                                    .documents([content]).unwrap().build().await.unwrap();
                                vector_store.insert_documents(documents).await.unwrap();
                            },
                            Err(e) => println!("File reading error: {e}"),
                        };
                        
                    }
                });
                handlers.push(task);
            },
        }
    }
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
    }

}
