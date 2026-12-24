use laravel::http::UploadedFile;
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;

use crate::ingestion::extract::Kind;
use crate::models::Document;
use crate::workflows::IngestDocument;

#[laravel::input]
#[validate(anyone)]
pub struct NewDocument {
    #[validate(required, extensions("txt", "md", "markdown", "pdf"), max_kilobytes(51200))]
    pub file: UploadedFile,
}

pub async fn index() -> laravel::Result<Json<Vec<Document>>> {
    let documents = Document::query().order_by(Document::id.desc()).get().await?;

    Ok(Json(documents))
}

pub async fn show(document: Document) -> Json<Document> {
    Json(document)
}

pub async fn store(Valid(input): Valid<NewDocument>) -> laravel::Result<(StatusCode, Json<Document>)> {
    let file = input.file;

    let kind = file
        .client_extension()
        .and_then(Kind::from_extension)
        .ok_or_else(|| laravel::abort_with(422, "Only .txt, .md and .pdf files can be uploaded."))?;

    if kind == Kind::Pdf && file.content_type() != Some("application/pdf") {
        return Err(laravel::abort_with(422, "That file is named .pdf but is not a PDF."));
    }

    let stored_path = file.store("documents").await?;

    let document = create!(Document {
        name: display_name(file.client_name()),
        kind: kind.as_str(),
        size_bytes: file.size() as i64,
        stored_path,
    })
    .await?;

    IngestDocument {
        document_id: document.id,
    }
    .start()
    .await?;

    Ok((StatusCode::CREATED, Json(document)))
}

pub async fn destroy(document: Document) -> laravel::Result<StatusCode> {
    storage::delete(&document.stored_path).await?;
    document.delete().await?;

    Ok(StatusCode::NO_CONTENT)
}

/// The name is for display only, so keep just the last path segment and cap its length.
/// The browser chose it, which makes it untrusted, and it is never used as a path.
fn display_name(client_name: &str) -> String {
    let name = client_name.rsplit(['/', '\\']).next().unwrap_or(client_name).trim();

    name.chars().take(200).collect()
}
