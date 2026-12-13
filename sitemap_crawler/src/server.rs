use crate::crawl::{crawl, write_sitemap_file};
use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Json},
    routing::{get, post},
    Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use tower_http::cors::CorsLayer;

pub const SERVER_SITEMAP_PATH: &str = "sitemap_server.xml";
pub const LISTEN_ADDR: &str = "0.0.0.0:9115";
pub const BASE_URL: &str = "http://127.0.0.1:9115";

#[derive(Debug, Clone, Serialize)]
pub struct GenerationState {
    pub is_generating: bool,
    pub current_url: Option<String>,
    pub last_generated: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub found_count: usize,
}

impl Default for GenerationState {
    fn default() -> Self {
        Self {
            is_generating: false,
            current_url: None,
            last_generated: None,
            error: None,
            found_count: 0,
        }
    }
}

type SharedState = Arc<Mutex<GenerationState>>;

#[derive(Deserialize)]
struct GenerateRequest {
    url: String,
}

async fn generate(
    State(state): State<SharedState>,
    Json(payload): Json<GenerateRequest>,
) -> impl IntoResponse {
    let mut st = state.lock().await;
    if st.is_generating {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": "Generation already in progress",
                "url": st.current_url
            })),
        )
            .into_response();
    }
    if payload.url.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "URL is required" })),
        )
            .into_response();
    }

    st.is_generating = true;
    st.current_url = Some(payload.url.clone());
    st.error = None;
    st.found_count = 0;
    drop(st);
    let state_clone = state.clone();
    let url = payload.url.clone();
    tokio::spawn(async move {
        let result = crawl(&url).await;
        let mut st = state_clone.lock().await;
        st.is_generating = false;
        match result {
            Ok(urls) => {
                st.found_count = urls.len();
                if let Err(e) = write_sitemap_file(SERVER_SITEMAP_PATH, &urls) {
                    st.error = Some(format!("Failed to write sitemap: {}", e));
                } else {
                    st.last_generated = Some(Utc::now());
                    st.error = None;
                }
            }
            Err(e) => {
                st.error = Some(e.to_string());
            }
        }
    });
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Sitemap generation started",
            "url": payload.url,
            "status_endpoint": "/status",
            "sitemap_endpoint": "/sitemap"
        })),
    )
        .into_response()
}

async fn status(State(state): State<SharedState>) -> impl IntoResponse {
    let st = state.lock().await;
    let sitemap_exists = Path::new(SERVER_SITEMAP_PATH).exists() && !st.is_generating;
    Json(serde_json::json!({
        "isGenerating": st.is_generating,
        "currentUrl": st.current_url,
        "lastGenerated": st.last_generated,
        "error": st.error,
        "foundCount": st.found_count,
        "sitemapAvailable": sitemap_exists
    }))
}

async fn sitemap_handler(State(state): State<SharedState>) -> impl IntoResponse {
    let st = state.lock().await;
    if st.is_generating {
        return (
            StatusCode::from_u16(425).unwrap_or(StatusCode::TOO_EARLY),
            Json(serde_json::json!({
                "error": "Sitemap generation in progress",
                "message": "Please wait for generation to complete"
            })),
        )
            .into_response();
    }
    if !Path::new(SERVER_SITEMAP_PATH).exists() {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": "No sitemap available",
                "message": "Please generate a sitemap first using POST /generate"
            })),
        )
            .into_response();
    }
    match std::fs::read(SERVER_SITEMAP_PATH) {
        Ok(content) => (
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "application/xml")],
            content,
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "healthy",
        "version": "1.0.0"
    }))
}

async fn root() -> impl IntoResponse {
    Json(serde_json::json!({
        "service": "Rust Sitemap Generator",
        "version": "1.0.0",
        "endpoints": {
            "POST /generate": "Start sitemap generation",
            "GET  /status": "Check generation status",
            "GET  /sitemap": "Download generated sitemap",
            "GET  /health": "Health check"
        }
    }))
}

/**
 * Start the server --> blocking and run inside its own Tokio thread
 */
pub fn start_server() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Tokio runtime");
    rt.block_on(async {
        tracing_subscriber::fmt().init();
        let state = Arc::new(Mutex::new(GenerationState::default()));
        let app = Router::new()
            .route("/", get(root))
            .route("/generate", post(generate))
            .route("/status", get(status))
            .route("/sitemap", get(sitemap_handler))
            .route("/health", get(health))
            .layer(CorsLayer::permissive())
            .with_state(state);
        let listener = tokio::net::TcpListener::bind(LISTEN_ADDR)
            .await
            .expect("bind failed");
        println!("Sitemap server running on http://{}", LISTEN_ADDR);
        axum::serve(listener, app).await.expect("server failed");
    });
}
