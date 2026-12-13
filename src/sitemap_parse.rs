use std::fs;

const SITEMAP_PATH: &str = "sitemap_crawler/sitemap.xml";

pub fn get_crawled_sitemap() -> Vec<(String, String)> {
    let Ok(content) = fs::read_to_string(SITEMAP_PATH) else {
        return Vec::new();
    };
    parse_sitemap_xml(&content)
}

fn parse_sitemap_xml(xml: &str) -> Vec<(String, String)> {
    let mut result = Vec::new();
    let lower = xml.to_ascii_lowercase();
    let mut search_from = 0;
    while let Some(start_rel) = lower[search_from..].find("<url>") {
        let block_start = search_from + start_rel + 5; // after "<url>"
        let Some(end_rel) = lower[block_start..].find("</url>") else {
            break;
        };
        let block_end = block_start + end_rel;
        let block = &xml[block_start..block_end];
        let loc = extract_tag(block, "loc").unwrap_or_default();
        let changefreq = extract_tag(block, "changefreq").unwrap_or_default();
        if !loc.is_empty() {
            result.push((loc, changefreq));
        }
        search_from = block_end + 6;
    }
    result
}

fn extract_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let lower = block.to_ascii_lowercase();
    let start = lower.find(&open)? + open.len();
    let end = start + lower[start..].find(&close)?;
    Some(block[start..end].trim().to_string())
}
