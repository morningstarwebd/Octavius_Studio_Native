use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tokio::net::TcpListener;
use tracing::{info, warn};

/// Monotonic counter for /import request IDs (8 hex chars).
static IMPORT_REQ_COUNTER: AtomicU64 = AtomicU64::new(0);

fn next_req_id() -> String {
    let n = IMPORT_REQ_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:08x}", n)
}

/// Shared state for the HTTP server.
#[derive(Clone)]
struct HttpState {
    export_dir: PathBuf,
    assets_dir: PathBuf,
}

/// CORS middleware: allows preflight OPTIONS and adds CORS headers to every response.
async fn cors_layer(
    request: axum::http::Request<axum::body::Body>,
    next: Next,
    allowed_origins: Vec<String>,
) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let origin_hdr = request
        .headers()
        .get("origin")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("(none)")
        .to_string();

    let content_type = request
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("(none)");

    info!("[CORS] {method} {path} — Origin: {origin_hdr}, Content-Type: {content_type}");

    // Determine the origin to echo back
    let origin = request
        .headers()
        .get("origin")
        .and_then(|v| v.to_str().ok())
        .filter(|o| allowed_origins.iter().any(|a| a == o))
        .map(|o| o.to_string())
        .unwrap_or_else(|| {
            let fallback = allowed_origins.first().cloned().unwrap_or_else(|| "http://localhost:3000".to_string());
            info!("[CORS] Origin '{origin_hdr}' not in allowed list, falling back to '{fallback}'");
            fallback
        });

    // Handle preflight
    if request.method() == Method::OPTIONS {
        info!("[CORS] Preflight OK — returning 204 with Allow-Origin: {origin}");
        return Response::builder()
            .status(StatusCode::NO_CONTENT)
            .header("Access-Control-Allow-Origin", &origin)
            .header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
            .header("Access-Control-Allow-Headers", "content-type, x-requested-with")
            .header("Access-Control-Max-Age", "86400")
            .body(Body::empty())
            .unwrap();
    }

    let mut response = next.run(request).await;
    response.headers_mut().insert(
        "Access-Control-Allow-Origin",
        HeaderValue::from_str(&origin).unwrap_or(HeaderValue::from_static("http://localhost:3000")),
    );
    response.headers_mut().insert(
        "Access-Control-Allow-Headers",
        HeaderValue::from_static("content-type, x-requested-with"),
    );
    info!("[CORS] Response {method} {path} — Allow-Origin: {origin}, status: {}", response.status());
    response
}

/// Start a lightweight HTTP file server for serving exported MP4 files
/// and accepting asset uploads from the browser.
pub async fn start_http_server(
    port: u16,
    export_dir: PathBuf,
    allowed_origins: Vec<String>,
) -> anyhow::Result<()> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr).await?;
    info!("HTTP file server listening on {}", addr);

    let assets_dir = export_dir.join("assets");
    let state = HttpState {
        export_dir,
        assets_dir,
    };

    let app = Router::new()
        .route("/exports/:filename", get(serve_export_file))
        .route("/import", post(import_asset))
        .route("/check-asset", post(check_asset))
        .layer(middleware::from_fn(move |req, next| {
            cors_layer(req, next, allowed_origins.clone())
        }))
        .with_state(state);

    axum::serve(listener, app)
        .await
        .map_err(|e| anyhow::anyhow!("HTTP server error: {}", e))
}

// ─── GET /exports/{filename} ─────────────────────────────────────────────────

