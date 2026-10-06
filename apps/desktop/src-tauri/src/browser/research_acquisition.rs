//! NEXT 8 — the acquisition subsystem contract: the auditable boundary
//! between "the agent found something" and "Octavius owns a valid media
//! asset". One production path:
//!
//! ```text
//! RankedCandidate → plan → Allowed → provider → engine → validate →
//! hash → dedup → register → import
//! ```
//!
//! The critical distinction this module exists to enforce:
//!
//! > **A candidate being good does NOT mean its file is downloadable.**
//!
//! Acquisition failure therefore never mutates research state — by
//! construction, not by discipline: planning takes its input by reference
//! and returns a new value, and the engine only accepts an [`AllowedAcquisition`]
//! that planning produced. There is no handle back into the research
//! session to corrupt, and no path from a Tier-3 situation to the network.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::research_candidates::MediaCandidate;
use super::research_fulfillment::{
    FulfillmentNext, FulfillmentState, FulfillmentVerdict,
};
use super::research_scoring::RankedCandidate;

/// What the acquisition is acquiring. Owned by this contract: research
/// candidates carry no media-kind signal, so the caller states what the
/// direct URL (when one exists) points at. Validation (8C) then proves it
/// against the bytes — a wrong claim fails at the magic-signature stage,
/// not silently.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Image,
}

/// How a file may legitimately be obtained. Tier 1 only, for now:
///
/// - **Tier 1 — direct media.** The candidate exposes a legitimate direct
///   media URL: GET → validate → hash → provenance. The only method `decide`
///   can currently allow.
/// - **Tier 2 — provider adapter.** A provider's legitimate download
///   mechanism, behind a named adapter. Declared here so the decision has a
///   place to point; no adapter exists yet, and none is built until 8B proves
///   the direct path on one clean source.
/// - **Tier 3 — authentication / paywall / challenge.** Never a method.
///   It is a decision — [`AcquisitionDecision::RequiresHuman`] — and the
///   human-only invariant applies: the agent must not solve it, bypass it,
///   or credential it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcquisitionMethod {
    /// A direct media URL fetched with a plain GET.
    DirectDownload,
    /// A provider's legitimate download mechanism. The name identifies the
    /// adapter; resolving it is a later phase's job.
    ProviderAdapter(String),
}

/// Everything acquisition needs to decide, independent of research state.
/// Built from a ranked candidate plus the direct-URL evidence the caller
/// has (or has not) established — never guessed from a file extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AcquisitionRequest {
    pub source_url: String,
    pub canonical_url: String,
    pub source_domain: String,
    pub source_title: Option<String>,
    pub media_kind: MediaKind,
    /// A legitimate direct media URL, when one is known. `None` means "not
    /// established" — never "assume the page URL is the file".
    pub direct_media_url: Option<String>,
    /// Tier-3 evidence: the candidate came from or through a wall, paywall,
    /// login, or challenge. When true the human gate wins over everything.
    pub requires_human: bool,
    pub research_task_id: String,
    /// The candidate's rank and score travel with the request so the
    /// acquisition layer can walk the ranked pool in order without asking
    /// research twice.
    pub candidate_rank: usize,
    pub candidate_score: i32,
}

impl AcquisitionRequest {
    /// Bridge a ranked candidate into an acquisition request. The caller
    /// states the Tier-1 evidence (kind, direct URL) and the Tier-3
    /// evidence explicitly: this constructor refuses to infer a download
    /// URL from a page URL, a title, or an extension, because that
    /// inference is exactly the lie this layer exists to prevent.
    pub fn from_ranked(
        candidate: &RankedCandidate,
        task_id: &str,
        media_kind: MediaKind,
        direct_media_url: Option<String>,
        requires_human: bool,
    ) -> Self {
        let inner: &MediaCandidate = &candidate.candidate;
        Self {
            source_url: inner.provenance_url.clone(),
            canonical_url: inner.provenance_url.clone(),
            source_domain: inner.source_domain.clone(),
            source_title: inner.title.clone(),
            media_kind,
            direct_media_url,
            requires_human,
            research_task_id: task_id.to_string(),
            candidate_rank: candidate.rank,
            candidate_score: candidate.score.total,
        }
    }
}

