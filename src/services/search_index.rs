use std::sync::RwLock;

use laravel::container::singleton;
use laravel::db::{self, col};

use crate::search::{Hit, VectorIndex, codec};

/// Output size of `nomic-embed-text`.
pub const EMBEDDING_DIMENSIONS: usize = 768;

const SYNC_PAGE: usize = 500;

/// The in-memory [`VectorIndex`] for this process, backed by the `chunks` table.
///
/// The web server and the queue worker are separate processes, so the worker can't insert
/// into the server's memory. The worker writes each embedding to SQLite; the server calls
/// [`sync`](Self::sync) to pull in whatever it doesn't hold yet. The same call rebuilds the
/// whole index on boot, so persistence and incremental inserts are one code path.
pub struct SearchIndex {
    index: RwLock<VectorIndex>,
}

impl SearchIndex {
    pub fn new(dim: usize) -> Self {
        Self {
            index: RwLock::new(VectorIndex::new(dim)),
        }
    }

    pub fn len(&self) -> usize {
        self.index.read().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Loads every embedded chunk the index doesn't hold yet. Returns how many were added.
    pub async fn sync(&self) -> laravel::Result<usize> {
        let stored: Vec<i64> = db::table("chunks")
            .filter(col("embedding").is_not_null())
            .pluck("id")
            .await?;

        let missing: Vec<i64> = {
            let index = self.index.read().unwrap();

            stored.into_iter().filter(|id| !index.contains(*id as u64)).collect()
        };

        let mut added = 0;

        for page in missing.chunks(SYNC_PAGE) {
            let rows: Vec<(i64, Vec<u8>)> = db::table("chunks")
                .select(["id", "embedding"])
                .filter(col("id").is_in(page.to_vec()))
                .get()
                .await?;

            let mut index = self.index.write().unwrap();

            for (id, blob) in rows {
                let Some(vector) = codec::decode(&blob) else {
                    tracing::warn!(chunk = id, "skipping chunk with a malformed embedding");
                    continue;
                };

                match index.insert(id as u64, &vector) {
                    Ok(()) => added += 1,
                    Err(error) => tracing::warn!(chunk = id, %error, "skipping chunk that could not be indexed"),
                }
            }
        }

        Ok(added)
    }

    /// Top-`k` chunks by cosine similarity to `query`, most similar first.
    pub fn search(&self, query: &[f32], k: usize) -> laravel::Result<Vec<Hit>> {
        self.index
            .read()
            .unwrap()
            .search(query, k)
            .map_err(|error| laravel::Error::msg(error.to_string()))
    }
}

#[singleton]
async fn search_index() -> laravel::Result<SearchIndex> {
    let index = SearchIndex::new(EMBEDDING_DIMENSIONS);

    index.sync().await?;

    Ok(index)
}
