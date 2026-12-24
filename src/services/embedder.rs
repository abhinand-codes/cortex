use async_trait::async_trait;
use laravel::ai;
use laravel::container::singleton;

use crate::services::EMBEDDING_DIMENSIONS;

/// `nomic-embed-text` is trained with a task prefix on every input. Ollama does not add it,
/// and retrieval quality drops noticeably without it.
const DOCUMENT_PREFIX: &str = "search_document: ";
const QUERY_PREFIX: &str = "search_query: ";

/// Turns text into vectors. A contract so tests can swap in an embedder that fails on cue,
/// which the framework's own embedding fake cannot do.
#[async_trait]
pub trait Embedder: Send + Sync {
    async fn embed_documents(&self, texts: &[String]) -> laravel::Result<Vec<Vec<f32>>>;

    async fn embed_query(&self, text: &str) -> laravel::Result<Vec<f32>>;
}

/// Embeds with the `nomic-embed-text` model on the local Ollama server.
pub struct OllamaEmbedder;

#[async_trait]
impl Embedder for OllamaEmbedder {
    async fn embed_documents(&self, texts: &[String]) -> laravel::Result<Vec<Vec<f32>>> {
        let inputs: Vec<String> = texts.iter().map(|text| format!("{DOCUMENT_PREFIX}{text}")).collect();

        let response = ai::embeddings(inputs).provider("ollama").for_document().await?;

        response
            .embeddings
            .into_iter()
            .map(|embedding| checked(embedding.into_vec()))
            .collect()
    }

    async fn embed_query(&self, text: &str) -> laravel::Result<Vec<f32>> {
        let response = ai::embed(format!("{QUERY_PREFIX}{text}"))
            .provider("ollama")
            .for_query()
            .await?;

        checked(response.embedding.into_vec())
    }
}

fn checked(vector: Vec<f32>) -> laravel::Result<Vec<f32>> {
    if vector.len() != EMBEDDING_DIMENSIONS {
        return Err(laravel::Error::msg(format!(
            "The embedding model returned {} dimensions but Cortex expects {EMBEDDING_DIMENSIONS}. Is OLLAMA_EMBEDDING_MODEL still nomic-embed-text?",
            vector.len()
        )));
    }

    Ok(vector)
}

#[singleton(as = dyn Embedder)]
async fn embedder() -> laravel::Result<OllamaEmbedder> {
    Ok(OllamaEmbedder)
}