/// The acquisition verdict for one request. Three states, no strings:
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcquisitionDecision {
    /// Proceed with the named method. Decided, not attempted: attempting is
    /// a later phase, and attempting can still fail without touching
    /// research state.
    Allowed { method: AcquisitionMethod },
    /// Tier 3. Stop and hand to the human. The agent must not solve,
    /// bypass, poll, or credential whatever stands in the way.
    RequiresHuman { reason: String },
    /// No legitimate mechanism is established. Not an error and not a
    /// wall — the pool simply moves on to the next ranked candidate.
    Unsupported { reason: String },
}

/// Decide, purely. The order is the invariant: the human gate is checked
/// first so no direct-URL evidence can ever outrank a Tier-3 situation.
pub fn decide(request: &AcquisitionRequest) -> AcquisitionDecision {
    if request.requires_human {
        return AcquisitionDecision::RequiresHuman {
            reason: format!(
                "authentication, paywall, or challenge stands between the candidate and its file ({}); human action required",
                request.source_domain
            ),
        };
    }
    if let Some(url) = request.direct_media_url.as_deref() {
        if !url.trim().is_empty() {
            return AcquisitionDecision::Allowed {
                method: AcquisitionMethod::DirectDownload,
            };
        }
    }
    AcquisitionDecision::Unsupported {
        reason: format!(
            "no direct media URL established for {}; provider adapters do not exist yet",
            request.source_url
        ),
    }
}

/// The byte-validation gate order, named now so 8C fills in stages without
/// renaming the contract. Each stage must pass before the next runs; the
/// first failure names the stage, because "invalid file" explains nothing
/// and "magic signature mismatch after HTTP 200 with text/html" does.
///
/// Deliberately untrusted inputs, all of them: extension, Content-Type,
/// status code, title, and page metadata prove nothing about the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationStage {
    /// The HTTP status is acceptable.
    HttpStatus,
    /// Content was actually received.
    ContentReceived,
    /// Magic/container signature matches a known media container.
    MagicSignature,
    /// A media parser accepts the container.
    Container,
    /// The container carries the expected stream (video, image).
    StreamPresent,
    /// The codec/container is readable.
    CodecReadable,
}

/// Every way an acquisition attempt can end without a validated asset.
/// Explicit variants, never an opaque string: the pool walker matches on
/// these to decide whether the next candidate is worth trying.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcquisitionFailure {
    /// Tier 3 met during the attempt. Stop; human owns it now.
    RequiresHuman { reason: String },
    /// No mechanism available. Move to the next candidate.
    Unsupported { reason: String },
    /// The candidate never reached acquisition: pool-relative scoring
    /// discarded it. A candidate-level outcome, NOT a subsystem failure —
    /// the agent must be able to read this and move on, exactly like
    /// `unsupported`, instead of seeing an exception and retrying.
    Discarded { reason: String },
    /// The transfer itself failed. The candidate is untouched; retry policy
    /// is the caller's business, not research's.
    DownloadFailed { reason: String },
    /// The bytes failed the named validation stage. The URL, the status,
    /// and the metadata all looked fine — the bytes did not.
    ValidationFailed {
        stage: ValidationStage,
        detail: String,
    },
}

/// A validated Octavius asset. Identity is the bytes: `asset_id` derives
/// deterministically from the SHA-256 digest, so the same file acquired
/// twice (or from two URLs) is the same asset, and a changed file is a
/// different one. The URL is provenance, never identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ValidatedAsset {
    /// Deterministic: derived from `sha256`, not assigned.
    pub asset_id: String,
    /// SHA-256 over the exact downloaded bytes, lowercase hex.
    pub sha256: String,
    /// Where the bytes live: the hash-named store path.
    pub local_path: String,
    pub media_kind: MediaKind,
    pub container: Option<String>,
    pub codec: Option<String>,
    pub duration_ms: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// The complete source → bytes chain. Kept whole, never reduced to a
    /// filename: this is what makes the asset auditable.
    pub provenance: AcquisitionProvenance,
}

