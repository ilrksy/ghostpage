use ghost_infrastructure::Db;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let database = Db::connect(&std::env::var("DATABASE_URL")?, 2).await?;
    database.prune().await?;
    tracing::info!("Expired sessions and old daily quota counters pruned");
    Ok(())
}
