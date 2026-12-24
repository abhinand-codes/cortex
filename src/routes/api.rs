use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{chat, documents, status};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/status", status::show);
    route.post("/chat", chat::store);

    route.get("/documents", documents::index);
    route.get("/documents/{document}", documents::show);
    route.delete("/documents/{document}", documents::destroy);
    route
        .post("/documents", documents::store)
        .middleware(LimitUploads::megabytes(50));
}
