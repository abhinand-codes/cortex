//! Correctness proof for the from-scratch vector index.
//!
//! Every test measures the index against `reference_top_k` below, which shares no code
//! with it: it works in f64 on the raw, un-normalised vectors and applies the textbook
//! formula `a·b / (|a||b|)`.

use app::search::{IndexError, Params, VectorIndex};

/// Independent brute-force cosine ranking. Ties break toward the lower id.
fn reference_top_k(corpus: &[(u64, Vec<f32>)], query: &[f32], k: usize) -> Vec<(u64, f64)> {
    let mut ranked: Vec<(u64, f64)> = corpus.iter().map(|(id, vector)| (*id, cosine(vector, query))).collect();

    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    ranked.truncate(k);

    ranked
}

fn cosine(a: &[f32], b: &[f32]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| f64::from(*x) * f64::from(*y)).sum();
    let norm = |v: &[f32]| v.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>().sqrt();

    dot / (norm(a) * norm(b))
}

/// Deterministic generator so every run sees the same data.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Roughly normal, from the sum of four uniforms.
    fn gaussian(&mut self) -> f32 {
        (0..4).map(|_| self.unit()).sum::<f32>() - 2.0
    }

    fn vector(&mut self, dim: usize) -> Vec<f32> {
        (0..dim).map(|_| self.gaussian()).collect()
    }
}

/// Embedding-like data: points scattered around a handful of topic centres.
fn clustered_corpus(count: usize, dim: usize, clusters: usize, seed: u64) -> Vec<(u64, Vec<f32>)> {
    let mut rng = Rng(seed);
    let centres: Vec<Vec<f32>> = (0..clusters).map(|_| rng.vector(dim)).collect();

    (0..count as u64)
        .map(|id| {
            let centre = &centres[(rng.next_u64() % clusters as u64) as usize];
            let vector = centre.iter().map(|c| c + 0.4 * rng.gaussian()).collect();

            (id, vector)
        })
        .collect()
}

fn build(corpus: &[(u64, Vec<f32>)], params: Params) -> VectorIndex {
    let mut index = VectorIndex::with_params(corpus[0].1.len(), params);

    for (id, vector) in corpus {
        index.insert(*id, vector).unwrap();
    }

    index
}

fn ids(hits: &[app::search::Hit]) -> Vec<u64> {
    hits.iter().map(|hit| hit.id).collect()
}

#[test]
fn ranks_a_hand_worked_example_by_angle_not_magnitude() {
    // Query (1, 0). Cosine similarity to each point, worked by hand:
    //   1 (1, 0)      -> 1 / 1                 = 1.0
    //   5 (2, 0.1)    -> 2 / sqrt(4.01)        = 0.99875   (twice as long, barely rotated)
    //   2 (1, 1)      -> 1 / sqrt(2)           = 0.70711
    //   3 (0, 1)      -> 0                     = 0.0
    //   4 (-1, 0)     -> -1                    = -1.0
    let mut index = VectorIndex::new(2);

    for (id, vector) in [
        (1, [1.0, 0.0]),
        (2, [1.0, 1.0]),
        (3, [0.0, 1.0]),
        (4, [-1.0, 0.0]),
        (5, [2.0, 0.1]),
    ] {
        index.insert(id, &vector).unwrap();
    }

    let hits = index.search(&[1.0, 0.0], 5).unwrap();

    assert_eq!(ids(&hits), [1, 5, 2, 3, 4]);

    let expected_scores = [1.0, 0.99875, std::f32::consts::FRAC_1_SQRT_2, 0.0, -1.0];

    for (hit, expected) in hits.iter().zip(expected_scores) {
        assert!(
            (hit.score - expected).abs() < 1e-4,
            "chunk {} scored {}, expected {expected}",
            hit.id,
            hit.score
        );
    }
}

