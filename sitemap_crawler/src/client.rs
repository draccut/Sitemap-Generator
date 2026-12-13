use crate::server::BASE_URL;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::sleep;

const POLL_INTERVAL: Duration = Duration::from_secs(2);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusResponse {
    pub is_generating: bool,
    pub current_url: Option<String>,
    #[allow(dead_code)]
    pub last_generated: Option<String>,
    pub error: Option<String>,
    pub found_count: usize,
    pub sitemap_available: bool,
}

pub async fn wait_for_server(client: &reqwest::Client) -> Result<()> {
    let deadline = tokio::time::Instant::now() + STARTUP_TIMEOUT;
    loop {
        if tokio::time::Instant::now() > deadline {
            bail!("Server did not start within {:?}", STARTUP_TIMEOUT);
        }
        match client.get(format!("{}/health", BASE_URL)).send().await {
            Ok(resp) if resp.status().is_success() => {
                println!("Server is ready.");
                return Ok(());
            }
            _ => sleep(Duration::from_millis(300)).await,
        }
    }
}

pub async fn start_generation(client: &reqwest::Client, url: &str) -> Result<()> {
    let body = serde_json::json!({ "url": url });
    let resp = client
        .post(format!("{}/generate", BASE_URL))
        .json(&body)
        .send()
        .await
        .context("POST /generate failed")?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        bail!("Generate failed ({}): {}", status, text);
    }
    let json: serde_json::Value = resp.json().await.context("parse response")?;
    println!("Generation started: {}", json);
    Ok(())
}

pub async fn poll_until_done(client: &reqwest::Client, timeout_secs: u64) -> Result<StatusResponse> {
    let deadline = if timeout_secs == 0 {
        None
    } else {
        Some(tokio::time::Instant::now() + Duration::from_secs(timeout_secs))
    };
    loop {
        if let Some(d) = deadline {
            if tokio::time::Instant::now() > d {
                bail!(
                    "Timeout after {} seconds  -  crawl not finished yet",
                    timeout_secs
                );
            }
        }
        let resp = client
            .get(format!("{}/status", BASE_URL))
            .send()
            .await
            .context("GET /status failed")?;
        let status: StatusResponse = resp.json().await.context("parse status JSON")?;
        if let Some(ref err) = status.error {
            if !status.is_generating {
                bail!("Crawl error: {}", err);
            }
        }
        if !status.is_generating && status.sitemap_available {
            println!("\nCrawl finished  -  {} URLs found.", status.found_count);
            return Ok(status);
        }
        if status.is_generating {
            print!(
                "\rCrawling... {} URLs (current: {})",
                status.found_count,
                status.current_url.as_deref().unwrap_or("?")
            );
            use std::io::Write;
            let _ = std::io::stdout().flush();
        }
        sleep(POLL_INTERVAL).await;
    }
}

pub async fn download_sitemap(client: &reqwest::Client, output: &PathBuf) -> Result<()> {
    let resp = client
        .get(format!("{}/sitemap", BASE_URL))
        .send()
        .await
        .context("GET /sitemap failed")?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        bail!("Sitemap download failed ({}): {}", status, text);
    }
    let bytes = resp.bytes().await.context("read sitemap body")?;
    std::fs::write(output, &bytes)
        .with_context(|| format!("failed to write to {:?}", output))?;
    println!("Sitemap written to: {:?}", output);
    Ok(())
}
