mod support;

use std::sync::Arc;

use app::ai::agents::Answerer;
use app::services::Embedder;
use laravel::ai::Agent;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use support::ScriptedEmbedder;

const FOX: &str = "The red fox hunts mice at night in the quiet forest. Foxes pounce on mice hidden in the snow.";
const TIDES: &str = "Ocean tides rise and fall because the moon pulls on the sea. Spring tides happen at the new moon.";

fn offline() -> laravel::Result<Arc<ScriptedEmbedder>> {
    storage::fake("local")?;

    Ok(Arc::new(ScriptedEmbedder::default()))
}

async fn upload(app: &Application, name: &str, text: &str) {
    app.post("/api/documents")
        .attach("file", Attachment::from_data(text.as_bytes().to_vec(), name))
        .await
        .assert_created();
}

async fn with_two_documents(app: &Application) -> laravel::Result<Arc<ScriptedEmbedder>> {
    let embedder = offline()?;
    app.swap_as(Arc::clone(&embedder) as Arc<dyn Embedder>);

    upload(app, "fox.txt", FOX).await;
    upload(app, "tides.txt", TIDES).await;

    Ok(embedder)
}

fn ask(question: &str) -> serde_json::Value {
    json!({ "question": question })
}

fn position(body: &str, needle: &str) -> usize {
    body.find(needle)
        .unwrap_or_else(|| panic!("`{needle}` not found in:\n{body}"))
}

#[laravel::test]
async fn the_answer_streams_as_sources_then_tokens_then_done(app: Application) -> laravel::Result<()> {
    with_two_documents(&app).await?;

    let _model = Answerer::fake()
        .reply("Foxes hunt mice at night [1].")
        .prevent_stray_prompts();

    let response = app
        .post("/api/chat")
        .json(ask("How does the red fox hunt mice at night?"))
        .await;

    response.assert_ok().assert_header("content-type", "text/event-stream");

    let body = response.text();

    let sources = position(&body, "event: sources");
    let token = position(&body, "event: token");
    let done = position(&body, "event: done");

    assert!(sources < token && token < done, "events out of order:\n{body}");
    assert!(body[sources..token].contains("fox.txt"), "the fox document is cited");
    assert!(
        !body[sources..token].contains("tides.txt"),
        "the tides document is not relevant"
    );
    assert!(body.contains("Foxes hunt mice at night"));

    Ok(())
}

#[laravel::test]
async fn the_model_is_given_the_numbered_sources_and_the_question(app: Application) -> laravel::Result<()> {
    with_two_documents(&app).await?;

    let model = Answerer::fake().reply("ok").prevent_stray_prompts();

    app.post("/api/chat")
        .json(ask("How does the red fox hunt mice at night?"))
        .await
        .assert_ok();

    model.assert_prompted_times(1);
    model.assert_prompted(|prompt| {
        let text = prompt.text();

        text.starts_with("Sources:")
            && text.contains("[1] (from \"fox.txt\")")
            && text.contains("Foxes pounce on mice")
            && text.contains("Question: How does the red fox hunt mice at night?")
            && !text.contains("Ocean tides")
    });

    Ok(())
}

#[laravel::test]
async fn an_unrelated_question_says_so_without_asking_the_model(app: Application) -> laravel::Result<()> {
    with_two_documents(&app).await?;

    let model = Answerer::fake().reply("this must not be used").prevent_stray_prompts();

    let response = app
        .post("/api/chat")
        .json(ask("Explain quantum chromodynamics and gluon confinement"))
        .await;

    response.assert_ok();

    let body = response.text();

    assert!(body.contains("I couldn't find anything relevant"), "{body}");
    assert!(body.contains("event: sources") && body.contains("data: []"), "{body}");
    assert!(!body.contains("this must not be used"));

    model.assert_not_prompted();

    Ok(())
}

#[laravel::test]
async fn with_no_documents_it_tells_you_to_upload_one(app: Application) -> laravel::Result<()> {
    let embedder = offline()?;
    app.swap_as(embedder as Arc<dyn Embedder>);

    let model = Answerer::fake().prevent_stray_prompts();

    let response = app.post("/api/chat").json(ask("Anything at all?")).await;

    response.assert_ok();
    assert!(response.text().contains("no documents in your index yet"));

    model.assert_not_prompted();

    Ok(())
}

#[laravel::test]
async fn chunks_of_a_deleted_document_are_never_cited(app: Application) -> laravel::Result<()> {
    with_two_documents(&app).await?;

    let _model = Answerer::fake()
        .reply("Foxes hunt mice at night [1].")
        .prevent_stray_prompts();
    let question = ask("How does the red fox hunt mice at night?");

    app.post("/api/chat").json(question.clone()).await.assert_see("fox.txt");

    let fox = app.get("/api/documents").await;
    let fox_id = fox.json()[1]["id"].as_u64().unwrap();

    app.delete(format!("/api/documents/{fox_id}")).await.assert_no_content();

    let after = app.post("/api/chat").json(question).await;

    after.assert_ok();

    assert!(!after.text().contains("fox.txt"), "{}", after.text());
    assert!(after.text().contains("I couldn't find anything relevant"));

    Ok(())
}

#[laravel::test]
async fn when_ollama_is_down_the_question_gets_a_clear_503(app: Application) -> laravel::Result<()> {
    let embedder = with_two_documents(&app).await?;
    let model = Answerer::fake().prevent_stray_prompts();

    embedder.go_offline();

    app.post("/api/chat")
        .json(ask("How does the red fox hunt mice at night?"))
        .await
        .assert_status(503)
        .assert_see("couldn't reach Ollama");

    model.assert_not_prompted();

    Ok(())
}

#[laravel::test]
async fn a_failure_while_generating_arrives_as_an_error_event(app: Application) -> laravel::Result<()> {
    with_two_documents(&app).await?;

    let _model = Answerer::fake().prevent_stray_prompts();

    let response = app
        .post("/api/chat")
        .json(ask("How does the red fox hunt mice at night?"))
        .await;

    response.assert_ok();

    let body = response.text();

    assert!(
        position(&body, "event: sources") < position(&body, "event: error"),
        "{body}"
    );
    assert!(body.contains("The model stopped responding"));
    assert!(!body.contains("event: done"));

    Ok(())
}

#[laravel::test]
async fn bad_requests_are_rejected_before_anything_runs(app: Application) -> laravel::Result<()> {
    let embedder = offline()?;
    app.swap_as(embedder as Arc<dyn Embedder>);

    let model = Answerer::fake().prevent_stray_prompts();

    app.post("/api/chat")
        .json(json!({}))
        .await
        .assert_invalid(&["question"]);
    app.post("/api/chat").json(ask("")).await.assert_invalid(&["question"]);
    app.post("/api/chat").json(ask("   ")).await.assert_status(422);
    app.post("/api/chat")
        .json(ask(&"x".repeat(2001)))
        .await
        .assert_invalid(&["question"]);

    let long_history: Vec<_> = (0..13)
        .map(|n| json!({ "role": "user", "content": format!("turn {n}") }))
        .collect();

    app.post("/api/chat")
        .json(json!({ "question": "hi", "history": long_history }))
        .await
        .assert_invalid(&["history"]);

    model.assert_not_prompted();

    Ok(())
}