async fn serve_export_file(
    Path(filename): Path<String>,
    State(state): State<HttpState>,
) -> Result<Response, StatusCode> {
    let file_path = state.export_dir.join(&filename);
    info!(
        "[SERVE] filename='{}' export_dir='{}' file_path='{}' exists={} is_file={}",
        filename,
        state.export_dir.display(),
        file_path.display(),
        file_path.exists(),
        file_path.is_file(),
    );

    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        warn!("Rejected suspicious filename: {}", filename);
        return Err(StatusCode::BAD_REQUEST);
    }

    if !file_path.exists() {
        warn!("Export file not found: {}", file_path.display());
        return Err(StatusCode::NOT_FOUND);
    }

    let canonical_export = state
        .export_dir
        .canonicalize()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let canonical_file = file_path
        .canonicalize()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if !canonical_file.starts_with(&canonical_export) {
        return Err(StatusCode::FORBIDDEN);
    }

    let mime = if filename.ends_with(".mp4") {
        "video/mp4"
    } else if filename.ends_with(".webm") {
        "video/webm"
    } else if filename.ends_with(".mov") {
        "video/quicktime"
    } else if filename.ends_with(".zip") {
        "application/zip"
    } else if filename.ends_with(".xml") {
        "application/xml"
    } else if filename.ends_with(".srt") {
        "application/x-subrip"
    } else if filename.ends_with(".json") {
        "application/json"
    } else {
        "application/octet-stream"
    };

    match tokio::fs::read(&file_path).await {
        Ok(data) => {
            let headers = [
                ("Content-Type", mime.to_string()),
                ("Content-Length", data.len().to_string()),
                (
                    "Content-Disposition",
                    format!("attachment; filename=\"{}\"", filename),
                ),
            ];
            Ok((headers, data).into_response())
        }
        Err(e) => {
            warn!("Failed to read file {}: {}", file_path.display(), e);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

// ─── POST /import ────────────────────────────────────────────────────────────

async fn import_asset(
    State(state): State<HttpState>,
    headers: axum::http::HeaderMap,
    request: axum::http::Request<Body>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let req_id = next_req_id();
    let t_start = Instant::now();

    info!("[IMPORT][{}] Request received", req_id);
    let ct = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("(none)");
    let cl = headers
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("(none)");
    info!(
        "[IMPORT][{}] Content-Type: {} | Content-Length: {}",
        req_id, ct, cl
    );

    // Parse boundary from Content-Type: multipart/form-data; boundary=...
    let boundary = multer::parse_boundary(ct).map_err(|e| {
        warn!(
            "[IMPORT][{}] Returning HTTP 400: can't parse boundary — {:?}",
            req_id, e
        );
        StatusCode::BAD_REQUEST
    })?;

    // Build multer Multipart with a 500 MB per-field / whole-stream limit
    let constraints = multer::Constraints::new()
        .size_limit(
            multer::SizeLimit::new()
                .whole_stream(500 * 1024 * 1024)
                .per_field(500 * 1024 * 1024),
        );
    let body = request.into_body();
    let stream = body.into_data_stream();
    let mut multipart = multer::Multipart::with_constraints(stream, boundary, constraints);

    let mut file_data: Vec<u8> = Vec::new();
    let mut fields_parsed: u32 = 0;
    let mut t_parse = std::time::Duration::from_nanos(0);
    let mut t_read = std::time::Duration::from_nanos(0);

    info!("[IMPORT][{}] Parsing multipart (500 MB limit)...", req_id);
    loop {
        let t0 = Instant::now();
        let field = multipart
            .next_field()
            .await
            .map_err(|e| {
                warn!(
                    "[IMPORT][{}] Returning HTTP 400: multipart.next_field() failed — {:?} / {}",
                    req_id, e, e
                );
                StatusCode::BAD_REQUEST
            })?;
        t_parse += t0.elapsed();

        match field {
            Some(f) => {
                fields_parsed += 1;
                let name = f.name().map(|s| s.to_string());
                let fname = f.file_name().map(|s| s.to_string());
                let ct_field = f.content_type().map(|m| m.to_string());
                info!(
                    "[IMPORT][{}] Field #{}: name={:?} filename={:?} content-type={:?}",
                    req_id, fields_parsed, name, fname, ct_field
                );

                if name.as_deref() == Some("file") {
                    let t0 = Instant::now();
                    let data = f
                        .bytes()
                        .await
                        .map_err(|e| {
                            warn!(
                                "[IMPORT][{}] Returning HTTP 400: field.bytes() failed — {:?} / {}",
                                req_id, e, e
                            );
                            StatusCode::BAD_REQUEST
                        })?;
                    t_read += t0.elapsed();
                    file_data.extend_from_slice(&data);
                    info!(
                        "[IMPORT][{}] Read {} bytes from field 'file' (total: {}) in {:?}",
                        req_id,
                        data.len(),
                        file_data.len(),
                        t0.elapsed()
                    );
                } else {
                    warn!(
                        "[IMPORT][{}] Skipping unexpected field: {:?}",
                        req_id, name
                    );
                }
            }
            None => {
                info!("[IMPORT][{}] No more multipart fields", req_id);
                break;
            }
        }
    }

    info!(
        "[IMPORT][{}] Multipart done: {} fields parsed, {} total bytes (parse={:?} read={:?})",
        req_id, fields_parsed, file_data.len(), t_parse, t_read
    );

    if file_data.is_empty() {
        warn!(
            "[IMPORT][{}] Returning HTTP 400: no file data collected ({} fields parsed)",
            req_id, fields_parsed
        );
        return Err(StatusCode::BAD_REQUEST);
    }

    // Compute SHA-256 hash
    let hash = {
        let mut hasher = Sha256::new();
        hasher.update(&file_data);
        hex::encode(hasher.finalize())
    };
    info!("[IMPORT][{}] SHA-256 hash: {}", req_id, hash);

    // Save to assets directory
    let assets_dir = &state.assets_dir;
    if let Err(e) = tokio::fs::create_dir_all(assets_dir).await {
        warn!(
            "[IMPORT][{}] Returning HTTP 500: create_dir_all({:?}) failed — {:?}",
            req_id, assets_dir, e
        );
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    info!(
        "[IMPORT][{}] Assets dir ready: {:?}",
        req_id, assets_dir
    );

    let asset_path = assets_dir.join(&hash);
    let tmp_path = assets_dir.join(format!("{}.tmp", hash));

    // Atomic write: write to tmp first, then rename
    let t_write = Instant::now();
    if let Err(e) = tokio::fs::write(&tmp_path, &file_data).await {
        warn!(
            "[IMPORT][{}] Returning HTTP 500: write({:?}) failed — {:?}",
            req_id, tmp_path, e
        );
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    info!(
        "[IMPORT][{}] Temp write OK: {:?} ({} bytes, {:?})",
        req_id,
        tmp_path,
        file_data.len(),
        t_write.elapsed()
    );

    if let Err(e) = tokio::fs::rename(&tmp_path, &asset_path).await {
        warn!(
            "[IMPORT][{}] Returning HTTP 500: rename({:?} -> {:?}) failed — {:?}",
            req_id, tmp_path, asset_path, e
        );
        // Try to clean up the temp file
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    let t_elapsed = t_start.elapsed();
    info!(
        "[IMPORT][{}] COMPLETE — fields={} bytes={} hash={} path={:?} elapsed={:?}",
        req_id, fields_parsed, file_data.len(), hash, asset_path, t_elapsed
    );

    Ok(Json(serde_json::json!({
        "runtime_id": format!("runtime://sha256:{}", hash),
        "hash": hash,
        "size": file_data.len(),
    })))
}

// ─── POST /check-asset ──────────────────────────────────────────────────────

#[derive(serde::Deserialize)]
struct CheckAssetRequest {
    hash: String,
}

async fn check_asset(
    State(state): State<HttpState>,
    Json(req): Json<CheckAssetRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if req.hash.contains("..") || req.hash.contains('/') || req.hash.contains('\\') {
        return Err(StatusCode::BAD_REQUEST);
    }

    let asset_path = state.assets_dir.join(&req.hash);
    let exists = asset_path.exists();

    info!(
        "[CHECK_ASSET] hash={} exists={} path={:?}",
        &req.hash[..req.hash.len().min(16)], exists, asset_path
    );

    Ok(Json(serde_json::json!({
        "exists": exists,
        "runtime_id": if exists { Some(format!("runtime://sha256:{}", req.hash)) } else { None },
    })))
}
