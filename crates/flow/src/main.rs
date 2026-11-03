mod bridge;
mod cli;
mod mcp;

fn main() -> anyhow::Result<()> {
    cli::run_cli()
}
