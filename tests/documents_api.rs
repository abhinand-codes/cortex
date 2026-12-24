mod support;

use std::sync::Arc;

use app::models::{Chunk, Document, DocumentStatus};
use app::services::Embedder;
use app::workflows::IngestDocument;
use laravel::db::{self, col};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::workflow;
use support::{ScriptedEmbedder, long_document, pdf_with_text};

async fn only_document() -> laravel::Result<Document> {
    Document::query().first_or_fail().await
}

fn offline(app: &Application) -> laravel::Result<()> {
    app.swap_as(Arc::new(ScriptedEmbedder::default()) as Arc<dyn Embedder>);
    storage::fake("local")?;

    Ok(())
}

#[laravel::test]
async fn an_uploaded_text_file_is_ingested_all_the_way_to_ready(app: Application) -> laravel::Result<()> {
    offline(&app)?;

    app.post("/api/documents")
        .attach("file", Attachment::from_data(long_document().into_bytes(), "notes.txt"))
        .await
        .assert_created()
        .assert_json(json!({ "name": "notes.txt", "kind": "txt" }));

    let document = only_document().await?;

    assert_eq!(document.status, DocumentStatus::Ready);
    assert!(document.chunk_count > 40);
    assert_eq!(document.embedded_count, document.chunk_count);

    app.get(format!("/api/documents/{}", document.id))
        .await
        .assert_ok()
        .assert_json(json!({ "name": "notes.txt", "status": "ready" }));

    app.get("/api/documents")
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.status", "ready");

    Ok(())
}

#[laravel::test]
async fn an_uploaded_pdf_goes_through_the_same_pipeline(app: Application) -> laravel::Result<()> {
    offline(&app)?;

    let pdf = pdf_with_text("Hierarchical navigable small world graphs find nearest neighbours quickly.");

    app.post("/api/documents")
        .attach("file", Attachment::from_data(pdf, "paper.pdf"))
        .await
        .assert_created()
        .assert_json(json!({ "kind": "pdf" }));

    let document = only_document().await?;
    let chunks = Chunk::query().filter(Chunk::document_id.eq(document.id)).get().await?;

    assert_eq!(document.status, DocumentStatus::Ready);
    assert!(chunks[0].content.contains("Hierarchical navigable small world"));

    Ok(())
}

#[laravel::test]
async fn the_upload_starts_the_ingestion_workflow_for_the_new_document(app: Application) -> laravel::Result<()> {
    offline(&app)?;
    let workflows = workflow::fake();

    app.post("/api/documents")
        .attach("file", Attachment::from_data(b"A short note.".to_vec(), "note.md"))
        .await
        .assert_created()
        .assert_json(json!({ "kind": "md", "status": "queued" }));

    let document = only_document().await?;

    workflows.assert_started_times::<IngestDocument>(1);
    workflows.assert_started_where::<IngestDocument>(|run| run.document_id == document.id);

    Ok(())
}

#[laravel::test]
async fn unsupported_files_and_missing_files_are_refused(app: Application) -> laravel::Result<()> {
    offline(&app)?;
    let workflows = workflow::fake();

    app.post("/api/documents")
        .attach("file", Attachment::from_data(b"MZ".to_vec(), "setup.exe"))
        .await
        .assert_invalid(&["file"]);

    app.post("/api/documents").await.assert_invalid(&["file"]);

    workflows.assert_nothing_started();
    assert_eq!(db::table("documents").count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_text_file_renamed_to_pdf_is_refused_before_it_reaches_the_pipeline(app: Application) -> laravel::Result<()> {
    offline(&app)?;
    let workflows = workflow::fake();

    app.post("/api/documents")
        .attach("file", Attachment::from_data(b"just some text".to_vec(), "sneaky.pdf"))
        .await
        .assert_status(422);

    workflows.assert_nothing_started();
    assert_eq!(db::table("documents").count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn deleting_a_document_removes_its_chunks_and_its_file(app: Application) -> laravel::Result<()> {
    offline(&app)?;

    app.post("/api/documents")
        .attach("file", Attachment::from_data(long_document().into_bytes(), "notes.txt"))
        .await
        .assert_created();

    let document = only_document().await?;

    assert!(storage::exists(&document.stored_path).await?);
    assert!(
        db::table("chunks")
            .filter(col("document_id").eq(document.id))
            .count()
            .await?
            > 0
    );

    app.delete(format!("/api/documents/{}", document.id))
        .await
        .assert_no_content();

    assert_eq!(db::table("documents").count().await?, 0);
    assert_eq!(db::table("chunks").count().await?, 0);
    assert!(!storage::exists(&document.stored_path).await?);

    Ok(())
}

#[laravel::test]
async fn an_unknown_document_is_a_404(app: Application) {
    app.get("/api/documents/999999").await.assert_not_found();
}
