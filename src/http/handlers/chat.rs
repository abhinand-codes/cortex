use futures_util::StreamExt;
use laravel::ai::{Agent, Event as AiEvent, Message};
use laravel::config::Section;
use laravel::http::sse::{Event, EventStream};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::retrieval;
use crate::ai::agents::Answerer;
use crate::config::ollama::Ollama;
use crate::services::{Embedder, SearchIndex};

const MAX_HISTORY_TURNS: usize = 6;
const MAX_TURN_CHARS: usize = 4_000;

#[laravel::input]
#[validate(anyone)]
pub struct ChatRequest {
    #[validate(required, max_length(2000))]
    question: String,
    #[validate(max_items(12))]
    history: Option<Vec<Turn>>,
}

#[laravel::input]
pub struct Turn {
    #[validate(required)]
    role: String,
    #[validate(required, max_length(20000))]
    content: String,
}

pub async fn show(config: Section<Ollama>) -> Page {
    inertia::render("Chat", props! { chatModel => config.chat_model.clone() })
}

/// Answers a question from the indexed documents as a server-sent event stream:
///
/// * `sources`: the retrieved chunks, numbered, sent before the first token so the page can
///   show what the answer is built from while it is still being written
/// * `token`: `{ "delta": "..." }`, one per piece of the answer
/// * `done`: `{ "total_tokens": n }`
/// * `error`: `{ "message": "..." }` if generation fails after the stream has started
///
/// Problems before the stream starts, such as Ollama being down, are a plain `503`.
pub async fn store(
    embedder: Inject<dyn Embedder>,
    index: Inject<SearchIndex>,
    Valid(request): Valid<ChatRequest>,
) -> laravel::Result<EventStream> {
    let question = request.question.trim().to_string();

    if question.is_empty() {
        return Err(laravel::abort_with(422, "Ask a question."));
    }

    let query = embedder.embed_query(&question).await.map_err(|error| {
        tracing::warn!(%error, "could not embed the question");

        laravel::abort_with(
            503,
            "Cortex couldn't reach Ollama. Check that it is running and that nomic-embed-text is pulled.",
        )
    })?;

    let sources = retrieval::retrieve(&index, &query).await?;
    let nothing_indexed = index.is_empty();
    let history = history(request.history.unwrap_or_default());

    Ok(EventStream::channel(async move |sender| {
        sender.send(Event::new("sources", Json(&sources))).await?;

        if sources.is_empty() {
            let reply = if nothing_indexed {
                "There are no documents in your index yet. Upload one and ask again."
            } else {
                "I couldn't find anything relevant to that in your documents."
            };

            sender
                .send(Event::new("token", Json(json!({ "delta": reply }))))
                .await?;
            sender
                .send(Event::new("done", Json(json!({ "total_tokens": 0 }))))
                .await?;

            return Ok(());
        }

        let mut answer = Answerer
            .prompt(retrieval::prompt(&question, &sources))
            .messages(history)
            .stream();

        while let Some(event) = answer.next().await {
            match event {
                Ok(AiEvent::TextDelta { delta, .. }) => {
                    sender
                        .send(Event::new("token", Json(json!({ "delta": delta }))))
                        .await?;
                }
                Ok(AiEvent::Finished(response)) => {
                    let total = response.usage.total_tokens();

                    sender
                        .send(Event::new("done", Json(json!({ "total_tokens": total }))))
                        .await?;
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(%error, "answer generation failed");

                    let message = "The model stopped responding. Check that Ollama is running and llama3.2 is pulled.";

                    sender
                        .send(Event::new("error", Json(json!({ "message": message }))))
                        .await?;

                    return Ok(());
                }
            }
        }

        Ok(())
    })
    .without_end_event())
}

/// The last few turns as chat history, with each capped so a long paste can't crowd out the
/// sources in the model's small context window.
fn history(turns: Vec<Turn>) -> Vec<Message> {
    let skip = turns.len().saturating_sub(MAX_HISTORY_TURNS);

    turns
        .into_iter()
        .skip(skip)
        .map(|turn| {
            let content: String = turn.content.chars().take(MAX_TURN_CHARS).collect();

            if turn.role == "assistant" {
                Message::assistant(content)
            } else {
                Message::user(content)
            }
        })
        .collect()
}
