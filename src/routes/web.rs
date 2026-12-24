use laravel::prelude::*;

use crate::http::handlers::{chat, library};

pub fn routes(route: &mut Router) {
    route.get("/", chat::show);
    route.get("/library", library::show);

    route.fallback(async || laravel::abort(404));
}
