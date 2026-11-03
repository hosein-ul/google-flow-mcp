use crate::bridge::controller::FlowController;
use crate::mcp::McpServer;
use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "flow",
    version = "1.0.0",
    about = "Google Flow High-Performance Native Rust MCP & CLI Engine",
    long_about = "Autonomous generative AI engine for Google Flow (flow.google.com) supporting Omni 1.1 Flash videos and Nano Banana 2.1 images."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Start the Model Context Protocol (MCP) server over stdio
    Mcp,

    /// Generate images in Google Flow using Nano Banana 2.1 (free) or Pro
    Image {
        /// Visual prompt describing subject, styling, lighting, and composition
        #[arg(short, long)]
        prompt: String,

        /// Model family ('Nano Banana 2.1' or 'Nano Banana Pro')
        #[arg(short, long, default_value = "Nano Banana 2.1")]
        model: String,

        /// Aspect ratio ('16:9', '1:1', '9:16', '4:3', '3:4')
        #[arg(short, long, default_value = "16:9")]
        ratio: String,

        /// Number of variations ('x1', 'x2', 'x3', 'x4')
        #[arg(short, long, default_value = "x1")]
        quantity: String,

        /// Directory to download generated images
        #[arg(short, long, default_value = "./flow_output")]
        output_dir: PathBuf,

        /// Timeout in seconds
        #[arg(short, long, default_value = "90")]
        timeout: u64,
    },

    /// Generate cinematic AI videos in Google Flow using Omni 1.1 Flash
    Video {
        /// Cinematic prompt describing scene motion, lighting, and camera work
        #[arg(short, long)]
        prompt: String,

        /// Video model family ('Omni 1.1 Flash')
        #[arg(short, long, default_value = "Omni 1.1 Flash")]
        model: String,

        /// Video duration ('4s', '6s', '8s', '10s')
        #[arg(short, long, default_value = "4s")]
        duration: String,

        /// Video resolution ('720p', '360p')
        #[arg(short, long, default_value = "720p")]
        resolution: String,

        /// Aspect ratio ('16:9', '9:16')
        #[arg(short, long, default_value = "16:9")]
        ratio: String,

        /// Number of variations ('x1', 'x2')
        #[arg(short, long, default_value = "x1")]
        quantity: String,

        /// Directory to download generated video
        #[arg(short, long, default_value = "./flow_output")]
        output_dir: PathBuf,

        /// Timeout in seconds
        #[arg(short, long, default_value = "180")]
        timeout: u64,
    },

    /// Check Google Flow session status, credits, and active project
    Status,
}

pub async fn run_cli() -> Result<()> {
    let args = Cli::parse();
    let controller = FlowController::new();

    match args.command {
        Commands::Mcp => {
            let server = McpServer::new();
            server.run_stdio().await?;
        }

        Commands::Status => {
            println!("🔍 Connecting to Google Flow via user's Chrome session...");
            match controller.get_status().await {
                Ok(status) => {
                    println!("\n✅ Google Flow Session Active!");
                    println!("👤 Account: {}", status.account);
                    println!("📁 Project: {}", status.title);
                    println!("🌐 URL: {}", status.url);
                    println!("💎 Pro Plan: {}", if status.has_pro { "Yes" } else { "Standard" });
                    if !status.settings_summary.is_empty() {
                        println!("⚙️ Settings: {}", status.settings_summary.replace('\n', " "));
                    }
                }
                Err(e) => {
                    eprintln!("❌ Failed to retrieve Google Flow status: {}", e);
                    std::process::exit(1);
                }
            }
        }

        Commands::Image {
            prompt,
            model,
            ratio,
            quantity,
            output_dir,
            timeout,
        } => {
            println!("🎨 Generating image via Google Flow...");
            println!("📝 Prompt: \"{}\"", prompt);
            println!("⚙️ Model: {} | Ratio: {} | Qty: {}", model, ratio, quantity);
            println!("📂 Output Directory: {}", output_dir.display());

            match controller
                .generate_image(&prompt, &model, &ratio, &quantity, timeout, Some(&output_dir))
                .await
            {
                Ok(res) => {
                    println!("\n✨ Image generated successfully!");
                    for (i, saved) in res.saved_files.iter().enumerate() {
                        println!("📸 Asset #{}: {} ({} bytes)", i + 1, saved.path, saved.size_bytes);
                        println!("🔗 CDN URL: {}", saved.url);
                    }
                }
                Err(e) => {
                    eprintln!("❌ Image generation failed: {}", e);
                    std::process::exit(1);
                }
            }
        }

        Commands::Video {
            prompt,
            model,
            duration,
            resolution,
            ratio,
            quantity,
            output_dir,
            timeout,
        } => {
            println!("🎬 Generating cinematic video via Google Flow...");
            println!("📝 Prompt: \"{}\"", prompt);
            println!(
                "⚙️ Model: {} | Duration: {} | Resolution: {} | Ratio: {}",
                model, duration, resolution, ratio
            );
            println!("📂 Output Directory: {}", output_dir.display());

            match controller
                .generate_video(
                    &prompt,
                    &model,
                    &duration,
                    &resolution,
                    &ratio,
                    &quantity,
                    timeout,
                    Some(&output_dir),
                )
                .await
            {
                Ok(res) => {
                    println!("\n🎉 Video generated successfully!");
                    for (i, saved) in res.saved_files.iter().enumerate() {
                        println!("🎥 Video #{}: {} ({} bytes)", i + 1, saved.path, saved.size_bytes);
                        println!("🔗 Stream URL: {}", saved.url);
                    }
                }
                Err(e) => {
                    eprintln!("❌ Video generation failed: {}", e);
                    std::process::exit(1);
                }
            }
        }
    }

    Ok(())
}
