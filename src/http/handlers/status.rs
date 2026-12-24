use laravel::config::Section;
use laravel::db;
use laravel::http::client;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::config::ollama::Ollama;

/// What the UI needs to explain itself: is Ollama up, are both models pulled, and how much
/// is in the library.
pub async fn show(config: Section<Ollama>) -> laravel::Result<Json<Value>> {
    let installed = installed_models(&config).await;

    let model = |name: &str| {
        let ready = installed
            .as_ref()
            .is_some_and(|models| models.iter().any(|installed| matches_model(installed, name)));

        json!({ "name": name, "ready": ready })
    };

    Ok(Json(json!({
        "ollama": {
            "reachable": installed.is_some(),
            "chat_model": model(&config.chat_model),
            "embedding_model": model(&config.embedding_model),
        },
        "library": {
            "documents": db::table("documents").count().await?,
            "ready": db::table("documents").filter(db::col("status").eq("ready")).count().await?,
            "chunks": db::table("chunks").count().await?,
        },
    })))
}

/// Names of the models Ollama has pulled, or `None` if it can't be reached.
async fn installed_models(config: &Ollama) -> Option<Vec<String>> {
    let response = client::get(format!("{}/api/tags", config.base_url()))
        .timeout(2.seconds())
        .await
        .ok()?;

    let body: Value = response.json().ok()?;

    Some(
        body["models"]
            .as_array()?
            .iter()
            .filter_map(|model| model["name"].as_str().map(str::to_owned))
            .collect(),
    )
}

/// Ollama lists `llama3.2` as `llama3.2:latest`.
fn matches_model(installed: &str, wanted: &str) -> bool {
    installed == wanted || installed.strip_suffix(":latest") == Some(wanted)
}
