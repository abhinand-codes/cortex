use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap, HashSet};

pub type ChunkId = u64;

const MAX_LEVEL: usize = 16;
const LANES: usize = 8;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum IndexError {
    #[error("expected a {expected}-dimensional vector, got {actual}")]
    DimensionMismatch { expected: usize, actual: usize },
    #[error("a zero vector has no direction, so its cosine similarity is undefined")]
    ZeroVector,
    #[error("vectors may only contain finite numbers")]
    NonFinite,
    #[error("chunk {0} is already indexed")]
    Duplicate(ChunkId),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub id: ChunkId,
    /// Cosine similarity in `[-1, 1]`.
    pub score: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Params {
    /// Links kept per node on upper layers. Layer 0 keeps twice as many.
    pub m: usize,
    /// Candidate list size while inserting. Higher builds a better graph, slower.
    pub ef_construction: usize,
    /// Candidate list size while searching. Higher raises recall, slower.
    pub ef_search: usize,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            m: 16,
            ef_construction: 200,
            ef_search: 64,
        }
    }
}

struct Node {
    id: ChunkId,
    /// `links[level]` holds this node's neighbours on that layer.
    links: Vec<Vec<u32>>,
}

pub struct VectorIndex {
    dim: usize,
    params: Params,
    /// Unit-length vectors, node-major. With unit vectors cosine similarity is a dot product.
    data: Vec<f32>,
    nodes: Vec<Node>,
    slots: HashMap<ChunkId, u32>,
    entry: Option<u32>,
    top_level: usize,
}

impl VectorIndex {
    pub fn new(dim: usize) -> Self {
        Self::with_params(dim, Params::default())
    }

    pub fn with_params(dim: usize, params: Params) -> Self {
        assert!(dim > 0, "a vector index needs at least one dimension");
        assert!(params.m >= 2, "m must be at least 2");

        Self {
            dim,
            params,
            data: Vec::new(),
            nodes: Vec::new(),
            slots: HashMap::new(),
            entry: None,
            top_level: 0,
        }
    }

