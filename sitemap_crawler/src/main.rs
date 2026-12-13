mod client;
mod crawl;
mod server;

use anyhow::{bail, Context, Result};
use clap::Parser;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use client::{download_sitemap, poll_until_done, start_generation, wait_for_server};
use server::{start_server, SERVER_SITEMAP_PATH};

#[derive(Parser, Debug)]
#[command(name = "sitemap_crawler")]
#[command(about = "Crawl a website and write sitemap.xml to the current directory")]
struct Args {
    url: String,                /* Start URL to crawl (e.g. https://example.com) */

    #[arg(short, long, default_value = "sitemap.xml")]
    output: PathBuf,            /* Output path for the sitemap (default: ./sitemap.xml) */

    #[arg(short, long, default_value = "600")]
    timeout: u64,               /* max wait time in seconds until the crawl finishes (0 = unlimited) */
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let _server_handle = thread::spawn(start_server);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .context("create HTTP client")?;
    println!("Waiting for server to start...");
    wait_for_server(&client).await?;
    println!("Starting crawl for: {}", args.url);
    start_generation(&client, &args.url).await?;
    let status = poll_until_done(&client, args.timeout).await?;
    if let Some(err) = status.error {
        bail!("Error reported after completion: {}", err);
    }
    download_sitemap(&client, &args.output).await?;
    let _ = std::fs::remove_file(SERVER_SITEMAP_PATH);
    println!("Done.");
    std::process::exit(0);
}
