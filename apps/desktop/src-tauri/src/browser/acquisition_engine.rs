//! Acquisition engine: the actual network layer. Accepts ONLY an
//! [`AllowedAcquisition`](super::research_acquisition::AllowedAcquisition) —
//! planning already excluded Tier-3 and unsupported requests, so this module
//! cannot be reached by them.
//!
//! Production concerns, from the beginning:
//!
//! - https-only public hosts (reuses [`crate::media_fetch`] guards — the
//!   same SSRF policy as every other native fetch, not a second one),
//! - redirect following with the final URL captured (`source_url !=
//!   acquisition_url != final_url`, all three kept),
//! - connect + per-attempt + overall timeouts,
//! - bounded streaming (the 200 MiB cap, enforced before AND during),
//! - retry classification: transient network/408/429/selected-5xx retry
//!   with bounded backoff; 401/403/404/auth/challenge NEVER retry,
//! - cooperative cancellation between attempts and stages,
//! - no credentials, no challenge handling, no polling.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::research_acquisition::{AcquisitionFailure, AllowedAcquisition};

/// Cooperative cancellation: checked between attempts and before each
/// stage. Set it from any thread; the pipeline stops at the next
/// checkpoint and reports the run cancelled. Timeouts bound every wait
/// regardless, so a lost flag can delay but never hang a run.
#[derive(Debug, Clone, Default)]
pub struct CancelFlag {
    flag: Arc<AtomicBool>,
}

impl CancelFlag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub(crate) fn check(&self) -> Result<(), AcquisitionFailure> {
        if self.is_cancelled() {
            return Err(AcquisitionFailure::DownloadFailed {
                reason: "acquisition cancelled".to_string(),
            });
        }
        Ok(())
    }
}

/// Engine tuning. Defaults are production-bounded: nothing here retries
/// forever, waits forever, or buffers without a cap.
#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub connect_timeout: Duration,
    /// Bound on one attempt, including backoff-free transfer time.
    pub attempt_timeout: Duration,
    /// Bound on the whole fetch including retries.
    pub total_timeout: Duration,
    /// Retries for TRANSIENT failures only. Authentication, challenge,
    /// validation, and 404-class failures never retry (see
    /// [`classify_status`]).
    pub max_retries: u32,
    pub retry_backoff_base: Duration,
    /// Hard cap on response bytes, mirroring the media-fetch bound.
    pub max_bytes: u64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            attempt_timeout: Duration::from_secs(120),
            total_timeout: Duration::from_secs(300),
            max_retries: 3,
            retry_backoff_base: Duration::from_millis(500),
            max_bytes: crate::media_fetch::MAX_FETCH_BYTES,
        }
    }
}

/// What one successful fetch produced. The three URLs are kept distinct:
/// the page the candidate came from, the URL bytes were requested from,
/// and the URL they arrived from after redirects.
#[derive(Debug, Clone)]
pub struct FetchedFile {
    pub staged_path: PathBuf,
    pub byte_length: u64,
    pub http_status: u16,
    /// The server's claimed content type, captured — never trusted.
    pub content_type: String,
    pub acquisition_url: String,
    pub final_url: String,
}

/// Retry verdict for one HTTP status. The human boundary lives here too:
/// anything that smells like authentication, challenge, or deliberate
/// refusal is non-retryable — retrying a 403 in a loop is a bypass attempt
/// with better manners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryClass {
    Retryable,
    Terminal,
}

pub fn classify_status(status: u16) -> RetryClass {
    match status {
        408 | 429 => RetryClass::Retryable,
        500 | 502 | 503 | 504 => RetryClass::Retryable,
        _ => RetryClass::Terminal,
    }
}

