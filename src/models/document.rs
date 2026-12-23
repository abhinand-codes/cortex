use laravel::model::{HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Chunk;

/// Where a document is in the ingestion workflow, in the order the steps run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DocumentStatus {
    Queued,
    Extracting,
    Chunking,
    Embedding,
    Indexing,
    Ready,
    Failed,
}

#[model]
pub struct Document {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub size_bytes: i64,
    pub stored_path: String,
    #[serde(skip)]
    pub text: Option<String>,
    #[default]
    pub status: DocumentStatus,
    pub error: Option<String>,
    #[default]
    pub chunk_count: i64,
    #[default]
    pub embedded_count: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub chunks: HasMany<Chunk>,
}
