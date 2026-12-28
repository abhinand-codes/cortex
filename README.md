# Cortex

A document-intelligence tool: upload documents, and Cortex builds its own semantic index so you can chat with them and get streamed answers with citations.

- **The vector index is written from scratch.** No vector database, no vector-search crate. See [`src/search/`](src/search).
- **Fully local, zero API cost.** Embeddings and answers come from [Ollama](https://ollama.com) running on your machine. No OpenAI or Anthropic keys are used anywhere.
- Built on [Laravel for Rust](https://laravel.com/rust/docs/installation) with an Inertia + React + TypeScript + Tailwind frontend.

> **Status: work in progress.** The vector index, ingestion pipeline, streaming chat and UI are built and tested. This README only describes what exists.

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

## Ingestion pipeline

Uploading a `.txt`, `.md` or `.pdf` starts a durable [workflow](https://laravel.com/rust/docs/workflows) (`documents.ingest`) on the queue worker. Each stage is a named step whose result is recorded:

| Step | What it does |
| --- | --- |
| `extract` | text from the file; PDFs go through [`pdf-extract`](https://crates.io/crates/pdf-extract), run off the async threads so a malformed PDF can't take the worker down |
| `chunk` | overlapping chunks with byte offsets |
| `embed 0`, `embed 1`, ... | **one step per batch of 8 chunks**, embedded with `nomic-embed-text` on local Ollama |
| `index` | verifies every chunk has a vector; the server's index then syncs from SQLite |
| `ready` | marks the document ready |

**Resumable by construction.** A step that has a recorded result is never run again. If `embed 5` fails, steps `embed 0` to `embed 4` stay recorded, the failing step retries with backoff (4 tries), and once it succeeds the run carries on from there. At most one batch of work can be lost, never the whole file. If a step runs out of retries the document is marked `failed` with the reason, and `laravel workflow:retry <id>` resumes it from the failing step. Steps are also idempotent: the embed step only touches chunks that have no vector yet, so a step that crashed after working but before recording is safe to run again.

This is covered by a test that makes the embedder fail partway through a 40-paragraph document, then asserts that earlier batches ran exactly once and that no chunk was ever embedded twice. Embedding the whole file in a single step makes that test fail.

### Chunking

About 1,000 bytes (roughly 250 tokens) with 200 bytes (20%) of overlap. Small enough that a chunk is about one idea, so its embedding is specific; large enough to carry the context an answer needs; and several chunks fit in `llama3.2`'s prompt with room to spare. The overlap means a fact that straddles a boundary lands whole in at least one chunk. Chunks end on the last paragraph break in their window, else the last sentence end, else the last space, so they rarely cut a sentence or word. See [`chunker.rs`](src/ingestion/chunker.rs).

### Embeddings

`nomic-embed-text` expects a task prefix on every input (`search_document: ` for chunks, `search_query: ` for questions) and quality drops without it, so Cortex adds them. Embedding goes through Laravel's AI SDK with the provider pinned to `ollama`, which calls Ollama's OpenAI-compatible `/v1/embeddings` endpoint. That is the same local server and model as the older `/api/embeddings` endpoint. The embedder sits behind a trait so tests can swap in one that fails on cue.

### API

| | |
| --- | --- |
| `POST /api/documents` | multipart upload, field `file`; `201` with the document |
| `GET /api/documents` | all documents, newest first, with `status`, `chunk_count`, `embedded_count` |
| `GET /api/documents/{id}` | one document, for progress polling |
| `DELETE /api/documents/{id}` | removes the document, its chunks and its stored file |

`status` moves through `queued`, `extracting`, `chunking`, `embedding`, `indexing`, `ready` (or `failed`, with `error`). Uploads are limited to 50 MB, validated by extension, and PDFs are also checked by their content, so a text file renamed to `.pdf` is refused.

There are no accounts: Cortex is a single-user local tool, the server binds to `127.0.0.1`, and anyone who can reach it can upload. Don't expose it to a network as is.

## Chat

`POST /api/chat` with `{ "question": "...", "history": [{ "role": "user" | "assistant", "content": "..." }] }` (history optional, last 6 turns used). The reply is a server-sent event stream:

| Event | Payload |
| --- | --- |
| `sources` | the retrieved chunks, numbered: `n`, `document_name`, `position`, `start_offset`, `end_offset`, `score`, `content`. Sent **before** the first token |
| `token` | `{ "delta": "..." }`, one per piece of the answer |
| `done` | `{ "total_tokens": n }` |
| `error` | `{ "message": "..." }` if generation fails after the stream has started |

A problem before the stream starts, such as Ollama not running, is a plain `503` with a message, so a client can show a real error state.

**How an answer is made.** The question is embedded (with the `search_query:` prefix), the index returns its nearest chunks, chunks scoring under 0.40 cosine similarity are dropped, and the top five go to `llama3.2` as numbered sources with instructions to answer only from them and cite `[n]`. If nothing clears the threshold, Cortex says it couldn't find anything relevant and **does not call the model at all**. Chunks of deleted documents are filtered out even while the in-memory index still holds them.

### Why SSE and not WebSockets

The stream is one-way (server to browser) and belongs to a single request. SSE needs no extra infrastructure; WebSockets through Reverb would add a socket server and channel auth for no benefit here. It also fits the framework's AI SDK, which streams over SSE natively and cancels the upstream Ollama request the moment the browser disconnects. The client reads it with `fetch`, not `EventSource`, because the question is a `POST`.

### Measured on this machine

CPU only (integrated graphics), `llama3.2` 3B, five 1,000-byte chunks as context:

- sources appear in **under 1 s**
- first token after **about 14 s**, with the model already warm. That is prompt processing of roughly 1,400 tokens on a CPU, not model loading
- then about 12 tokens/s

Fewer chunks would be faster and would cost recall. A GPU would change this completely.

### Known limits

- A 3B model follows "cite your sources" most of the time but not always, and sometimes paraphrases badly. Every retrieved source is returned in the `sources` event whether or not the model cites it, so a reader can always check.
- Retrieval uses only the latest question, so a follow-up like "and the second one?" retrieves poorly. History is passed to the model, but not used for search.

## The interface

Two views, Inertia + React + TypeScript + Tailwind v4: **Ask** (chat) and **Library** (upload).

**Visual identity: a research notebook that turns into an instrument panel at night.** It is a developer tool for people who read, so answers are set like prose and the machinery is set like instrument labels. Newsreader (serif) for reading, IBM Plex Mono for anything that is data, Instrument Sans for controls. Warm paper and ink by day, graphite-green and bone by night, hairline rules instead of cards and shadows, and a single amber signal colour reserved for what is live or cited. Fonts are bundled, so the page never calls out to a CDN. The palette was contrast-checked for both themes: every text pair clears WCAG AA (4.5:1) and control edges clear 3:1.

- **The pipeline is shown, not faked.** Each document row has a ruler with a tick per stage (upload, extract, chunk, embed, index, ready). Upload progress comes from the browser, everything after from the document's real `status`, `chunk_count` and `embedded_count`, so while a document ingests you watch `24/95` climb as the worker embeds batches.
- **Answers stream token by token** over SSE. Sources appear first, then a status line says what the model is doing ("Found 5 passages in 1 document. llama3.2 is reading them · 8.4s") and shows skeleton lines until the first token, which on a CPU can take a while.
- **Citations are checkable.** `[n]` in an answer is a button: hover highlights its passage and click opens it in full, in a side panel on wide screens and a bottom sheet on phones. Sources the model retrieved but did not cite are dimmed, a citation to a source that was never retrieved is struck through, and if the model cites nothing the page says so.
- **Real states, not spinners.** Loading skeletons, an empty library, an empty chat, per-file upload errors, a failed ingestion with its reason, a load error with retry, Ollama not running or a model not pulled (with the exact command that fixes it), and a failure mid-answer with "Ask again".
- **Responsive by redesign.** Below 1024px the sidebar becomes a top bar and bottom tabs, the source panel becomes a bottom sheet, drag-and-drop gains a "Choose files" button, and the composer stays pinned above the tab bar.
- **Dark mode** is its own palette, not inverted colours, and follows the system until you toggle it.

```sh
npm run check        # lint + format, warnings are errors
npm run types:check
npm test             # frontend unit tests (answer parser, SSE reader)
```

## Evaluation

Tested against four real documents: the Wikipedia articles on the **red fox** (88 chunks) and **tides** (95), the full text of **Alice's Adventures in Wonderland** from Project Gutenberg (231), and an 8-page **GPO PDF** from 1997 (29). Five questions, each with its answer checked against the source text: four answerable, plus one the documents cannot answer. [`evaluation/run.py`](evaluation/run.py) grades three things separately: did **retrieval** surface the evidence, is the **answer** right, and do the **citations** point at a passage that contains the evidence.

| | Baseline | After one prompt change |
| --- | --- | --- |
| Retrieval: evidence in the top 5 passages | 4 / 4 | 4 / 4 |
| Answer correct (see note) | 4 / 5 | 4 / 5 and one partly correct |
| Citations that point at the evidence | 3 / 4 | 2 / 4, the other two partly |
| Refuses the unanswerable question | yes | yes |

The prompt change was one revision, made after the baseline: "read all the sources" and temperature 0. It fixed the worst failure and cost some precision, so it is not a clear win, and five questions is far too few to claim a difference. Both runs are in [`evaluation/results/`](evaluation/results).

What the numbers hide:

- **Retrieval is the strong part.** The right passage was always in the top five, and the exact-match tests against brute force show the index itself is not losing neighbours.
- **The 3B model is the weak part.** On "why does Alice run after the White Rabbit?" the evidence was ranked 5th, the baseline answered about a different scene and cited the wrong passages, and the revised prompt found the right one but still blended in a wrong detail. It also tends to over-quote. This is what a small local model does, and it is why every source is shown in full next to the answer.
- **The relevance floor does not do much.** An unrelated question ("capital of Australia") still retrieved five passages at 0.57 to 0.68 similarity, while relevant ones scored 0.71 to 0.88, so the 0.40 cutoff never fires on `nomic-embed-text`. It refused correctly because the model chose to, not because Cortex stopped it. A fixed cutoff would also hurt vague questions, whose best match can be lower.
- **A real PDF exposed two extraction bugs** a hand-built one could not (hyphenated line breaks and unmapped glyphs). Both are fixed and tested.
- **Latency on this CPU-only machine:** first token 12 to 19 s with the model warm and 30 s with a cold load, as described above.

## Running it

Requires Rust 1.99+, Node.js, and the [Laravel CLI](https://laravel.com/rust/docs/installation).

```sh
laravel migrate   # SQLite, created on first run
laravel dev       # app on :8000, queue worker, and Vite
```

Ollama and the two models are required: `ollama pull nomic-embed-text` (embeddings) and `ollama pull llama3.2` (answers).

A static showcase page, with a recording and screenshots, lives in [`site/`](site). It has no live chat, because answering needs a local Ollama.

## License

MIT, see [LICENSE.md](LICENSE.md).
