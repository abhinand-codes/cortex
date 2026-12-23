use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("chunks", |table| {
            table.id();
            table.foreign_id("document_id").constrained().cascade_on_delete();
            table.big_integer("position");
            table.text("content");
            table.big_integer("start_offset");
            table.big_integer("end_offset");
            table.binary("embedding").nullable();
            table.timestamps();

            table.unique(["document_id", "position"]);
        })
        .await
}
