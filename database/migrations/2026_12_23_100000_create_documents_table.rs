use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("documents", |table| {
            table.id();
            table.string("name");
            table.string("kind").length(8);
            table.big_integer("size_bytes");
            table.string("stored_path");
            table.long_text("text").nullable();
            table.string("status").length(16).default("queued");
            table.text("error").nullable();
            table.big_integer("chunk_count").default(0);
            table.big_integer("embedded_count").default(0);
            table.timestamps();

            table.index("status");
        })
        .await
}
