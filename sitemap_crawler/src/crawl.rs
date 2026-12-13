use reqwest::Client;
use scraper::{Html, Selector};
use std::collections::{HashSet, VecDeque};
use std::time::Duration;
use url::Url;

const MAX_DEPTH: u32 = 4;
const MAX_URLS: usize = 50_000;

pub async fn crawl(start_url: &str) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>> {
    let client = Client::builder()
        .user_agent("Mozilla/5.0 (compatible; RustSitemapCrawler/1.0)")
        .timeout(Duration::from_secs(15))
        .build()?;
    let start = Url::parse(start_url)?;
    let allowed_origin = start.origin().ascii_serialization();
    let mut queue: VecDeque<(Url, u32)> = VecDeque::new();
    let mut visited: HashSet<String> = HashSet::new();
    let mut found: Vec<String> = Vec::new();
    queue.push_back((start.clone(), 0));
    visited.insert(start.as_str().to_string());
    while let Some((url, depth)) = queue.pop_front() {
        if found.len() >= MAX_URLS {
            break;
        }
        if depth > MAX_DEPTH {
            continue;
        }
        if url.origin().ascii_serialization() != allowed_origin {
            continue;
        }
        let response = match client.get(url.as_str()).send().await {
            Ok(r) if r.status().is_success() => r,
            _ => continue,
        };
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        found.push(url.as_str().to_string());
        if !content_type.contains("text/html") || depth >= MAX_DEPTH {
            continue;
        }
        let body = match response.text().await {
            Ok(t) => t,
            Err(_) => continue,
        };
        let document = Html::parse_document(&body);
        let selector = Selector::parse("a[href]").unwrap();
        for element in document.select(&selector) {
            if let Some(href) = element.value().attr("href") {
                if let Ok(abs) = url.join(href) {
                    if (abs.scheme() == "http" || abs.scheme() == "https")
                        && abs.origin().ascii_serialization() == allowed_origin
                        && !visited.contains(abs.as_str())
                    {
                        visited.insert(abs.as_str().to_string());
                        queue.push_back((abs, depth + 1));
                    }
                }
            }
        }
    }
    Ok(found)
}

pub fn write_sitemap_file(
    path: &str,
    urls: &[String],
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
"#,
    );
    for url in urls {
        xml.push_str(&format!(
            "  <url>\n    <loc>{}</loc>\n    <changefreq>weekly</changefreq>\n  </url>\n",
            url
        ));
    }
    xml.push_str("</urlset>\n");
    std::fs::write(path, xml)?;
    Ok(())
}
