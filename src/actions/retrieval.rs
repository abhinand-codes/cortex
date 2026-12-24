use std::collections::HashMap;

use laravel::db::{self, col};
use serde::Serialize;

use crate::models::Chunk;
use crate::services::SearchIndex;

/// Chunks put in front of the model. Five at about 250 tokens each leaves `llama3.2` most of
/// its 4,096-token window for instructions, history and the answer.
pub const TOP_K: usize = 5;

/// How many nearest chunks to pull before filtering. The in-memory index can still hold chunks
/// of documents deleted since, and those are dropped, so ask for more than we need.
const CANDIDATES: usize = 15;

/// Below this cosine similarity a chunk is noise, and the model is better off being told there
/// is nothing relevant than being handed it.
pub const MIN_SCORE: f32 = 0.40;

/// One retrieved chunk, numbered so the answer can cite it as `[n]`.
#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub n: usize,
    pub chunk_id: u64,
    pub document_id: u64,
    pub document_name: String,
    pub position: i64,
    pub start_offset: i64,
    pub end_offset: i64,
    pub score: f32,
    pub content: String,
}

/// The top chunks for a question vector, best first, numbered from 1.
pub async fn retrieve(index: &SearchIndex, query: &[f32]) -> laravel::Result<Vec<Source>> {
    index.sync().await?;

    let hits: Vec<_> = index
        .search(query, CANDIDATES)?
        .into_iter()
        .filter(|hit| hit.score >= MIN_SCORE)
        .collect();

    if hits.is_empty() {
        return Ok(Vec::new());
    }

    let chunk_ids: Vec<u64> = hits.iter().map(|hit| hit.id).collect();
    let chunks: HashMap<u64, Chunk> = Chunk::query()
        .filter(Chunk::id.is_in(chunk_ids))
        .get()
        .await?
        .into_iter()
        .map(|chunk| (chunk.id, chunk))
        .collect();

    let document_ids: Vec<u64> = chunks.values().map(|chunk| chunk.document_id).collect();
    let names: HashMap<u64, String> = db::table("documents")
        .filter(col("id").is_in(document_ids))
        .select(["id", "name"])
        .get::<(i64, String)>()
        .await?
        .into_iter()
        .map(|(id, name)| (id as u64, name))
        .collect();

    let sources = hits
        .into_iter()
        .filter_map(|hit| {
            let chunk = chunks.get(&hit.id)?;

            Some(Source {
                n: 0,
                chunk_id: chunk.id,
                document_id: chunk.document_id,
                document_name: names.get(&chunk.document_id)?.clone(),
                position: chunk.position,
                start_offset: chunk.start_offset,
                end_offset: chunk.end_offset,
                score: hit.score,
                content: chunk.content.clone(),
            })
        })
        .take(TOP_K)
        .enumerate()
        .map(|(at, source)| Source { n: at + 1, ..source })
        .collect();

    Ok(sources)
}

/// The user message: the numbered sources, then the question.
pub fn prompt(question: &str, sources: &[Source]) -> String {
    let sources: Vec<String> = sources
        .iter()
        .map(|source| format!("[{}] (from \"{}\")\n{}", source.n, source.document_name, source.content))
        .collect();

    format!("Sources:\n\n{}\n\nQuestion: {question}", sources.join("\n\n"))
}
