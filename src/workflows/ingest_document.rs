use laravel::container::Inject;
use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::queue::Queueable;
use laravel::storage;
use laravel::time::ToSpan;
use laravel::workflow::{Run, workflow};

use crate::ingestion::chunker;
use crate::ingestion::extract::{self, Kind};
use crate::models::{Chunk, Document, DocumentStatus};
use crate::search::codec;
use crate::services::Embedder;

/// Chunks per embedding step. A step is the unit that is recorded, retried and resumed, so
/// this is also the most work a crash can lose: one batch of eight, never the whole file.
const BATCH_SIZE: usize = 8;

const MAX_UPLOAD_BYTES: u64 = 64 * 1024 * 1024;

/// Turns an uploaded file into searchable chunks: extract, chunk, embed, index, ready.
///
/// Every step records its result, so a run that dies partway resumes at the first step that
/// has no record. Steps are also idempotent, so one that crashed after doing its work but
/// before recording it can safely run again.
#[derive(Queueable)]
pub struct IngestDocument {
    pub document_id: u64,
}

#[workflow(name = "documents.ingest")]
impl IngestDocument {
    async fn handle(self, run: &Run, embedder: Inject<dyn Embedder>) -> laravel::Result<()> {
        run.step("extract", self.extract()).await?;

        let chunks = run.step("chunk", self.chunk()).await?;

        for batch in 0..chunks.div_ceil(BATCH_SIZE) {
            run.step(format!("embed {batch}"), self.embed(batch, &*embedder))
                .tries(4)
                .backoff([5.seconds(), 20.seconds(), 60.seconds()])
                .timeout(5.minutes())
                .await?;
        }

        run.step("index", self.index()).await?;
        run.step("ready", self.ready()).await?;

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) {
        if let Err(update_error) = self.mark_failed(error).await {
            tracing::error!(document = self.document_id, %update_error, "could not record an ingestion failure");
        }
    }
}

impl IngestDocument {
    async fn extract(&self) -> laravel::Result<usize> {
        let mut document = self.document().await?;

        update!(document {
            status: DocumentStatus::Extracting
        })
        .await?;

        let kind = Kind::from_extension(&document.kind)
            .ok_or_else(|| laravel::Error::msg(format!("Unsupported file type: .{}", document.kind)))?;

        let bytes = storage::get_with_limit(&document.stored_path, MAX_UPLOAD_BYTES).await?;
        let text = extract::extract_text(kind, bytes.to_vec()).await?;
        let length = text.len();

        update!(document { text: text }).await?;

        Ok(length)
    }

    async fn chunk(&self) -> laravel::Result<usize> {
        let mut document = self.document().await?;

        update!(document {
            status: DocumentStatus::Chunking
        })
        .await?;

        let text = document.text.clone().unwrap_or_default();
        let spans = chunker::split(&text);

        // Re-running this step (it crashed before recording) starts from a clean slate. That is
        // safe because no embedding step has run yet...
        db::table("chunks")
            .filter(col("document_id").eq(document.id))
            .delete()
            .await?;

        for (position, span) in spans.iter().enumerate() {
            create!(Chunk {
                document: &document,
                position: position as i64,
                content: text[span.start..span.end].to_string(),
                start_offset: span.start as i64,
                end_offset: span.end as i64,
            })
            .await?;
        }

        update!(document {
            chunk_count: spans.len() as i64,
            embedded_count: 0_i64
        })
        .await?;

        Ok(spans.len())
    }

    async fn embed(&self, batch: usize, embedder: &dyn Embedder) -> laravel::Result<u64> {
        let mut document = self.document().await?;

        if document.status != DocumentStatus::Embedding {
            update!(document {
                status: DocumentStatus::Embedding
            })
            .await?;
        }

        let first = (batch * BATCH_SIZE) as i64;

        let pending = Chunk::query()
            .filter(
                Chunk::document_id.eq(self.document_id)
                    & Chunk::position.ge(first)
                    & Chunk::position.lt(first + BATCH_SIZE as i64)
                    & Chunk::embedding.is_null(),
            )
            .order_by(Chunk::position)
            .get()
            .await?;

        if !pending.is_empty() {
            let texts: Vec<String> = pending.iter().map(|chunk| chunk.content.clone()).collect();
            let vectors = embedder.embed_documents(&texts).await?;

            if vectors.len() != pending.len() {
                return Err(laravel::Error::msg(format!(
                    "Embedded {} chunks but got {} vectors back.",
                    pending.len(),
                    vectors.len()
                )));
            }

            for (mut chunk, vector) in pending.into_iter().zip(vectors) {
                update!(chunk {
                    embedding: codec::encode(&vector)
                })
                .await?;
            }
        }

        let embedded = self.embedded_count().await?;

        update!(document {
            embedded_count: embedded as i64
        })
        .await?;

        Ok(embedded)
    }

    async fn index(&self) -> laravel::Result<()> {
        let mut document = self.document().await?;

        update!(document {
            status: DocumentStatus::Indexing
        })
        .await?;

        let missing = db::table("chunks")
            .filter(col("document_id").eq(document.id) & col("embedding").is_null())
            .count()
            .await?;

        if missing > 0 {
            return Err(laravel::Error::msg(format!("{missing} chunks have no embedding.")));
        }

        // The vectors are in SQLite now. The web server's index pulls them in with
        // `SearchIndex::sync`, since the worker and the server are separate processes...
        Ok(())
    }

    async fn ready(&self) -> laravel::Result<()> {
        let mut document = self.document().await?;

        update!(document {
            status: DocumentStatus::Ready
        })
        .await?;

        Ok(())
    }

    async fn mark_failed(&self, error: &laravel::Error) -> laravel::Result<()> {
        let mut document = self.document().await?;

        update!(document {
            status: DocumentStatus::Failed,
            error: error.to_string()
        })
        .await?;

        Ok(())
    }

    async fn embedded_count(&self) -> laravel::Result<u64> {
        db::table("chunks")
            .filter(col("document_id").eq(self.document_id) & col("embedding").is_not_null())
            .count()
            .await
    }

    async fn document(&self) -> laravel::Result<Document> {
        Document::find_or_fail(self.document_id).await
    }
}
