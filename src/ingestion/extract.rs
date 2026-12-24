use std::panic::{AssertUnwindSafe, catch_unwind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Txt,
    Md,
    Pdf,
}

impl Kind {
    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "txt" => Some(Self::Txt),
            "md" | "markdown" => Some(Self::Md),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Md => "md",
            Self::Pdf => "pdf",
        }
    }
}

/// Plain text out of an uploaded file. Text and Markdown are used as written (headings are
/// useful signal for retrieval); PDFs go through `pdf-extract`.
pub async fn extract_text(kind: Kind, bytes: Vec<u8>) -> laravel::Result<String> {
    let text = match kind {
        Kind::Txt | Kind::Md => String::from_utf8_lossy(&bytes).into_owned(),
        Kind::Pdf => extract_pdf(bytes).await?,
    };

    let text = normalize(&text);

    if text.trim().is_empty() {
        return Err(laravel::Error::msg(
            "No text could be extracted. If this is a scanned PDF it has no text layer, and Cortex does not do OCR.",
        ));
    }

    Ok(text)
}

async fn extract_pdf(bytes: Vec<u8>) -> laravel::Result<String> {
    // pdf-extract parses untrusted input and is known to panic on some malformed files, so
    // it runs off the async threads and a panic becomes an ordinary failed step...
    let parsed = tokio::task::spawn_blocking(move || {
        catch_unwind(AssertUnwindSafe(|| pdf_extract::extract_text_from_mem(&bytes)))
    })
    .await
    .map_err(|error| laravel::Error::msg(format!("PDF extraction was interrupted: {error}")))?;

    match parsed {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(error)) => Err(laravel::Error::msg(format!("Could not read this PDF: {error}"))),
        Err(_) => Err(laravel::Error::msg("Could not read this PDF: it is malformed.")),
    }
}

/// Unix newlines, no BOM, no runs of blank lines. Chunk offsets refer to this text.
fn normalize(text: &str) -> String {
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut out = String::with_capacity(text.len());
    let mut blank_run = 0;

    for line in text.split('\n') {
        if line.trim().is_empty() {
            blank_run += 1;

            if blank_run > 1 {
                continue;
            }

            out.push('\n');
        } else {
            blank_run = 0;
            out.push_str(line.trim_end());
            out.push('\n');
        }
    }

    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_line_endings_bom_and_blank_runs() {
        let text = normalize("\u{feff}one\r\ntwo  \r\n\r\n\r\n\r\nthree\r");

        assert_eq!(text, "one\ntwo\n\nthree");
    }

    #[test]
    fn maps_extensions_case_insensitively() {
        assert_eq!(Kind::from_extension("PDF"), Some(Kind::Pdf));
        assert_eq!(Kind::from_extension("markdown"), Some(Kind::Md));
        assert_eq!(Kind::from_extension("docx"), None);
    }
}
