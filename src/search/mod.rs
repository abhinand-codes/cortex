//! Cortex's own vector index. Nothing here is borrowed from a vector database crate.
//!
//! # Why HNSW and not IVF
//!
//! Two structures were considered for beating brute-force search:
//!
//! * **IVF (inverted file)** clusters the corpus with k-means and scans only the few
//!   clusters nearest the query. It is small and simple, but it needs a training pass,
//!   its clusters go stale as documents arrive, and recall depends on how many clusters
//!   are probed, which has to be re-tuned as the corpus grows.
//! * **HNSW (hierarchical navigable small world)** keeps a layered proximity graph and
//!   walks it greedily toward the query. It needs no training, takes incremental inserts
//!   natively (documents are ingested one at a time), and reaches high recall at low
//!   latency. The cost is more code and more memory: every vector carries its neighbour
//!   lists.
//!
//! Cortex ingests documents continuously and has no offline "train" phase, so HNSW fits.
//! The price is that search is *approximate*; [`VectorIndex::search_exact`] is the
//! brute-force baseline and the test suite proves the two agree.

pub mod codec;
mod index;

pub use index::{ChunkId, Hit, IndexError, Params, VectorIndex};
