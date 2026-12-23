use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::Document;

#[model]
pub struct Chunk {
    pub id: u64,
    pub document_id: u64,
    pub position: i64,
    pub content: String,
    pub start_offset: i64,
    pub end_offset: i64,
    /// Little-endian `f32` bytes, see [`crate::search::codec`]. `None` until embedded.
    #[serde(skip)]
    pub embedding: Option<Vec<u8>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub document: BelongsTo<Document>,
}