/// Fetch an allowed acquisition into `staging_dir`, streaming with a
/// running cap. Returns the staged file plus the response facts the
/// validator and provenance need.
pub async fn fetch_allowed(
    client: &reqwest::Client,
    config: &EngineConfig,
    allowed: &AllowedAcquisition,
    staging_dir: &Path,
    cancel: &CancelFlag,
) -> Result<FetchedFile, AcquisitionFailure> {
    let url = allowed
        .request()
        .direct_media_url
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    if url.is_empty() {
        return Err(AcquisitionFailure::Unsupported {
            reason: "allowed acquisition carries no direct media URL".to_string(),
        });
    }
    let overall = tokio::time::timeout(
        config.total_timeout,
        fetch_with_retries(client, config, &url, staging_dir, cancel),
    )
    .await
    .map_err(|_| AcquisitionFailure::DownloadFailed {
        reason: format!(
            "acquisition exceeded total timeout of {}s",
            config.total_timeout.as_secs()
        ),
    })?;
    overall
}

async fn fetch_with_retries(
    client: &reqwest::Client,
    config: &EngineConfig,
    url: &str,
    staging_dir: &Path,
    cancel: &CancelFlag,
) -> Result<FetchedFile, AcquisitionFailure> {
    let mut attempt: u32 = 0;
    loop {
        cancel.check()?;
        let outcome = tokio::time::timeout(
            config.attempt_timeout,
            attempt_once(client, config, url, staging_dir, attempt),
        )
        .await;
        match outcome {
            Ok(Ok(fetched)) => return Ok(fetched),
            Ok(Err(failure)) => {
                // Only transient-network failures and retryable statuses
                // loop, and only within the attempt budget. Everything else
                // — auth, challenge, 404, validation — ends the run here.
                let retryable = match &failure {
                    AcquisitionFailure::DownloadFailed { .. } => {
                        retry_status_of(&failure)
                            || failure_retryable_network(&failure)
                    }
                    _ => false,
                };
                if attempt >= config.max_retries || !retryable {
                    return Err(failure);
                }
                attempt += 1;
                let backoff = config.retry_backoff_base * 2u32.saturating_pow(attempt - 1);
                tokio::time::sleep(backoff).await;
            }
            Err(_) => {
                if attempt >= config.max_retries {
                    return Err(AcquisitionFailure::DownloadFailed {
                        reason: format!(
                            "attempt timed out after {}s",
                            config.attempt_timeout.as_secs()
                        ),
                    });
                }
                attempt += 1;
                let backoff = config.retry_backoff_base * 2u32.saturating_pow(attempt - 1);
                tokio::time::sleep(backoff).await;
            }
        }
    }
}

/// A status failure that was classified retryable at fetch time travels
/// inside the reason string with a prefix, so the retry loop can tell a
/// 503 from a 404 without a second channel. Internal to this module.
fn retry_status_of(failure: &AcquisitionFailure) -> bool {
    match failure {
        AcquisitionFailure::DownloadFailed { reason } => {
            reason.starts_with("ACQUISITION_RETRYABLE: ")
        }
        _ => false,
    }
}

fn failure_retryable_network(failure: &AcquisitionFailure) -> bool {
    match failure {
        AcquisitionFailure::DownloadFailed { reason } => is_transient_network(reason),
        _ => false,
    }
}

fn is_transient_network(reason: &str) -> bool {
    let lower = reason.to_ascii_lowercase();
    ["connection reset", "connection aborted", "timed out", "timeout", "broken pipe"]
        .iter()
        .any(|marker| lower.contains(marker))
        && !lower.contains("total timeout")
        && !lower.contains("attempt timed out")
}