#[test]
fn indexed_search_returns_exactly_the_brute_force_top_k_on_a_small_dataset() {
    let corpus = clustered_corpus(300, 16, 6, 7);
    let index = build(&corpus, Params::default());
    let mut rng = Rng(99);

    for _ in 0..40 {
        let query = rng.vector(16);
        let expected = reference_top_k(&corpus, &query, 10);

        let hits = index.search_with_ef(&query, 10, corpus.len()).unwrap();

        assert_eq!(
            ids(&hits),
            expected.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            "indexed top-10 differs from brute force"
        );

        for (hit, (_, cosine)) in hits.iter().zip(&expected) {
            assert!((f64::from(hit.score) - cosine).abs() < 1e-5);
        }
    }
}

#[test]
fn exact_scan_agrees_with_the_independent_reference() {
    let corpus = clustered_corpus(500, 24, 8, 21);
    let index = build(&corpus, Params::default());
    let mut rng = Rng(5);

    for _ in 0..25 {
        let query = rng.vector(24);

        assert_eq!(
            ids(&index.search_exact(&query, 15).unwrap()),
            reference_top_k(&corpus, &query, 15)
                .iter()
                .map(|(id, _)| *id)
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn default_search_keeps_high_recall_against_brute_force_at_scale() {
    let corpus = clustered_corpus(1500, 32, 20, 3);
    let index = build(
        &corpus,
        Params {
            ef_construction: 100,
            ..Params::default()
        },
    );
    let mut rng = Rng(1234);
    let (queries, k) = (100, 10);
    let mut found = 0;

    for _ in 0..queries {
        let query = rng.vector(32);
        let expected: Vec<u64> = reference_top_k(&corpus, &query, k).iter().map(|(id, _)| *id).collect();

        found += ids(&index.search(&query, k).unwrap())
            .iter()
            .filter(|id| expected.contains(id))
            .count();
    }

    let recall = found as f64 / (queries * k) as f64;
    eprintln!(
        "recall@{k} over {queries} queries on {} vectors: {recall:.4}",
        corpus.len()
    );

    assert!(recall >= 0.95, "recall@{k} was only {recall:.4}");
}

#[test]
fn insertion_order_does_not_change_the_exact_answer() {
    let corpus = clustered_corpus(250, 12, 5, 11);
    let mut reversed = corpus.clone();
    reversed.reverse();

    let forward = build(&corpus, Params::default());
    let backward = build(&reversed, Params::default());
    let query = Rng(8).vector(12);

    assert_eq!(
        ids(&forward.search_with_ef(&query, 10, 250).unwrap()),
        ids(&backward.search_with_ef(&query, 10, 250).unwrap())
    );
}

#[test]
fn a_chunk_inserted_later_is_immediately_searchable() {
    let corpus = clustered_corpus(200, 16, 4, 2);
    let mut index = build(&corpus, Params::default());
    let newcomer = Rng(777).vector(16);

    assert!(!index.contains(9_999));

    index.insert(9_999, &newcomer).unwrap();

    let hits = index.search(&newcomer, 1).unwrap();

    assert_eq!(hits[0].id, 9_999);
    assert!((hits[0].score - 1.0).abs() < 1e-5);
    assert_eq!(index.len(), 201);
}

#[test]
fn rejects_vectors_it_cannot_score() {
    let mut index = VectorIndex::new(3);
    index.insert(1, &[1.0, 2.0, 3.0]).unwrap();

    assert_eq!(
        index.insert(2, &[1.0, 2.0]),
        Err(IndexError::DimensionMismatch { expected: 3, actual: 2 })
    );
    assert_eq!(index.insert(2, &[0.0, 0.0, 0.0]), Err(IndexError::ZeroVector));
    assert_eq!(index.insert(2, &[1.0, f32::NAN, 0.0]), Err(IndexError::NonFinite));
    assert_eq!(index.insert(1, &[3.0, 2.0, 1.0]), Err(IndexError::Duplicate(1)));
    assert_eq!(
        index.search(&[1.0, 2.0], 1),
        Err(IndexError::DimensionMismatch { expected: 3, actual: 2 })
    );
    assert_eq!(index.len(), 1);
}

#[test]
fn an_empty_index_returns_no_hits() {
    let index = VectorIndex::new(4);

    assert!(index.search(&[1.0, 0.0, 0.0, 0.0], 5).unwrap().is_empty());
    assert!(index.search_exact(&[1.0, 0.0, 0.0, 0.0], 5).unwrap().is_empty());
}