    pub fn dim(&self) -> usize {
        self.dim
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn contains(&self, id: ChunkId) -> bool {
        self.slots.contains_key(&id)
    }

    pub fn insert(&mut self, id: ChunkId, vector: &[f32]) -> Result<(), IndexError> {
        if self.slots.contains_key(&id) {
            return Err(IndexError::Duplicate(id));
        }

        let unit = self.normalized(vector)?;
        let node = self.nodes.len() as u32;
        let level = level_for(id, self.params.m);

        self.data.extend_from_slice(&unit);
        self.nodes.push(Node {
            id,
            links: vec![Vec::new(); level + 1],
        });
        self.slots.insert(id, node);

        let Some(entry) = self.entry else {
            self.entry = Some(node);
            self.top_level = level;
            return Ok(());
        };

        let mut entries = vec![entry];

        for layer in (level + 1..=self.top_level).rev() {
            entries = vec![self.search_layer(&unit, &entries, 1, layer)[0].node];
        }

        for layer in (0..=level.min(self.top_level)).rev() {
            let found = self.search_layer(&unit, &entries, self.params.ef_construction, layer);
            let chosen = self.select_neighbors(&found, self.params.m);

            self.nodes[node as usize].links[layer] = chosen.clone();

            for &neighbor in &chosen {
                self.nodes[neighbor as usize].links[layer].push(node);

                if self.nodes[neighbor as usize].links[layer].len() > self.max_links(layer) {
                    let pruned = self.prune_links(neighbor, layer);
                    self.nodes[neighbor as usize].links[layer] = pruned;
                }
            }

            entries = found.iter().map(|scored| scored.node).collect();
        }

        if level > self.top_level {
            self.entry = Some(node);
            self.top_level = level;
        }

        Ok(())
    }

    /// Approximate top-`k` by cosine similarity, best first.
    pub fn search(&self, query: &[f32], k: usize) -> Result<Vec<Hit>, IndexError> {
        self.search_with_ef(query, k, self.params.ef_search)
    }

    /// Like [`search`](Self::search) with an explicit candidate list size. With `ef` at or
    /// above the index size the walk visits every reachable node, so the result is exact.
    pub fn search_with_ef(&self, query: &[f32], k: usize, ef: usize) -> Result<Vec<Hit>, IndexError> {
        let unit = self.normalized(query)?;

        let Some(entry) = self.entry else {
            return Ok(Vec::new());
        };

        if k == 0 {
            return Ok(Vec::new());
        }

        let mut entries = vec![entry];

        for layer in (1..=self.top_level).rev() {
            entries = vec![self.search_layer(&unit, &entries, 1, layer)[0].node];
        }

        let found = self.search_layer(&unit, &entries, ef.max(k), 0);

        Ok(found.into_iter().take(k).map(|s| self.hit(s)).collect())
    }

    /// Exhaustive top-`k`: scores every stored vector. The correctness baseline for
    /// [`search`](Self::search).
    pub fn search_exact(&self, query: &[f32], k: usize) -> Result<Vec<Hit>, IndexError> {
        let unit = self.normalized(query)?;

        let mut scored: Vec<Scored> = (0..self.nodes.len() as u32)
            .map(|node| Scored {
                score: dot(&unit, self.vector(node)),
                node,
            })
            .collect();

        scored.sort_unstable_by(|a, b| b.cmp(a));

        Ok(scored.into_iter().take(k).map(|s| self.hit(s)).collect())
    }

    fn hit(&self, scored: Scored) -> Hit {
        Hit {
            id: self.nodes[scored.node as usize].id,
            score: scored.score,
        }
    }

    fn vector(&self, node: u32) -> &[f32] {
        let start = node as usize * self.dim;

        &self.data[start..start + self.dim]
    }

    fn max_links(&self, layer: usize) -> usize {
        if layer == 0 { self.params.m * 2 } else { self.params.m }
    }

    fn normalized(&self, vector: &[f32]) -> Result<Vec<f32>, IndexError> {
        if vector.len() != self.dim {
            return Err(IndexError::DimensionMismatch {
                expected: self.dim,
                actual: vector.len(),
            });
        }

        if !vector.iter().all(|x| x.is_finite()) {
            return Err(IndexError::NonFinite);
        }

        let norm = vector.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>().sqrt();

        if norm == 0.0 {
            return Err(IndexError::ZeroVector);
        }

        Ok(vector.iter().map(|&x| (f64::from(x) / norm) as f32).collect())
    }

    /// Best-first beam search on one layer. Returns up to `ef` nodes, most similar first.
    fn search_layer(&self, query: &[f32], entries: &[u32], ef: usize, layer: usize) -> Vec<Scored> {
        let mut visited: HashSet<u32> = entries.iter().copied().collect();
        let mut frontier: BinaryHeap<Scored> = BinaryHeap::new();
        let mut best: BinaryHeap<Reverse<Scored>> = BinaryHeap::new();

        for &node in entries {
            let scored = Scored {
                score: dot(query, self.vector(node)),
                node,
            };

            frontier.push(scored);
            best.push(Reverse(scored));
        }

        while best.len() > ef {
            best.pop();
        }

        while let Some(current) = frontier.pop() {
            if best.len() >= ef && current.score < worst_score(&best) {
                break;
            }

            for &next in &self.nodes[current.node as usize].links[layer] {
                if !visited.insert(next) {
                    continue;
                }

                let scored = Scored {
                    score: dot(query, self.vector(next)),
                    node: next,
                };

                if best.len() < ef || scored.score > worst_score(&best) {
                    frontier.push(scored);
                    best.push(Reverse(scored));

                    if best.len() > ef {
                        best.pop();
                    }
                }
            }
        }

        best.into_sorted_vec().into_iter().map(|Reverse(s)| s).collect()
    }

    /// Picks up to `m` links from `candidates` (most similar first). A candidate is kept
    /// only if it is closer to the base node than to every neighbour already kept, which
    /// spreads links across directions instead of piling them into one cluster. Leftover
    /// slots are filled with the skipped candidates so the graph stays connected.
    fn select_neighbors(&self, candidates: &[Scored], m: usize) -> Vec<u32> {
        let mut chosen: Vec<Scored> = Vec::with_capacity(m);
        let mut skipped: Vec<Scored> = Vec::new();

        for &candidate in candidates {
            if chosen.len() == m {
                break;
            }

            let diverse = chosen
                .iter()
                .all(|kept| candidate.score > dot(self.vector(candidate.node), self.vector(kept.node)));

            if diverse {
                chosen.push(candidate);
            } else {
                skipped.push(candidate);
            }
        }

        for candidate in skipped {
            if chosen.len() == m {
                break;
            }

            chosen.push(candidate);
        }

        chosen.into_iter().map(|scored| scored.node).collect()
    }

    fn prune_links(&self, node: u32, layer: usize) -> Vec<u32> {
        let mut scored: Vec<Scored> = self.nodes[node as usize].links[layer]
            .iter()
            .map(|&other| Scored {
                score: dot(self.vector(node), self.vector(other)),
                node: other,
            })
            .collect();

        scored.sort_unstable_by(|a, b| b.cmp(a));

        self.select_neighbors(&scored, self.max_links(layer))
    }
}

#[derive(Clone, Copy)]
struct Scored {
    score: f32,
    node: u32,
}

impl PartialEq for Scored {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Scored {}

impl PartialOrd for Scored {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Scored {
    /// Higher similarity is greater; ties go to the earlier-inserted node so results are stable.
    fn cmp(&self, other: &Self) -> Ordering {
        self.score
            .total_cmp(&other.score)
            .then_with(|| other.node.cmp(&self.node))
    }
}

fn worst_score(best: &BinaryHeap<Reverse<Scored>>) -> f32 {
    best.peek().map_or(f32::NEG_INFINITY, |worst| worst.0.score)
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let ((a, a_tail), (b, b_tail)) = (a.as_chunks::<LANES>(), b.as_chunks::<LANES>());
    let tail: f32 = a_tail.iter().zip(b_tail).map(|(x, y)| x * y).sum();

    let mut lanes = [0.0f32; LANES];

    for (x, y) in a.iter().zip(b) {
        for lane in 0..LANES {
            lanes[lane] += x[lane] * y[lane];
        }
    }

    lanes.iter().sum::<f32>() + tail
}

/// Layer for a chunk, drawn from an exponential distribution as HNSW prescribes, but
/// derived from a hash of the chunk id rather than a running RNG. The same chunk always
/// lands on the same layer, so rebuilding the index from stored vectors on boot is
/// reproducible whatever order the rows come back in.
fn level_for(id: ChunkId, m: usize) -> usize {
    let mut z = id.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;

    let unit = ((z >> 11) + 1) as f64 / (1u64 << 53) as f64;
    let level = (-unit.ln() / (m as f64).ln()) as usize;

    level.min(MAX_LEVEL)
}