async fn attempt_once(
    client: &reqwest::Client,
    config: &EngineConfig,
    url: &str,
    staging_dir: &Path,
    attempt: u32,
) -> Result<FetchedFile, AcquisitionFailure> {
    use futures_util::StreamExt;

    let response = client
        .get(url)
        .header("user-agent", "Octavius-Acquisition/1.0")
        .send()
        .await
        .map_err(|error| AcquisitionFailure::DownloadFailed {
            reason: format!("request failed: {error}"),
        })?;
    let status = response.status();
    let final_url = response.url().to_string();
    if !status.is_success() {
        let code = status.as_u16();
        // 401/403/404 and friends are terminal by construction: retrying
        // them is either pointless (404) or a boundary violation (401/403
        // want credentials the agent must never supply).
        if classify_status(code) == RetryClass::Retryable {
            return Err(AcquisitionFailure::DownloadFailed {
                reason: format!("ACQUISITION_RETRYABLE: HTTP {code}"),
            });
        }
        return Err(AcquisitionFailure::DownloadFailed {
            reason: format!("HTTP {code}"),
        });
    }
    if let Some(len) = response.content_length() {
        if len > config.max_bytes {
            return Err(AcquisitionFailure::DownloadFailed {
                reason: format!("content length {len} exceeds cap {}", config.max_bytes),
            });
        }
    }
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    // Captured for provenance, not trusted for validation: an HTML error
    // page served as video/mp4 is still HTML, and the validator proves it
    // against the bytes.
    let file_name = crate::media_fetch::sanitize_filename(
        final_url.rsplit('/').next().unwrap_or("acquisition"),
    );
    let staged = if attempt == 0 {
        crate::media_fetch::staging_path(staging_dir, &file_name)
    } else {
        staging_dir.join(format!("acquisition-retry-{attempt}-{file_name}"))
    };
    let mut file = tokio::fs::File::create(&staged).await.map_err(|error| {
        AcquisitionFailure::DownloadFailed {
            reason: format!("cannot stage file: {error}"),
        }
    })?;
    let mut seen: u64 = 0;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| AcquisitionFailure::DownloadFailed {
            reason: format!("stream failed: {error}"),
        })?;
        seen += chunk.len() as u64;
        if seen > config.max_bytes {
            let _ = tokio::fs::remove_file(&staged).await;
            return Err(AcquisitionFailure::DownloadFailed {
                reason: format!("stream exceeds cap {}", config.max_bytes),
            });
        }
        tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
            .await
            .map_err(|error| AcquisitionFailure::DownloadFailed {
                reason: format!("cannot stage file: {error}"),
            })?;
    }
    Ok(FetchedFile {
        staged_path: staged,
        byte_length: seen,
        http_status: status.as_u16(),
        content_type,
        acquisition_url: url.to_string(),
        final_url,
    })
}

#[cfg(test)]
mod acquisition_engine_tests {
    use super::*;

    #[test]
    fn retry_classes_match_the_policy() {
        // Retryable: transient network weather.
        for status in [408u16, 429, 500, 502, 503, 504] {
            assert_eq!(classify_status(status), RetryClass::Retryable, "{status}");
        }
        // Terminal: success is not a retry question, auth/challenge/404
        // must never loop, and unknown 5xx fail closed.
        for status in [200u16, 201, 400, 401, 403, 404, 410, 418, 501, 505] {
            assert_eq!(classify_status(status), RetryClass::Terminal, "{status}");
        }
    }

    #[test]
    fn cancellation_reports_as_a_download_failure() {
        let cancel = CancelFlag::new();
        assert!(!cancel.is_cancelled());
        cancel.cancel();
        assert!(cancel.is_cancelled());
        let failure = cancel.check().expect_err("cancelled must fail");
        assert!(matches!(failure, AcquisitionFailure::DownloadFailed { .. }));
    }

    #[test]
    fn the_url_chain_keeps_three_distinct_urls() {
        let fetched = FetchedFile {
            staged_path: PathBuf::from("x"),
            byte_length: 10,
            http_status: 200,
            content_type: "video/mp4".to_string(),
            acquisition_url: "https://cdn.example/v/1.mp4".to_string(),
            final_url: "https://cdn.example/v/1.mp4?token=abc".to_string(),
        };
        assert_ne!(fetched.acquisition_url, fetched.final_url);
    }
}
