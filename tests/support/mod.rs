#![allow(dead_code)] // each test file uses a different subset of these helpers

//! Shared by the ingestion and upload tests.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use app::services::{EMBEDDING_DIMENSIONS, Embedder};
use async_trait::async_trait;

/// Stands in for Ollama. Each word hashes into one of 768 buckets, so texts that share words
/// really are closer, and it can be told to fail whenever a batch contains a marker.
#[derive(Default)]
pub struct ScriptedEmbedder {
    pub fail_when_batch_contains: Mutex<Option<String>>,
    pub embedded: Mutex<Vec<String>>,
    pub failed_calls: Mutex<usize>,
    pub ollama_down: AtomicBool,
}

impl ScriptedEmbedder {
    pub fn fail_on(&self, marker: &str) {
        *self.fail_when_batch_contains.lock().unwrap() = Some(marker.to_string());
    }

    pub fn go_offline(&self) {
        self.ollama_down.store(true, Ordering::SeqCst);
    }

    pub fn heal(&self) {
        *self.fail_when_batch_contains.lock().unwrap() = None;
    }

    pub fn times_embedded(&self, chunk: &str) -> usize {
        self.embedded
            .lock()
            .unwrap()
            .iter()
            .filter(|text| text.as_str() == chunk)
            .count()
    }

    fn vector(text: &str) -> Vec<f32> {
        let mut vector = vec![0.0f32; EMBEDDING_DIMENSIONS];

        for word in text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
            let hash = word
                .to_lowercase()
                .bytes()
                .fold(5381usize, |h, b| h.wrapping_mul(33) ^ b as usize);

            vector[hash % EMBEDDING_DIMENSIONS] += 1.0;
        }

        vector
    }
}

#[async_trait]
impl Embedder for ScriptedEmbedder {
    async fn embed_documents(&self, texts: &[String]) -> laravel::Result<Vec<Vec<f32>>> {
        if let Some(marker) = self.fail_when_batch_contains.lock().unwrap().as_ref()
            && texts.iter().any(|text| text.contains(marker.as_str()))
        {
            *self.failed_calls.lock().unwrap() += 1;

            return Err(laravel::Error::msg("boom: the embedding server went away"));
        }

        self.embedded.lock().unwrap().extend(texts.iter().cloned());

        Ok(texts.iter().map(|text| Self::vector(text)).collect())
    }

    async fn embed_query(&self, text: &str) -> laravel::Result<Vec<f32>> {
        if self.ollama_down.load(Ordering::SeqCst) {
            return Err(laravel::Error::msg("connection refused"));
        }

        Ok(Self::vector(text))
    }
}

/// Forty paragraphs of about 900 bytes, each built around its own `topicNx` keyword. The
/// paragraph and sentence numbers appear in every sentence, so no two chunks share text and
/// per-chunk counts mean something.
pub fn long_document() -> String {
    (0..40)
        .map(|n| {
            (0..12)
                .map(|s| format!("Sentence {s} of paragraph {n} mentions topic{n}x and the quick brown fox."))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(
            "

",
        )
}

/// A one-page PDF with a real text layer and a correct cross-reference table.
pub fn pdf_with_text(text: &str) -> Vec<u8> {
    let escaped = text.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)");
    let content = format!("BT /F1 12 Tf 72 700 Td ({escaped}) Tj ET");

    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];

    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();

    for (number, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n{body}\nendobj\n", number + 1).bytes());
    }

    let xref_at = pdf.len();
    pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());

    for offset in offsets {
        pdf.extend(format!("{offset:010} 00000 n \n").bytes());
    }

    pdf.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );

    pdf
}
