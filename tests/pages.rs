mod support;

use app::models::Document;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

const BOTH_MODELS: &str = r#"{ "models": [{ "name": "llama3.2:latest" }, { "name": "nomic-embed-text:latest" }] }"#;

#[laravel::test]
async fn the_chat_page_is_the_home_page(app: Application) {
    app.get("/")
        .await
        .assert_inertia()
        .component("Chat")
        .equals("chatModel", "llama3.2");
}

#[laravel::test]
async fn the_library_page_renders(app: Application) {
    app.get("/library").await.assert_inertia().component("Library");
}

#[laravel::test]
async fn unknown_pages_are_a_404(app: Application) {
    app.get("/nope").await.assert_not_found();
}

#[laravel::test]
async fn status_reports_ollama_and_both_models_ready(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "*/api/tags",
        serde_json::from_str::<serde_json::Value>(BOTH_MODELS).unwrap(),
    );

    create!(Document {
        name: "a.txt",
        kind: "txt",
        size_bytes: 1,
        stored_path: "documents/a",
    })
    .await?;

    app.get("/api/status").await.assert_ok().assert_json(json!({
        "ollama": {
            "reachable": true,
            "chat_model": { "name": "llama3.2", "ready": true },
            "embedding_model": { "name": "nomic-embed-text", "ready": true },
        },
        "library": { "documents": 1, "ready": 0, "chunks": 0 },
    }));

    Ok(())
}

#[laravel::test]
async fn status_says_which_model_still_needs_pulling(app: Application) {
    let _http = client::fake().with(
        "*/api/tags",
        json!({ "models": [{ "name": "nomic-embed-text:latest" }] }),
    );

    app.get("/api/status").await.assert_ok().assert_json(json!({
        "ollama": {
            "reachable": true,
            "chat_model": { "ready": false },
            "embedding_model": { "ready": true },
        },
    }));
}

#[laravel::test]
async fn status_does_not_error_when_ollama_is_not_running(app: Application) {
    let _http = client::fake().with("*/api/tags", client::failed_connection());

    app.get("/api/status").await.assert_ok().assert_json(json!({
        "ollama": {
            "reachable": false,
            "chat_model": { "ready": false },
            "embedding_model": { "ready": false },
        },
    }));
}
