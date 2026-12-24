use app::ingestion::chunker::{OVERLAP_BYTES, Span, TARGET_BYTES, split, split_with};

fn prose(sentences: usize) -> String {
    (0..sentences)
        .map(|n| format!("Sentence number {n} talks about topic {} in some detail.", n % 7))
        .collect::<Vec<_>>()
        .join(" ")
}

fn text_of<'a>(text: &'a str, span: &Span) -> &'a str {
    &text[span.start..span.end]
}

/// Every non-whitespace byte must belong to at least one chunk, or a fact could vanish.
fn assert_covers_everything(text: &str, spans: &[Span]) {
    let mut covered = vec![false; text.len()];

    for span in spans {
        covered[span.start..span.end].fill(true);
    }

    for (at, ch) in text.char_indices() {
        if !ch.is_whitespace() {
            assert!(covered[at], "byte {at} ({ch:?}) is in no chunk");
        }
    }
}

#[test]
fn short_text_is_a_single_chunk() {
    let text = "Just one short paragraph.";

    assert_eq!(
        split(text),
        [Span {
            start: 0,
            end: text.len()
        }]
    );
}

#[test]
fn empty_and_blank_text_make_no_chunks() {
    assert!(split("").is_empty());
    assert!(split("  \n\n \t ").is_empty());
}

#[test]
fn long_prose_is_covered_with_overlap_and_bounded_size() {
    let text = prose(400);
    let spans = split(&text);

    assert!(spans.len() > 10);
    assert_covers_everything(&text, &spans);

    for span in &spans {
        assert!(
            span.end - span.start <= TARGET_BYTES,
            "chunk of {} bytes",
            span.end - span.start
        );
    }

    for pair in spans.windows(2) {
        let (a, b) = (pair[0], pair[1]);

        assert!(b.start > a.start, "chunks must move forward");
        assert!(b.start < a.end, "consecutive chunks must overlap");
        assert!(
            a.end - b.start <= OVERLAP_BYTES + 60,
            "overlap grew to {}",
            a.end - b.start
        );
    }
}

#[test]
fn chunks_end_on_sentence_boundaries_when_the_text_has_them() {
    let text = prose(200);
    let spans = split(&text);

    for span in &spans[..spans.len() - 1] {
        assert!(
            text_of(&text, span).ends_with('.'),
            "cut mid-sentence: ...{:?}",
            &text_of(&text, span)[span.end - span.start - 20..]
        );
    }
}

#[test]
fn paragraph_breaks_are_preferred_over_sentence_breaks() {
    let paragraph = format!("{}.", "word ".repeat(120).trim_end());
    let text = format!("{paragraph}\n\n{paragraph}\n\n{paragraph}");
    let spans = split(&text);

    assert_eq!(text_of(&text, &spans[0]), paragraph);
}

#[test]
fn multibyte_text_is_never_cut_inside_a_character() {
    let text = "日本語のテキストです。".repeat(300) + &"héllo wörld ünïcode ".repeat(200);
    let spans = split(&text);

    assert!(spans.len() > 2);

    for span in &spans {
        assert!(text.is_char_boundary(span.start) && text.is_char_boundary(span.end));
    }

    assert_covers_everything(&text, &spans);
}

#[test]
fn text_with_no_whitespace_still_terminates_and_is_fully_covered() {
    let text = "a".repeat(5_000);
    let spans = split(&text);

    assert!(spans.len() >= 5);
    assert_covers_everything(&text, &spans);

    for pair in spans.windows(2) {
        assert!(pair[1].start > pair[0].start);
    }
}

#[test]
fn an_overlap_at_or_over_half_the_target_is_refused() {
    let result = std::panic::catch_unwind(|| split_with("some text", 100, 50));

    assert!(result.is_err());
}

#[test]
fn chunking_is_deterministic() {
    let text = prose(150);

    assert_eq!(split(&text), split(&text));
}
