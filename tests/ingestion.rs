mod support;

use std::sync::Arc;

use app::models::{Chunk, Document, DocumentStatus};
use app::services::{EMBEDDING_DIMENSIONS, Embedder, SearchIndex};
use app::workflows::IngestDocument;
use laravel::db::{self, col};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use support::{ScriptedEmbedder, long_document};

async fn uploaded(text: &str) -> laravel::Result<Document> {
    storage::fake("local")?
        .put("documents/long.txt", text.to_string())
        .await?;

    create!(Document {
        name: "long.txt",
        kind: "txt",
        size_bytes: text.len() as i64,
        stored_path: "documents/long.txt",
    })
    .await
}

async fn chunks_of(document: &Document) -> laravel::Result<Vec<Chunk>> {
    Chunk::query()
        .filter(Chunk::document_id.eq(document.id))
        .order_by(Chunk::position)
        .get()
        .await
}

#[laravel::test]
async fn a_document_is_extracted_chunked_embedded_and_made_searchable(app: Application) -> laravel::Result<()> {
    let embedder = Arc::new(ScriptedEmbedder::default());
    app.swap_as(Arc::clone(&embedder) as Arc<dyn Embedder>);

    let document = uploaded(&long_document()).await?;

    let run = app
        .workflow(IngestDocument {
            document_id: document.id,
        })
        .await;

    run.assert_completed()
        .assert_step_ran("extract")
        .assert_step_ran("chunk")
        .assert_step_ran("embed 0")
        .assert_step_ran("index")
        .assert_step_ran("ready");

    let document = Document::find_or_fail(document.id).await?;
    let chunks = chunks_of(&document).await?;

    assert_eq!(document.status, DocumentStatus::Ready);
    assert!(chunks.len() > 40, "expected dozens of chunks, got {}", chunks.len());
    assert_eq!(document.chunk_count, chunks.len() as i64);
    assert_eq!(document.embedded_count, chunks.len() as i64);
    assert!(chunks.iter().all(|chunk| chunk.embedding.is_some()));

    let index = SearchIndex::new(EMBEDDING_DIMENSIONS);
    assert_eq!(index.sync().await?, chunks.len());

    for topic in [3, 17, 38] {
        let query = embedder.embed_query(&format!("topic{topic}x")).await?;
        let top = index.search(&query, 1)?[0].id;
        let found = chunks.iter().find(|chunk| chunk.id == top).unwrap();

        assert!(
            found.content.contains(&format!("topic{topic}x")),
            "topic{topic}x led to: {}",
            found.content
        );
    }

    Ok(())
}

#[laravel::test]
async fn a_failure_partway_resumes_at_the_failed_batch_and_never_re_embeds_earlier_chunks(
    app: Application,
) -> laravel::Result<()> {
    let embedder = Arc::new(ScriptedEmbedder::default());
    app.swap_as(Arc::clone(&embedder) as Arc<dyn Embedder>);

    let document = uploaded(&long_document()).await?;

    embedder.fail_on("topic25x");

    let run = app
        .workflow(IngestDocument {
            document_id: document.id,
        })
        .await;

    let chunks = chunks_of(&document).await?;

    let mut by_content: std::collections::HashMap<&str, Vec<i64>> = std::collections::HashMap::new();

    for chunk in &chunks {
        by_content
            .entry(chunk.content.as_str())
            .or_default()
            .push(chunk.position);
    }

    let duplicated: Vec<_> = by_content.values().filter(|positions| positions.len() > 1).collect();

    assert!(
        duplicated.is_empty(),
        "fixture has identical chunks at positions {duplicated:?}"
    );

    let doomed = chunks
        .iter()
        .position(|chunk| chunk.content.contains("topic25x"))
        .unwrap();
    let failing_batch = doomed / 8;

    assert!(
        failing_batch >= 3,
        "the failure should land well into the document, not in batch {failing_batch}"
    );

    run.assert_retrying(&format!("embed {failing_batch}"));

    let embedded_before_failure = embedder.embedded.lock().unwrap().len();
    assert_eq!(
        embedded_before_failure,
        failing_batch * 8,
        "every batch before the failure was embedded"
    );

    for earlier in 0..failing_batch {
        run.assert_step_tries(&format!("embed {earlier}"), 1);
    }

    embedder.heal();
    app.travel(10.seconds());
    run.advance().await;

    run.assert_completed();

    for earlier in 0..failing_batch {
        run.assert_step_tries(&format!("embed {earlier}"), 1);
    }

    run.assert_step_tries(&format!("embed {failing_batch}"), 2);

    for chunk in chunks_of(&document).await? {
        assert_eq!(
            embedder.times_embedded(&chunk.content),
            1,
            "chunk {} was embedded {} times",
            chunk.position,
            embedder.times_embedded(&chunk.content)
        );
    }

    let document = Document::find_or_fail(document.id).await?;

    assert_eq!(document.status, DocumentStatus::Ready);
    assert_eq!(document.embedded_count, document.chunk_count);

    Ok(())
}

#[laravel::test]
async fn a_batch_that_keeps_failing_marks_the_document_failed_with_the_reason(app: Application) -> laravel::Result<()> {
    let embedder = Arc::new(ScriptedEmbedder::default());
    app.swap_as(Arc::clone(&embedder) as Arc<dyn Embedder>);

    let document = uploaded(&long_document()).await?;

    embedder.fail_on("topic30x");

    let run = app
        .workflow(IngestDocument {
            document_id: document.id,
        })
        .await;

    for _ in 0..6 {
        app.travel(2.minutes());
        run.advance().await;
    }

    run.assert_failed();

    let document = Document::find_or_fail(document.id).await?;

    assert_eq!(document.status, DocumentStatus::Failed);
    assert!(document.error.as_deref().unwrap_or_default().contains("boom"));
    assert!(
        *embedder.failed_calls.lock().unwrap() >= 4,
        "the step should have been retried"
    );

    let embedded = db::table("chunks")
        .filter(col("document_id").eq(document.id) & col("embedding").is_not_null())
        .count()
        .await?;

    assert!(
        embedded > 0 && embedded < document.chunk_count as u64,
        "earlier batches keep their work"
    );

    Ok(())
}

#[laravel::test]
async fn a_file_with_no_text_fails_with_a_clear_message(app: Application) -> laravel::Result<()> {
    app.swap_as(Arc::new(ScriptedEmbedder::default()) as Arc<dyn Embedder>);

    let document = uploaded("   \n\n  ").await?;

    let run = app
        .workflow(IngestDocument {
            document_id: document.id,
        })
        .await;

    for _ in 0..6 {
        app.travel(2.minutes());
        run.advance().await;
    }

    run.assert_failed();

    let document = Document::find_or_fail(document.id).await?;

    assert_eq!(document.status, DocumentStatus::Failed);
    assert!(
        document
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("No text could be extracted")
    );

    Ok(())
}
