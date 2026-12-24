use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Ollama {
    #[env("OLLAMA_URL", default = "http://localhost:11434/v1")]
    pub url: String,

    #[env("OLLAMA_MODEL", default = "llama3.2")]
    pub chat_model: String,

    #[env("OLLAMA_EMBEDDING_MODEL", default = "nomic-embed-text")]
    pub embedding_model: String,
}

impl Ollama {
    /// The server's own address, without the `/v1` OpenAI-compatible suffix.
    pub fn base_url(&self) -> &str {
        self.url.trim_end_matches('/').trim_end_matches("/v1")
    }
}