impl ValidatedAsset {
    /// The deterministic identity rule, in one place so every later phase
    /// uses it: `acq-` plus the first 16 hex characters of the digest.
    /// Sixteen hex chars (64 bits) is the human handle; the full `sha256`
    /// beside it is the actual identity.
    pub fn asset_id_for_digest(sha256: &str) -> String {
        let head: String = sha256.chars().take(16).collect();
        format!("acq-{head}")
    }
}

/// The complete source → bytes relationship. Deliberately more than a URL:
///
/// - `source_url != acquisition_url != final_url` are all kept, because
///   redirects and CDN handoffs are facts about where the bytes came from.
/// - `observed_license` is the page's verbatim statement (or nothing).
///   It is NEVER converted into a free/not-free boolean: the research
///   system's known-positive / unknown / known-negative discipline runs
///   straight through acquisition into the asset record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AcquisitionProvenance {
    pub research_task_id: String,
    pub candidate_rank: usize,
    pub candidate_score: i32,
    pub source_domain: String,
    /// The page the candidate was read from.
    pub source_url: String,
    pub canonical_url: String,
    /// The URL the bytes were requested from.
    pub acquisition_url: String,
    /// The URL the bytes actually arrived from, after redirects.
    pub final_url: String,
    pub source_title: Option<String>,
    /// ISO-8601 acquisition time, set by the acquirer.
    pub acquired_at: String,
    pub acquisition_method: AcquisitionMethod,
    /// The provider that established the acquisition URL.
    pub provider: String,
    pub http_status: u16,
    /// The server's claimed content type, captured — never trusted.
    pub content_type: String,
    pub byte_length: u64,
    pub sha256: String,
    /// Verbatim page statement about terms, or `None` for "the page said
    /// nothing". Never a legal conclusion.
    pub observed_license: Option<String>,
    /// One line per validation stage that ran, in order. The evidence trail
    /// a production diagnostic reads first.
    pub validation_evidence: Vec<String>,
}

/// Fulfillment progress for asset-requesting runs, attached to every
/// acquisition report when the task carries a goal. This is how the agent
/// knows whether to acquire the next candidate, discover more, present,
/// or report an honest partial — without re-deriving any of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FulfillmentProgress {
    pub requested: usize,
    pub imported: usize,
    pub state: FulfillmentState,
    pub next: FulfillmentNext,
    pub remaining_viable: usize,
    pub discovery_remaining: bool,
    pub message: String,
}

impl From<&FulfillmentVerdict> for FulfillmentProgress {
    fn from(verdict: &FulfillmentVerdict) -> Self {
        Self {
            requested: verdict.requested,
            imported: verdict.imported,
            state: verdict.state.clone(),
            next: verdict.next,
            remaining_viable: verdict.remaining_viable,
            discovery_remaining: verdict.discovery_remaining,
            message: verdict.message.clone(),
        }
    }
}
/// solely through [`plan`], which runs the decision first — so by the time
/// any code holds one of these, `RequiresHuman` and `Unsupported` have
/// already been excluded. The human boundary is structural: there is no
/// constructor that takes a request straight to the network.
#[derive(Debug, Clone)]
pub struct AllowedAcquisition {
    request: AcquisitionRequest,
    method: AcquisitionMethod,
}

impl AllowedAcquisition {
    pub fn request(&self) -> &AcquisitionRequest {
        &self.request
    }
    pub fn method(&self) -> &AcquisitionMethod {
        &self.method
    }
}

/// Plan one request: decide, then wrap. `RequiresHuman` and `Unsupported`
/// return as failures here — before any provider, engine, or byte exists.
pub fn plan(request: AcquisitionRequest) -> Result<AllowedAcquisition, AcquisitionFailure> {
    match decide(&request) {
        AcquisitionDecision::Allowed { method } => Ok(AllowedAcquisition { request, method }),
        AcquisitionDecision::RequiresHuman { reason } => {
            Err(AcquisitionFailure::RequiresHuman { reason })
        }
        AcquisitionDecision::Unsupported { reason } => {
            Err(AcquisitionFailure::Unsupported { reason })
        }
    }
}

