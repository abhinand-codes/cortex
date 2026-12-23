# Cortex

A document-intelligence tool: upload documents, and Cortex builds its own semantic index so you can chat with them and get streamed answers with citations.

- **The vector index is written from scratch.** No vector database, no vector-search crate. See [`src/search/`](src/search).
- **Fully local, zero API cost.** Embeddings and answers come from [Ollama](https://ollama.com) running on your machine. No OpenAI or Anthropic keys are used anywhere.
- Built on [Laravel for Rust](https://laravel.com/rust/docs/installation) with an Inertia + React + TypeScript + Tailwind frontend.

> **Status: work in progress.** The vector index and its persistence are built and tested. The ingestion pipeline, chat endpoint and UI are next. This README only describes what exists.

## The vector index

[`VectorIndex`](src/search/index.rs) stores embeddings and returns the top-K most similar by cosine similarity. Search is approximate, using an HNSW graph, and an exhaustive baseline ships alongside it so the two can be checked against each other.

### Why HNSW and not IVF

| | IVF (inverted file) | HNSW (what Cortex uses) |
| --- | --- | --- |
| Idea | k-means clusters; scan only the nearest few | layered proximity graph; walk greedily toward the query |
| Needs training | yes, a clustering pass | no |
| Incremental inserts | clusters drift as data arrives, periodic re-clustering | native, one document at a time |
| Tuning | number of clusters probed, retuned as the corpus grows | one beam-width knob, `ef_search` |
| Cost | small and simple | more code, more memory (neighbour lists per vector) |

Cortex ingests documents continuously and has no offline "train" phase, so HNSW fits. The price is that search is approximate, which is why the correctness tests below exist.

### Design notes

- Vectors are normalised once on insert, so cosine similarity is a plain dot product at query time.
- Neighbour selection uses the diversity heuristic from the HNSW paper rather than "closest M", which keeps links spread across directions.
- A chunk's layer comes from a hash of its id, not a running RNG. The same chunk always lands on the same layer, so rebuilding the index from stored vectors on boot is reproducible.
- No dependencies were added for any of this: the graph, the heaps and the hashing are all in [`src/search/index.rs`](src/search/index.rs).

### Persistence

Embeddings are stored in SQLite as little-endian `f32` blobs on the `chunks` table ([`codec.rs`](src/search/codec.rs)). On boot the index is rebuilt from those rows, and the same `sync()` call pulls in chunks added later.

The web server and the queue worker are separate processes, so the worker can't insert into the server's memory. The worker writes embeddings to SQLite and the server syncs from there. Rebuilding the graph costs time proportional to corpus size, which is fine at local scale; serialising the graph itself would be the next step if it ever isn't.

### Correctness: tested against brute force

The tests in [`tests/vector_index.rs`](tests/vector_index.rs) compare the index to an independent reference that shares no code with it: f64 arithmetic on raw, un-normalised vectors using the textbook formula `a·b / (|a||b|)`.

| Test | What it proves |
| --- | --- |
| hand-worked 2-D example | ranks by angle, not magnitude; scores match numbers worked out by hand |
| indexed vs brute force, 300 vectors, 40 queries | the exact same top-10, in the same order |
| exact scan vs reference | the baseline itself is right |
| recall at scale, 1,500 vectors, 100 queries, default settings | **recall@10 = 0.981** |
| insertion order | different insertion orders give the same exact answer |
| incremental insert | a chunk added later is immediately searchable |
| bad input | wrong dimension, zero vector, NaN and duplicate ids are rejected |

The tests were also mutation-checked: skipping normalisation fails 5 of 8, and shrinking the search beam to 1 collapses recall to 0.083 and fails 3. The suite catches both a wrong score and a broken graph.

```sh
cargo test --test vector_index --test search_persistence
```

## Running it

Requires Rust 1.99+, Node.js, and the [Laravel CLI](https://laravel.com/rust/docs/installation).

```sh
laravel migrate   # SQLite, created on first run
laravel dev       # app on :8000, queue worker, and Vite
```

Ollama and the two models (`nomic-embed-text` for embeddings, `llama3.2` for answers) are needed once ingestion and chat land.

## License

MIT, see [LICENSE.md](LICENSE.md).
