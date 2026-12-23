use app::models::{Chunk, Document};
use app::search::codec;
use app::services::SearchIndex;
use laravel::model::create;
use laravel::testing::prelude::*;

const DIM: usize = 4;

async fn document() -> laravel::Result<Document> {
    create!(Document {
        name: "notes.txt",
        kind: "txt",
        size_bytes: 0,
        stored_path: "documents/notes.txt",
    })
    .await
}

async fn chunk(document: &Document, position: i64, embedding: Option<Vec<u8>>) -> laravel::Result<Chunk> {
    create!(Chunk {
        document,
        position,
        content: format!("chunk {position}"),
        start_offset: position * 100,
        end_offset: position * 100 + 99,
        embedding,
    })
    .await
}

fn blob(vector: [f32; DIM]) -> Option<Vec<u8>> {
    Some(codec::encode(&vector))
}

#[laravel::test]
async fn a_fresh_index_rebuilds_from_sqlite_and_answers_the_same(_app: Application) -> laravel::Result<()> {
    let document = document().await?;
    let north = chunk(&document, 0, blob([1.0, 0.0, 0.0, 0.0])).await?;
    let east = chunk(&document, 1, blob([0.0, 1.0, 0.0, 0.0])).await?;
    let _south = chunk(&document, 2, blob([0.0, 0.0, 1.0, 0.0])).await?;

    let before_restart = SearchIndex::new(DIM);
    assert_eq!(before_restart.sync().await?, 3);

    let after_restart = SearchIndex::new(DIM);
    assert_eq!(after_restart.sync().await?, 3);

    let query = [0.9, 0.4, 0.0, 0.0];

    let expected = before_restart.search(&query, 2)?;
    let rebuilt = after_restart.search(&query, 2)?;

    assert_eq!(expected, rebuilt);
    assert_eq!(
        rebuilt.iter().map(|hit| hit.id).collect::<Vec<_>>(),
        [north.id, east.id]
    );

    Ok(())
}

#[laravel::test]
async fn new_chunks_are_picked_up_without_reloading_the_rest(_app: Application) -> laravel::Result<()> {
    let document = document().await?;
    chunk(&document, 0, blob([1.0, 0.0, 0.0, 0.0])).await?;

    let index = SearchIndex::new(DIM);
    assert_eq!(index.sync().await?, 1);
    assert_eq!(index.sync().await?, 0);

    let arrived = chunk(&document, 1, blob([0.0, 0.0, 0.0, 1.0])).await?;

    assert_eq!(index.sync().await?, 1);
    assert_eq!(index.len(), 2);
    assert_eq!(index.search(&[0.0, 0.0, 0.0, 1.0], 1)?[0].id, arrived.id);

    Ok(())
}

#[laravel::test]
async fn chunks_that_are_not_embedded_yet_stay_out_of_the_index(_app: Application) -> laravel::Result<()> {
    let document = document().await?;
    chunk(&document, 0, None).await?;
    let ready = chunk(&document, 1, blob([0.0, 1.0, 0.0, 0.0])).await?;

    let index = SearchIndex::new(DIM);

    assert_eq!(index.sync().await?, 1);
    assert_eq!(index.search(&[0.0, 1.0, 0.0, 0.0], 5)?.len(), 1);
    assert_eq!(index.search(&[0.0, 1.0, 0.0, 0.0], 5)?[0].id, ready.id);

    Ok(())
}

#[laravel::test]
async fn corrupt_or_wrong_sized_embeddings_are_skipped_not_fatal(_app: Application) -> laravel::Result<()> {
    let document = document().await?;
    chunk(&document, 0, Some(vec![1, 2, 3])).await?;
    chunk(&document, 1, Some(codec::encode(&[1.0, 2.0]))).await?;
    let good = chunk(&document, 2, blob([0.0, 0.0, 1.0, 0.0])).await?;

    let index = SearchIndex::new(DIM);

    assert_eq!(index.sync().await?, 1);
    assert_eq!(index.search(&[0.0, 0.0, 1.0, 0.0], 5)?[0].id, good.id);

    Ok(())
}

#[test]
fn the_blob_codec_round_trips_and_rejects_ragged_bytes() {
    let vector = [0.0, -1.5, 3.25, f32::MIN_POSITIVE, 1e30];

    assert_eq!(codec::decode(&codec::encode(&vector)).unwrap(), vector);
    assert_eq!(codec::encode(&[1.0]).len(), 4);
    assert!(codec::decode(&[1, 2, 3]).is_none());
    assert_eq!(codec::decode(&[]).unwrap(), Vec::<f32>::new());
}
