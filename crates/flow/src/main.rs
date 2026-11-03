mod bridge;
mod cli;
mod mcp;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    cli::run_cli().await
}
