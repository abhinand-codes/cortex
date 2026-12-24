mod support;

use app::ingestion::extract::{Kind, extract_text};
use support::pdf_with_text;

#[tokio::test]
async fn text_is_extracted_from_a_pdf() {
    let pdf = pdf_with_text("Cosine similarity measures the angle between two vectors.");

    let text = extract_text(Kind::Pdf, pdf).await.unwrap();

    assert!(
        text.contains("Cosine similarity measures the angle between two vectors"),
        "got: {text:?}"
    );
}

#[tokio::test]
async fn a_pdf_with_parentheses_and_backslashes_survives_escaping() {
    let text = extract_text(Kind::Pdf, pdf_with_text("f(x) = a\\b")).await.unwrap();

    assert!(text.contains("f(x) = a\\b"), "got: {text:?}");
}

#[tokio::test]
async fn garbage_that_claims_to_be_a_pdf_is_an_error_not_a_panic() {
    let error = extract_text(Kind::Pdf, b"%PDF-1.4 this is not really a pdf".to_vec())
        .await
        .unwrap_err()
        .to_string();

    assert!(error.contains("PDF"), "got: {error}");
}

#[tokio::test]
async fn truncating_a_valid_pdf_never_panics_the_worker() {
    let pdf = pdf_with_text("A perfectly good sentence about vector indexes.");

    for cut in (0..pdf.len()).step_by(7) {
        let _ = extract_text(Kind::Pdf, pdf[..cut].to_vec()).await;
    }
}

#[tokio::test]
async fn markdown_keeps_its_headings_and_text_files_are_decoded() {
    let markdown = extract_text(Kind::Md, b"# Title\r\n\r\nSome *emphasis*.\r\n".to_vec())
        .await
        .unwrap();
    let plain = extract_text(Kind::Txt, "caf\u{e9} au lait".as_bytes().to_vec())
        .await
        .unwrap();

    assert_eq!(markdown, "# Title\n\nSome *emphasis*.");
    assert_eq!(plain, "café au lait");
}

#[tokio::test]
async fn empty_files_are_rejected_with_an_explanation() {
    for kind in [Kind::Txt, Kind::Md] {
        let error = extract_text(kind, b" \n\n ".to_vec()).await.unwrap_err().to_string();

        assert!(error.contains("No text could be extracted"), "got: {error}");
    }
}