/// How a provider turns a candidate into an acquisition URL. Providers
/// return the SAME [`AcquisitionRequest`] the common engine consumes —
/// they never get their own download semantics, their own validation, or
/// their own bypass around the human gate.
pub trait AcquisitionProvider: Send + Sync {
    fn name(&self) -> &'static str;
    /// Establish (or refuse) the acquisition URL for an already-allowed
    /// request. The provider re-checks URL safety at this boundary: a
    /// request that arrives with credentials in the URL, a non-https
    /// scheme, or an unresolvable host is refused here even if planning
    /// let it through.
    fn resolve(&self, allowed: &AllowedAcquisition) -> Result<AcquisitionRequest, AcquisitionFailure>;
}

/// Tier 1: a legitimate direct media URL fetched with a plain GET. Accepts
/// only what the caller established — it manufactures nothing, infers
/// nothing, and follows no page, form, or script to find a file.
pub struct DirectHttpProvider;

impl AcquisitionProvider for DirectHttpProvider {
    fn name(&self) -> &'static str {
        "direct_http"
    }

    fn resolve(&self, allowed: &AllowedAcquisition) -> Result<AcquisitionRequest, AcquisitionFailure> {
        let request = allowed.request();
        let url = request.direct_media_url.as_deref().unwrap_or("").trim();
        if url.is_empty() {
            return Err(AcquisitionFailure::Unsupported {
                reason: "direct_http provider received a request with no direct media URL"
                    .to_string(),
            });
        }
        // Defense in depth at the execution boundary: the planner checks
        // presence, the provider checks safety. Credentials in the URL are
        // refused outright — acquisition never carries authentication.
        if let Some(after_scheme) = url.split("://").nth(1) {
            let authority = after_scheme
                .split(['/', '?', '#'])
                .next()
                .unwrap_or("");
            if authority.contains('@') {
                return Err(AcquisitionFailure::RequiresHuman {
                    reason: "acquisition URL carries credentials; human action required"
                        .to_string(),
                });
            }
        }
        if let Err(reason) = crate::media_fetch::validate_fetch_url(url) {
            return Err(AcquisitionFailure::Unsupported { reason });
        }
        Ok(request.clone())
    }
}

/// The acquisition lifecycle, explicit. Progress states flow forward;
/// terminal states end the run. No ambiguous intermediate state, and the
/// report records every transition with a timestamp and a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcquisitionState {
    Planned,
    Acquiring,
    Downloaded,
    Validating,
    Validated,
    Hashed,
    Registered,
    Imported,
    RequiresHuman,
    Unsupported,
    /// A candidate-level rejection: scoring discarded it before acquisition.
    Discarded,
    AcquisitionFailed,
    ValidationFailed,
}

impl AcquisitionState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            AcquisitionState::RequiresHuman
                | AcquisitionState::Unsupported
                | AcquisitionState::Discarded
                | AcquisitionState::AcquisitionFailed
                | AcquisitionState::ValidationFailed
                | AcquisitionState::Imported
        )
    }
}

/// One recorded lifecycle transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StateTransition {
    pub state: AcquisitionState,
    pub at_ms: u64,
    pub note: String,
}

/// The full account of one acquisition run: every state it passed
/// through, and how it ended. Returned for success AND failure — a failed
/// acquisition explains itself with the same shape a success does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AcquisitionReport {
    pub task_id: String,
    pub source_url: String,
    pub provider: String,
    pub transitions: Vec<StateTransition>,
    pub terminal: AcquisitionState,
    /// The Octavius media-asset id, when the run imported (or reused).
    pub asset_id: Option<String>,
    /// The existing asset id, when deduplication reused one.
    pub reused_asset_id: Option<String>,
    pub failure: Option<AcquisitionFailure>,
    pub provenance: Option<AcquisitionProvenance>,
    /// Present only when the task carries an asset goal. Additive: reports
    /// from before goals existed deserialize with `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fulfillment: Option<FulfillmentProgress>,
}

