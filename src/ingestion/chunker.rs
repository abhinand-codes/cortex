//! Splits extracted text into overlapping chunks for embedding.
//!
//! **Size.** 1,000 bytes is about 250 tokens of English, roughly one to three paragraphs.
//! That is small enough that one chunk is about one idea, so its embedding is specific
//! rather than a blur of several topics, and large enough to carry the context an answer
//! needs. It also sits far inside `nomic-embed-text`'s context window. Four chunks of
//! context in a prompt is about 1,000 tokens, which leaves `llama3.2` plenty of room.
//!
//! **Overlap.** 200 bytes (20%). A fact that straddles a boundary would otherwise be cut
//! in half and match neither side well; with overlap it lands whole in at least one chunk.
//! More overlap multiplies storage and near-duplicate hits for little gain.
//!
//! **Boundaries.** A chunk ends at the last paragraph break in its window, failing that
//! the last sentence end, failing that the last whitespace, so chunks rarely cut a sentence
//! or word. Only a window with no whitespace at all (a long hash, say) is cut hard.
//!
//! Offsets are byte offsets into the extracted text, always on `char` boundaries.

pub const TARGET_BYTES: usize = 1_000;
pub const OVERLAP_BYTES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

pub fn split(text: &str) -> Vec<Span> {
    split_with(text, TARGET_BYTES, OVERLAP_BYTES)
}

pub fn split_with(text: &str, target: usize, overlap: usize) -> Vec<Span> {
    assert!(
        overlap < target / 2,
        "overlap must be under half the target so every chunk moves forward"
    );

    let mut spans = Vec::new();
    let mut start = skip_whitespace(text, 0);

    while start < text.len() {
        let limit = floor_boundary(text, (start + target).min(text.len()));

        let end = if limit == text.len() {
            limit
        } else {
            trim_end(text, start, break_point(text, start + target / 2, limit))
        };

        spans.push(Span { start, end });

        if end == text.len() {
            break;
        }

        start = next_start(text, start, end, overlap);
    }

    spans
}

/// Where the next chunk begins: `overlap` bytes before this one's end, nudged forward to the
/// start of a word when one lies inside the chunk.
fn next_start(text: &str, start: usize, end: usize, overlap: usize) -> usize {
    let rewound = ceil_boundary(text, end - overlap);
    let rest = &text[rewound..end];

    let at_word_start =
        rewound == 0 || text[..rewound].ends_with(char::is_whitespace) || rest.starts_with(char::is_whitespace);

    let candidate = if at_word_start {
        skip_whitespace(text, rewound)
    } else {
        match rest.find(char::is_whitespace) {
            Some(gap) => skip_whitespace(text, rewound + gap),
            None => rewound,
        }
    };

    if candidate > start && candidate < end {
        candidate
    } else {
        rewound.max(start + 1)
    }
}

/// End of a chunk: the last paragraph break in `lo..hi`, else the last sentence end, else
/// the last whitespace, else `hi`.
fn break_point(text: &str, lo: usize, hi: usize) -> usize {
    let lo = ceil_boundary(text, lo);
    let window = &text[lo..hi];

    if let Some(at) = window.rfind("\n\n") {
        return lo + at;
    }

    let sentence_end = [". ", "? ", "! ", ".\n", "?\n", "!\n"]
        .iter()
        .filter_map(|stop| window.rfind(stop))
        .max();

    if let Some(at) = sentence_end {
        return lo + at + 1;
    }

    match window.rfind(char::is_whitespace) {
        Some(at) => lo + at,
        None => hi,
    }
}

fn trim_end(text: &str, start: usize, end: usize) -> usize {
    start + text[start..end].trim_end().len()
}

fn skip_whitespace(text: &str, from: usize) -> usize {
    from + (text.len() - from - text[from..].trim_start().len())
}

fn floor_boundary(text: &str, mut at: usize) -> usize {
    while !text.is_char_boundary(at) {
        at -= 1;
    }

    at
}

fn ceil_boundary(text: &str, mut at: usize) -> usize {
    while !text.is_char_boundary(at) {
        at += 1;
    }

    at
}