/// SHA-256 over the exact bytes that will be stored — the 8D primitive,
/// defined in the contract so every later phase hashes the same way.
/// "The URL is not the asset identity. The bytes are."
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod acquisition_contract_tests {
    use super::super::research_candidates::{Downloadability, MediaCandidate};
    use super::super::research_scoring::{RankedCandidate, RelevanceTier, Score};
    use super::*;

    fn ranked(url: &str) -> RankedCandidate {
        RankedCandidate {
            rank: 1,
            candidate: MediaCandidate {
                source_domain: "pixabay.com".to_string(),
                title: Some("City Skyline".to_string()),
                preview_url: None,
                direct_media_url: None,
                observed_media: Vec::new(),
                duration_ms: None,
                width: None,
                height: None,
                aspect_ratio: None,
                license: None,
                downloadability: Downloadability::Unknown,
                provenance_url: url.to_string(),
                tab_id: None,
                trust: "untrusted-web-content".to_string(),
                retrieval_method: crate::browser::research_candidates::RetrievalMethod::BrowserProbe,
                evidence: None,
            },
            score: Score {
                total: 51,
                relevance: RelevanceTier::Strong,
                components: Vec::new(),
            },
        }
    }

    fn allowed_request() -> AcquisitionRequest {
        AcquisitionRequest::from_ranked(
            &ranked("https://pixabay.com/videos/city-1/"),
            "research-task-1",
            MediaKind::Video,
            Some("https://cdn.pixabay.com/video/2024/city-1.mp4".to_string()),
            false,
        )
    }

    #[test]
    fn a_direct_url_is_allowed_by_the_direct_method() {
        let decision = decide(&allowed_request());
        assert_eq!(
            decision,
            AcquisitionDecision::Allowed {
                method: AcquisitionMethod::DirectDownload,
            }
        );
    }

    #[test]
    fn the_human_gate_outranks_a_direct_url() {
        // The invariant as a test: even with a perfect Tier-1 URL in hand,
        // Tier-3 evidence decides. No direct-URL evidence can outrank a wall.
        let mut request = allowed_request();
        request.requires_human = true;
        let decision = decide(&request);
        assert!(
            matches!(decision, AcquisitionDecision::RequiresHuman { .. }),
            "Tier 3 must win, got {decision:?}"
        );
    }

    #[test]
    fn no_direct_url_is_unsupported_not_an_error() {
        // The Adobe case: excellent candidate, no established file. The
        // pool moves on; nothing failed, nothing is blocked.
        let request = AcquisitionRequest::from_ranked(
            &ranked("https://stock.adobe.com/clip/1"),
            "research-task-1",
            MediaKind::Video,
            None,
            false,
        );
        let decision = decide(&request);
        assert!(
            matches!(decision, AcquisitionDecision::Unsupported { .. }),
            "got {decision:?}"
        );
    }

    #[test]
    fn an_empty_direct_url_is_not_a_direct_url() {
        let mut request = allowed_request();
        request.direct_media_url = Some("   ".to_string());
        assert!(matches!(decide(&request), AcquisitionDecision::Unsupported { .. }));
    }

    #[test]
    fn the_request_carries_rank_so_the_pool_walks_in_order() {
        let mut candidate = ranked("https://pixabay.com/videos/city-1/");
        candidate.rank = 3;
        let request = AcquisitionRequest::from_ranked(
            &candidate,
            "research-task-1",
            MediaKind::Video,
            None,
            false,
        );
        assert_eq!(request.candidate_rank, 3);
        assert_eq!(request.candidate_score, 51);
        assert_eq!(request.source_domain, "pixabay.com");
    }

    #[test]
    fn the_bridge_never_fabricates_a_direct_url() {
        // The lie this layer exists to prevent: from_ranked must carry the
        // page URL as provenance and leave direct_media_url exactly as the
        // caller stated it — even when the candidate itself looks excellent.
        let request = AcquisitionRequest::from_ranked(
            &ranked("https://pixabay.com/videos/city-1/"),
            "research-task-1",
            MediaKind::Video,
            None,
            false,
        );
        assert_eq!(request.source_url, "https://pixabay.com/videos/city-1/");
        assert_eq!(request.direct_media_url, None);
        assert!(matches!(decide(&request), AcquisitionDecision::Unsupported { .. }));
    }

    #[test]
    fn plan_wraps_allowed_and_rejects_the_rest_before_any_network() {
        // plan() is the structural gate: the engine never sees anything
        // but an AllowedAcquisition, so RequiresHuman/Unsupported can never
        // reach the network even if a future caller forgets to check.
        let allowed = plan(allowed_request()).expect("direct URL must plan");
        assert_eq!(allowed.method(), &AcquisitionMethod::DirectDownload);

        let mut human = allowed_request();
        human.requires_human = true;
        let failure = plan(human).expect_err("Tier 3 must not plan");
        assert!(matches!(failure, AcquisitionFailure::RequiresHuman { .. }));

        let unsupported = AcquisitionRequest::from_ranked(
            &ranked("https://stock.adobe.com/clip/1"),
            "research-task-1",
            MediaKind::Video,
            None,
            false,
        );
        let failure = plan(unsupported).expect_err("no URL must not plan");
        assert!(matches!(failure, AcquisitionFailure::Unsupported { .. }));
    }

    #[test]
    fn the_provider_refuses_credentials_and_private_hosts() {
        let provider = DirectHttpProvider;
        let allowed = plan(allowed_request()).expect("must plan");

        // Credentials in the URL escalate to the human gate — acquisition
        // never carries authentication, even embedded in a URL.
        let mut sneaky = allowed_request();
        sneaky.direct_media_url =
            Some("https://user:pass@cdn.pixabay.com/video/1.mp4".to_string());
        let sneaky_allowed = AllowedAcquisition {
            request: sneaky,
            method: AcquisitionMethod::DirectDownload,
        };
        let failure = provider
            .resolve(&sneaky_allowed)
            .expect_err("credentials must be refused");
        assert!(matches!(failure, AcquisitionFailure::RequiresHuman { .. }));

        // Private-network hosts are unsupported, not a wall: no human can
        // fix a URL the fetcher must never touch.
        let mut local = allowed_request();
        local.direct_media_url = Some("https://127.0.0.1/video/1.mp4".to_string());
        let local_allowed = AllowedAcquisition {
            request: local,
            method: AcquisitionMethod::DirectDownload,
        };
        let failure = provider
            .resolve(&local_allowed)
            .expect_err("loopback must be refused");
        assert!(matches!(failure, AcquisitionFailure::Unsupported { .. }));

        let resolved = provider.resolve(&allowed).expect("clean URL resolves");
        assert_eq!(resolved.direct_media_url, allowed.request().direct_media_url);
        assert_eq!(provider.name(), "direct_http");
    }

    #[test]
    fn terminal_states_are_exactly_the_endings() {
        for state in [
            AcquisitionState::RequiresHuman,
            AcquisitionState::Unsupported,
            AcquisitionState::Discarded,
            AcquisitionState::AcquisitionFailed,
            AcquisitionState::ValidationFailed,
            AcquisitionState::Imported,
        ] {
            assert!(state.is_terminal(), "{state:?} must be terminal");
        }
        for state in [
            AcquisitionState::Planned,
            AcquisitionState::Acquiring,
            AcquisitionState::Downloaded,
            AcquisitionState::Validating,
            AcquisitionState::Validated,
            AcquisitionState::Hashed,
            AcquisitionState::Registered,
        ] {
            assert!(!state.is_terminal(), "{state:?} must not be terminal");
        }
    }

    #[test]
    fn asset_identity_is_the_bytes_not_the_url() {
        let a = ValidatedAsset::asset_id_for_digest(
            "a81c0000000000000000000000000000000000000000000000000000009f21",
        );
        let b = ValidatedAsset::asset_id_for_digest(
            "a81c0000000000000000000000000000000000000000000000000000009f21",
        );
        let c = ValidatedAsset::asset_id_for_digest(
            "ffff0000000000000000000000000000000000000000000000000000000000",
        );
        assert_eq!(a, b, "same bytes must be the same asset");
        assert_ne!(a, c, "different bytes must be different assets");
        assert!(a.starts_with("acq-"));
    }

    #[test]
    fn sha256_matches_the_nist_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn the_contract_serializes_for_the_future_agent_surface() {
        // 8F/8G and any future tool surface will move these as JSON; the
        // shape is pinned now so later phases cannot silently reshape it.
        let decision = decide(&allowed_request());
        let json = serde_json::to_string(&decision).unwrap();
        assert!(json.contains("direct_download"), "got {json}");
        let failure = AcquisitionFailure::ValidationFailed {
            stage: ValidationStage::MagicSignature,
            detail: "HTTP 200 with text/html".to_string(),
        };
        let json = serde_json::to_string(&failure).unwrap();
        assert!(json.contains("magic_signature"), "got {json}");
    }
}
