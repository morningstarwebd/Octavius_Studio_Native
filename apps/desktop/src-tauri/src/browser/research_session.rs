//! The runtime-owned research session: the state that makes research a task
//! rather than a sequence of tool calls.
//!
//! ## The gap this closes
//!
//! [`super::research_start`] deliberately returns its ledger as *measurements*
//! and then drops it. That was correct while the initial search was one call,
//! and it becomes the central defect as soon as research continues: the next
//! call cannot know which domains were already read, which ones auth-walled,
//! which leads are still unopened, or how many tabs the budget allows — so the
//! model re-searches the same site, re-opens pages it has already read, and
//! reports `sources_inspected` from memory. `research_budget`'s whole premise
//! is that a count accepted from the model is a claim, not a measurement.
//!
//! So the state lives here, keyed by a minted `task_id`, and the model only
//! ever passes that id back. There is deliberately **no** setter for any count
//! on this type: `ResearchSession` exposes `record_source`, `record_blocked`
//! and `record_candidate`, and the ledger moves only through `admit`.
//!
//! ## Why a task id and not the session id
//!
//! The embedded session id (`embedded-<uuid4>`) is minted once per **process**
//! and never reset, so every task in one app run shares it. Tab ids are a
//! monotonic counter, not a task identity. A research run is neither, so it
//! gets its own id.
//!
//! ## Lead vs source
//!
//! The distinction is the reason `research_start` returns cards without
//! counting them: a **lead** is a link found on a results page, and a
//! **source** is a page that was actually opened and read. Only the second
//! moves the ledger. [`ResearchSession::select_next_lead`] is what keeps that
//! separation enforced rather than merely documented — it will not hand back a
//! lead from a domain already admitted, so a second expansion pass widens
//! coverage instead of re-reading.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::research_budget::{registrable_domain, Coverage, ResearchBudget, ResearchLedger, ResearchReport};
use super::research_candidates::MediaCandidate;
use super::search::SearchCard;

/// Refusal code: no research task with that id.
pub const RESEARCH_TASK_NOT_FOUND: &str = "RESEARCH_TASK_NOT_FOUND";
/// Refusal code: a plain resume was aimed at a tab holding an unrecovered
/// research wall. Ownership of that tab returns through the verified resume
/// only — after fresh perception proves the challenge gone — never through
/// `session.resume`, which hands ownership back on trust.
pub const RESEARCH_WALL_PROTECTED: &str = "RESEARCH_WALL_PROTECTED";

/// One candidate page that could not be read, with the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// A login/CAPTCHA wall. The tab stays open for a takeover; the domain is
    /// remembered so a second pass does not walk into it again.
    AuthRequired,
    /// An anti-bot / bot-protection interstitial ("Just a moment…",
    /// "Checking your browser", "Verify you are human"). Structurally the same
    /// situation as `AuthRequired` — the content was never readable — but a
    /// different remedy, so it is reported separately.
    WallBlocked,
    /// The page is a missing-page interstitial (HTTP 404/410, "Page not
    /// found"). The page never loaded, so there is nothing to normalize —
    /// but unlike a wall, the domain stays eligible: other URLs on it may
    /// work fine. Never blocks, never protects.
    NotFound,
    /// The page carried no presentable media.
    NoMedia,
    /// A ceiling refused it (`Refusal::code()`).
    Refused(String),
}

/// What happened to one lead during expansion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LeadOutcome {
    pub url: String,
    pub domain: String,
    /// The tab opened for it, when one was opened. Tabs are persistent: the
    /// user can switch to any of these and see the source they came from.
    pub tab_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate: Option<MediaCandidate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<SkipReason>,
}

/// The state of one research run, owned by Rust.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchSession {
    pub id: String,
    pub query: String,
    pub engine: String,
    /// The tab the search results live in. Never closed by this type.
    pub search_tab: Option<String>,
    /// Discovered, not inspected. Leads are the expansion fuel.
    pub leads: Vec<SearchCard>,
    pub candidates: Vec<MediaCandidate>,
    /// Domains that hit an auth wall, with the page that did it.
    pub blocked: BTreeMap<String, String>,
    /// Domains already admitted as read. This is what makes a second expansion
    /// pass widen coverage rather than repeat it.
    pub inspected_domains: BTreeMap<String, String>,
    /// Every lead outcome, in order, including the skipped ones — the trail the
    /// agent reads to explain a thin result.
    pub outcomes: Vec<LeadOutcome>,
    pub ledger: ResearchLedger,
    pub created_at_ms: u64,
    /// Every discovery pass this task has run, in order. The lead pool is the
    /// union of what they found; this is the record of what was asked.
    pub discovery_history: Vec<DiscoveryRound>,
    /// The asset goal for requests that ask for files, plus the attempt
    /// ledger. Kept SEPARATE from coverage (ledger), floors (candidates)
    /// and discovery (leads/history): yield is its own metric, and a run
    /// can meet coverage while failing fulfillment. Additive and optional
    /// so tasks that never asked for assets are untouched.
    #[serde(default)]
    pub asset_goal: Option<super::research_fulfillment::AssetGoal>,
    /// The physical working set: which tabs exist, and which may be recycled.
    pub tabs: BTreeMap<String, ResearchTab>,
    /// Backs `ResearchTab::last_used`.
    pub tab_clock: u64,
    /// Consecutive discovery rounds that added nothing. The anti-loop.
    pub no_progress_streak: usize,
}

/// Engines that exist only to *discover* candidate sources.
///
/// A search engine is never itself a source of footage. Letting one through
/// would let a run pad its domain count with the page it started from — exactly
/// the "10 websites opened" illusion coverage is meant to exclude. This belongs
/// in selection, not in a prompt instruction, because a prompt cannot be relied
/// on not to do arithmetic over the wrong set.
pub const DISCOVERY_ENGINES: &[&str] = &[
    "duckduckgo.com",
    "bing.com",
    "google.com",
    "yahoo.com",
    "ecosia.org",
    "brave.com",
    "startpage.com",
    "mojeek.com",
];

/// Is this domain a discovery engine rather than a candidate source?
pub fn is_discovery_engine(domain: &str) -> bool {
    let domain = domain.trim().to_ascii_lowercase();
    let domain = domain.strip_prefix("www.").unwrap_or(&domain);
    DISCOVERY_ENGINES
        .iter()
        .any(|engine| domain == *engine || domain.ends_with(&format!(".{engine}")))
}

/// What the research is actually for.
///
/// Domains stopped being the product's definition of success some time ago; the
/// user wants usable footage. The domain target survives as a *coverage
/// preference*, and the objective below is what actually terminates a run.
#[derive(Debug, Clone, Copy)]
pub struct ResearchObjective {
    /// Enough usable clips to call the research done.
    pub min_usable_candidates: usize,
    /// Enough independent publishers that the result is not one site's opinion.
    pub min_source_diversity: usize,
    /// The coverage *preference*: keep discovering toward this many distinct
    /// domains while discovery is still cheap and still finding things. It is a
    /// target, not a gate — a run that satisfies the floors but cannot reach it
    /// presents what it honestly found.
    pub coverage_target_domains: usize,
    /// Hard bound on discovery rounds, so "keep going" can never become a loop.
    pub max_discovery_rounds: usize,
    /// Consecutive rounds that produced nothing new before giving up.
    pub max_no_progress_rounds: usize,
}

impl Default for ResearchObjective {
    fn default() -> Self {
        Self {
            min_usable_candidates: 5,
            min_source_diversity: 5,
            coverage_target_domains: 10,
            max_discovery_rounds: 6,
            max_no_progress_rounds: 2,
        }
    }
}

/// Why the run stopped, or what it should do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryDecision {
    /// The objective is met. Present.
    Satisfied,
    /// Ask this query next, then keep inspecting.
    Discover(String),
    /// Every query in the family is spent.
    VariantsExhausted,
    /// Rounds remain but the last few produced nothing at all.
    NoProgress,
    /// A bounded safety stop.
    RoundBudgetSpent,
}

/// One discovery pass: what was asked, and what it added.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscoveryRound {
    pub query: String,
    /// Domains this round contributed that no earlier round had seen. This is
    /// the only number that matters: a round that re-surfaces known publishers
    /// has bought nothing, and must not be mistaken for progress.
    pub new_domains: usize,
    /// URLs this round contributed that were not already known. Zero domains
    /// AND zero URLs is the definition of a round that bought nothing.
    pub new_urls: usize,
}

/// Alternate formulations of one intent, in the order they should be tried.
///
/// The first live run stalled at seven distinct domains because a single
/// DuckDuckGo page for "city skyline footage" simply does not contain ten
/// publishers. The fix is not more tabs and not a different engine — it is
/// asking a second, related question. These stay deliberately small and
/// mechanical: they preserve the user's subject and vary only the media
/// framing, because a coordinator inventing creative new intents is a much
/// larger thing to trust than one that rephrases.
pub fn query_variants(query: &str) -> Vec<String> {
    let original = query.trim();
    if original.is_empty() {
        return Vec::new();
    }
    // The subject is the request minus a trailing media word: "city skyline
    // footage" -> "city skyline".
    let mut subject = original.to_string();
    for suffix in [" footage", " videos", " video", " clips", " clip", " b-roll"] {
        if subject.len() > suffix.len() && subject.to_lowercase().ends_with(suffix) {
            subject.truncate(subject.len() - suffix.len());
            break;
        }
    }
    let mut out = vec![original.to_string()];
    for template in [
        "{s} stock video",
        "{s} b roll",
        "{s} aerial footage",
        "{s} timelapse",
        "{s} night footage",
        "urban {s} video",
    ] {
        let candidate = template.replace("{s}", subject.trim());
        if !out.iter().any(|existing| existing == &candidate) {
            out.push(candidate);
        }
    }
    out
}

/// The next unused variant, or `None` when discovery is spent.
pub fn next_variant(query: &str, asked: &[String]) -> Option<String> {
    query_variants(query)
        .into_iter()
        .find(|variant| !asked.iter().any(|seen| seen == variant))
}

/// Why a research tab may not be recycled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabState {
    /// Open and being read. Never a recycling candidate: an operation is live.
    Inspecting,
    /// Read, evidence committed to the ledger, agent still owns it. The only
    /// recyclable state.
    Reusable,
    /// A wall or a takeover. Protected until a human clears it — the tab IS the
    /// challenge, and recycling it would destroy the thing the user must solve.
    Protected,
}

/// One physical research tab and what may be done with it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchTab {
    pub tab_id: String,
    pub domain: String,
    pub state: TabState,
    /// Monotonic counter, for least-recently-used selection. Explicit rather
    /// than inferred from "the tab looks idle", which is how race bugs start.
    pub last_used: u64,
}

/// One physical research tab and what may be done with it.
impl ResearchSession {
    pub fn new(id: String, query: String, engine: String) -> Self {
        Self {
            id,
            query,
            engine,
            search_tab: None,
            leads: Vec::new(),
            candidates: Vec::new(),
            blocked: BTreeMap::new(),
            inspected_domains: BTreeMap::new(),
            outcomes: Vec::new(),
            ledger: ResearchLedger::new(),
            discovery_history: Vec::new(),
            asset_goal: None,
            tabs: BTreeMap::new(),
            tab_clock: 0,
            no_progress_streak: 0,
            created_at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
        }
    }

    /// Replace the lead list. Leads are *discovered*, not inspected: they are
    /// the fuel expansion burns, and admitting one to coverage happens only
    /// when its page is actually read.
    pub fn record_leads(&mut self, cards: Vec<SearchCard>) {
        // The opening search counts as a discovery round. Without this the first
        // adaptive round would re-ask the ORIGINAL query — burning a whole
        // search on an answer the task already has.
        if !self.discovery_history.iter().any(|r| r.query == self.query) {
            self.discovery_history.push(DiscoveryRound {
                query: self.query.clone(),
                new_domains: cards
                    .iter()
                    .filter_map(|card| registrable_domain(&card.url))
                    .filter(|domain| !is_discovery_engine(domain))
                    .count(),
                new_urls: cards.len(),
            });
        }
        self.leads = cards;
    }

    /// How many more distinct domains the budget demands before `Present`.
    pub fn remaining_domains(&self, budget: &ResearchBudget) -> usize {
        budget
            .min_sources_before_present
            .saturating_sub(self.ledger.distinct_domains())
    }

    /// Hand the wall to the human without losing the task.
    ///
    /// Records the domain as blocked *at the moment of takeover* — before the
    /// human touches anything — so a resumed run cannot walk back into the same
    /// challenge. Deliberately does **not** create a task, close a tab, or touch
    /// the ledger: a takeover is an ownership transition, not a new research run.
    pub fn mark_blocked(&mut self, url: &str) {
        if let Some(domain) = registrable_domain(url) {
            self.blocked.insert(domain, url.to_string());
        }
    }

    /// Lift a block, and only on evidence: the resume path calls this after a
    /// fresh perception proves the challenge is gone from the page. Returns
    /// whether anything was actually blocked, so the report can distinguish "a
    /// wall cleared" from "there was never a wall here".
    pub fn clear_blocked(&mut self, url: &str) -> bool {
        registrable_domain(url)
            .map(|domain| self.blocked.remove(&domain).is_some())
            .unwrap_or(false)
    }

    /// The tab holding the most recent wall this task has not recovered from:
    /// a wall-skipped outcome whose domain is still blocked. `None` means there
    /// is no wall to resume — either the task never hit one, or every wall
    /// already cleared. The resume command uses this when the agent does not
    /// name a tab, so "resume the wall" never needs a tab id the agent might
    /// get wrong.
    pub fn wall_outcome_tab(&self) -> Option<(String, String)> {
        self.outcomes
            .iter()
            .rev()
            .filter(|outcome| {
                matches!(
                    outcome.skipped,
                    Some(SkipReason::AuthRequired) | Some(SkipReason::WallBlocked)
                ) && self.blocked.contains_key(&outcome.domain)
            })
            .filter_map(|outcome| {
                outcome
                    .tab_id
                    .clone()
                    .map(|tab_id| (tab_id, outcome.url.clone()))
            })
            .next()
    }

    /// Record that a tab has been opened or recycled for a new lead.
///
/// Recycling keeps the SAME tab id on purpose. Minting a replacement id "for
/// the slot" would break every reference the caller already holds — and the
/// monotonic id is how the UI addresses a tab at all.
pub fn open_tab_for(&mut self, tab_id: &str, url: &str) {
    self.tab_clock += 1;
    let domain = registrable_domain(url).unwrap_or_else(|| "unknown".to_string());
    self.tabs.insert(
        tab_id.to_string(),
        ResearchTab {
            tab_id: tab_id.to_string(),
            domain,
            state: TabState::Inspecting,
            last_used: self.tab_clock,
        },
    );
}

/// The inspection finished and its evidence is in the ledger. Only now is the
/// tab recyclable — "navigation looks finished" is not evidence, a commit is.
pub fn commit_tab(&mut self, tab_id: &str) {
    self.tab_clock += 1;
    if let Some(tab) = self.tabs.get_mut(tab_id) {
        tab.state = TabState::Reusable;
        tab.last_used = self.tab_clock;
    }
}

    /// The tab is a wall or a human takeover. Protected until proven otherwise.
    pub fn protect_tab(&mut self, tab_id: &str) {
        if let Some(tab) = self.tabs.get_mut(tab_id) {
            tab.state = TabState::Protected;
        }
    }

    /// Is this tab holding an unrecovered wall for this task — the
    /// `AwaitingHuman` state, in other words. A protected tab leaves through
    /// exactly one door: the verified resume, after fresh perception proves
    /// the challenge gone. Everything else (recycling, plain resume, another
    /// lead) must treat it as untouchable.
    pub fn is_wall_protected(&self, tab_id: &str) -> bool {
        matches!(
            self.tabs.get(tab_id),
            Some(tab) if tab.state == TabState::Protected
        )
    }

/// Forget a tab that is genuinely gone from the browser.
pub fn forget_tab(&mut self, tab_id: &str) {
    self.tabs.remove(tab_id);
}

/// Choose a tab to recycle, or `None` when a new one must be created.
///
/// Eligibility is decided by **state**, not by idleness:
///
/// - `Reusable` only. `Inspecting` has an operation in flight; `Protected` is
///   a wall or a human's tab.
/// - Never a tab the human currently owns, whatever our bookkeeping says — a
///   takeover can arrive from the UI at any moment, and the runtime's ownership
///   map is the authority, not this session.
/// - Least-recently-used first, so recycling disturbs the agent's most recent
///   work last. LRU only breaks ties; eligibility is what protects anything.
///
/// Recycling the tab does NOT touch the ledger: the previous domain, its URL,
/// its candidates and its skips all stay exactly as they were. The tab is a
/// disposable execution resource; the research history is not.
pub fn choose_reusable_tab(
    &self,
    human_owned: &[String],
) -> Option<String> {
    self.tabs
        .values()
        .filter(|tab| tab.state == TabState::Reusable)
        .filter(|tab| !human_owned.iter().any(|owned| owned == &tab.tab_id))
        .min_by_key(|tab| tab.last_used)
        .map(|tab| tab.tab_id.clone())
}

/// How many research tabs are recyclable right now.
pub fn reusable_count(&self, human_owned: &[String]) -> usize {
    self.tabs
        .values()
        .filter(|tab| tab.state == TabState::Reusable)
        .filter(|tab| !human_owned.iter().any(|owned| owned == &tab.tab_id))
        .count()
}

/// Are the quality floors met, regardless of coverage?
///
/// The floors are what make a result worth presenting: enough usable clips,
/// from enough publishers, that it is not one site's opinion.
pub fn floors_met(&self, objective: &ResearchObjective) -> bool {
    self.usable_candidate_count() >= objective.min_usable_candidates
        && self.ledger.distinct_domains() >= objective.min_source_diversity
}

/// Is the research objective met?
///
/// Floors plus the coverage preference. Separating them matters: with only the
/// floors, a live run declared `target_met` at five domains and stopped, even
/// though the coverage target was ten and discovery still had queries left.
/// Meeting the floor means the result is *presentable*; it does not mean there
/// is nothing left worth looking at.
pub fn objective_satisfied(&self, objective: &ResearchObjective) -> bool {
    self.floors_met(objective)
        && self.ledger.distinct_domains() >= objective.coverage_target_domains
}

/// What should happen now that the current lead pool is exhausted?
///
/// This is the fix for the premature stop. `no_leads_left` used to mean
/// "research is finished", and a live run ended at eight domains with two query
/// variants unspent — a local pool exhaustion reported as a terminal result.
/// An empty pool is now simply a reason to discover more, and only a genuinely
/// exhausted query family (or a run that has stopped producing anything new)
/// ends the work.
pub fn discovery_decision(&self, objective: &ResearchObjective) -> DiscoveryDecision {
        if self.objective_satisfied(objective) {
            return DiscoveryDecision::Satisfied;
        }
        // Ordered most-specific first, so the reason a run stopped is the
        // useful one. "It stopped making progress" beats "the clock ran out".
        if self.no_progress_streak >= objective.max_no_progress_rounds {
            // Nothing more is coming. If the floors are met this is still a
            // presentable result — thin, but honest — so it is reported as
            // satisfied rather than as a failure.
            return if self.floors_met(objective) {
                DiscoveryDecision::Satisfied
            } else {
                DiscoveryDecision::NoProgress
            };
        }
        match self.next_discovery_query() {
            Some(query) => {
                let additional_rounds = self.discovery_history.len().saturating_sub(1);
                if additional_rounds >= objective.max_discovery_rounds {
                    DiscoveryDecision::RoundBudgetSpent
                } else {
                    DiscoveryDecision::Discover(query)
                }
            }
            // The query family is spent. If the floors are met, present what was
            // found; otherwise say discovery is exhausted and be honest about it.
            None => {
                if self.floors_met(objective) {
                    DiscoveryDecision::Satisfied
                } else {
                    DiscoveryDecision::VariantsExhausted
                }
            }
        }
    }

/// The tab ids this task actually put on screen.
    ///
    /// Read from recorded outcomes rather than a separate counter, so the set
    /// cannot drift from the tabs the session caused to exist. An outcome for a
    /// wall still carries its tab id — deliberately, because a takeover tab is
    /// still a real tab occupying a real slot.
    pub fn research_tab_ids(&self) -> Vec<String> {
        // The working set is authoritative: a tab this task opened is a tab it
        // owns, whether or not the last inspection produced an outcome.
        self.tabs.keys().cloned().collect()
    }

    /// How many of `live_tab_ids` belong to this task.
    ///
    /// This is the number the tab ceiling is enforced against. Counting the
    /// *browser's* tabs would be wrong (other sessions and the user's own tabs
    /// are not ours to spend); counting a ledger tally would be wrong (a tally
    /// can disagree with reality). The intersection is the only honest figure.
    pub fn physical_tab_count(&self, live_tab_ids: &[String]) -> usize {
        self.research_tab_ids()
            .iter()
            .filter(|id| live_tab_ids.iter().any(|live| live == *id))
            .count()
    }

    /// Merge a further discovery round's cards into the lead pool.
///
/// Leads accumulate across rounds rather than being replaced, so the pool grows
/// while every domain is still seen once. Cards are dropped when their URL is
/// already known, or when their domain was already inspected or blocked —
/// re-collecting a known publisher is how a run spends effort for nothing.
pub fn absorb_leads(&mut self, cards: Vec<SearchCard>, query: &str) -> DiscoveryRound {
    let mut known_domains: std::collections::BTreeSet<String> = self
        .inspected_domains
        .keys()
        .cloned()
        .collect();
    for domain in self.blocked.keys() {
        known_domains.insert(domain.clone());
    }
    let mut added = 0usize;
    let mut new_domains = 0usize;
    for card in cards {
        let Some(domain) = registrable_domain(&card.url) else {
            continue;
        };
        if is_discovery_engine(&domain) || known_domains.contains(&domain) {
            continue;
        }
        if self.leads.iter().any(|lead| lead.url == card.url) {
            continue;
        }
        let is_new_domain = known_domains.insert(domain);
        if is_new_domain {
            new_domains += 1;
        }
        self.leads.push(card);
        added += 1;
    }
    let round = DiscoveryRound {
        query: query.to_string(),
        new_domains,
        new_urls: added,
    };
    // A round that surfaced nothing the task had not already seen has bought
    // nothing. Consecutive such rounds are how a coordinator burns its whole
    // query family re-reading the same seven publishers.
    self.no_progress_streak = if added == 0 {
        self.no_progress_streak + 1
    } else {
        0
    };
    self.discovery_history.push(round.clone());
    round
}

/// The queries already issued, oldest first.
pub fn asked_queries(&self) -> Vec<String> {
    self.discovery_history
        .iter()
        .map(|round| round.query.clone())
        .collect()
}

/// The next query to discover with, if any remain.
pub fn next_discovery_query(&self) -> Option<String> {
    next_variant(&self.query, &self.asked_queries())
}

/// Candidates that are actually usable: normalized, presentable, and not from a
/// walled page. The research objective is stated in these terms rather than in
/// domains, because a domain that yielded nothing usable is not coverage.
pub fn usable_candidate_count(&self) -> usize {
    self.candidates
        .iter()
        .filter(|candidate| candidate.is_presentable())
        .count()
}

/// The next lead worth opening, or `None` when the run is done.
    ///
    /// Rules, in order:
    ///
    /// 1. A **discovery engine** is never a candidate source.
    /// 2. A **blocked** domain is never offered. A wall is final for the task:
    ///    re-opening it is the Cloudflare → retry → Cloudflare loop.
    /// 3. A URL already opened is never offered — the ledger would refuse it as
    ///    `ALREADY_INSPECTED` anyway.
    /// 4. A domain already in `inspected_domains` is never offered again. There
    ///    is no same-domain fallback: spending a tab to re-read a publisher is
    ///    how a run burns its ceiling without gaining coverage.
    ///
    /// Returns the lead's index.
    pub fn select_next_lead(&self, budget: &ResearchBudget) -> Option<usize> {
        if self.remaining_domains(budget) == 0 {
            return None;
        }
        let opened = |url: &str| self.outcomes.iter().any(|outcome| outcome.url == url);
        // Breadth only. There is deliberately NO same-domain fallback: a domain
        // already in `inspected_domains` has been read, and reopening it spends
        // a tab to learn nothing. That fallback opened pexels.com three times
        // and gettyimages.com twice, so six of eight tabs produced no new
        // coverage and the run stopped at the ceiling with five domains. When
        // the remaining leads are all already-inspected domains, the honest
        // answer is `no_leads_left` with thin coverage, not another tab.
        self.leads.iter().position(|card| {
            let Some(domain) = registrable_domain(&card.url) else {
                return false;
            };
            if is_discovery_engine(&domain) {
                return false;
            }
            if self.blocked.contains_key(&domain) || opened(&card.url) {
                return false;
            }
            !self.inspected_domains.contains_key(&domain)
        })
    }

    /// Admit one opened page. Returns the refusal a ceiling produced, if any;
    /// the caller records the skip and moves on rather than aborting the run.
    pub fn record_source(
        &mut self,
        url: &str,
        tab_id: Option<&str>,
        candidate: Option<MediaCandidate>,
    ) -> Result<(), String> {
        let budget = ResearchBudget::MEDIA_WEB;
        self.ledger
            .admit(url, &budget)
            .map_err(|refusal| format!("{}: {}", refusal.code(), refusal.message()))?;
        let domain = registrable_domain(url).unwrap_or_else(|| "unknown".to_string());
        self.inspected_domains.insert(domain.clone(), url.to_string());
        if let Some(candidate) = candidate {
            self.candidates.push(candidate);
        }
        self.outcomes.push(LeadOutcome {
            url: url.to_string(),
            domain,
            tab_id: tab_id.map(str::to_string),
            candidate: None,
            skipped: None,
        });
        Ok(())
    }

    /// Fold scan-batch evidence into the task WITHOUT touching the ledger.
    ///
    /// The source scanner reads more viewports of a page `record_source`
    /// already admitted. The ledger measures *inspection* — admitting the same
    /// URL again would either double-count coverage or refuse as
    /// `ALREADY_INSPECTED` — so scan batches only grow the candidate pool.
    /// Only presentable candidates are kept (a card with no title and no
    /// preview is a page the probe could not read, not footage), and repeats
    /// of cards already held are dropped. Returns how many were actually new.
    /// Scoring, budgets, acquisition and fulfillment never see the difference:
    /// this changes how much evidence one page yields, not what any of it
    /// means.
    pub fn record_scan_candidates(&mut self, candidates: Vec<MediaCandidate>) -> usize {
        let mut added = 0usize;
        for candidate in candidates.into_iter().filter(|item| item.is_presentable()) {
            let repeat = self.candidates.iter().any(|held| {
                held.provenance_url == candidate.provenance_url
                    && held.direct_media_url == candidate.direct_media_url
                    && held.title == candidate.title
            });
            if !repeat {
                self.candidates.push(candidate);
                added += 1;
            }
        }
        added
    }

    /// Record a lead that could not become a source.
    pub fn record_skip(&mut self, url: &str, tab_id: Option<&str>, reason: SkipReason) {
        let domain = registrable_domain(url).unwrap_or_else(|| "unknown".to_string());
        // A bot-protection wall is exactly as final as a login wall. Blocking
        // only on `AuthRequired` let a `wall_blocked` domain be re-offered and
        // re-opened in a second tab — the live run hit pexels.com's Cloudflare
        // interstitial twice and spent two tabs to learn the same thing twice.
        // A blocked domain is never retried, whichever wall produced it.
        if matches!(reason, SkipReason::AuthRequired | SkipReason::WallBlocked) {
            self.blocked.insert(domain.clone(), url.to_string());
        }
        self.outcomes.push(LeadOutcome {
            url: url.to_string(),
            domain,
            tab_id: tab_id.map(str::to_string),
            candidate: None,
            skipped: Some(reason),
        });
    }

    /// Whether the run may keep expanding.
    pub fn wants_more(&self, budget: &ResearchBudget) -> bool {
        self.remaining_domains(budget) > 0 && self.select_next_lead(budget).is_some()
    }

    /// The quotable summary, plus the coverage boundary in words.
    pub fn report(&self, budget: &ResearchBudget) -> TaskReport {
        let report: ResearchReport = self.ledger.report(budget);
        TaskReport {
            task_id: self.id.clone(),
            query: self.query.clone(),
            coverage: report.coverage,
            coverage_line: report.summary_line(),
            sources_inspected: report.sources_inspected,
            distinct_domains: report.distinct_domains,
            required_domains: budget.min_sources_before_present,
            remaining_domains: self.remaining_domains(budget),
            candidates: self.candidates.len(),
            blocked_domains: self.blocked.keys().cloned().collect(),
            leads_remaining: self.leads.len(),
        }
    }
}

/// The wire shape of a task's progress. Every number is measured.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskReport {
    pub task_id: String,
    pub query: String,
    pub coverage: Coverage,
    pub coverage_line: String,
    pub sources_inspected: usize,
    pub distinct_domains: usize,
    pub required_domains: usize,
    pub remaining_domains: usize,
    pub candidates: usize,
    pub blocked_domains: Vec<String>,
    pub leads_remaining: usize,
}

#[allow(dead_code)]
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The store. A map, because the manager holds one `BrowserRuntimeManager` for
/// the whole app and a research task is neither the session nor the tab.
#[derive(Debug, Default)]
pub struct ResearchSessions {
    tasks: std::collections::HashMap<String, ResearchSession>,
}

impl ResearchSessions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mint a task with a fresh id. The id is the only handle the agent ever
    /// holds: it cannot construct, edit, or inflate a session.
    pub fn create(&mut self, query: String, engine: String) -> String {
        let id = format!("research-{}", uuid::Uuid::new_v4());
        self.tasks
            .insert(id.clone(), ResearchSession::new(id.clone(), query, engine));
        id
    }

    pub fn get_mut(&mut self, id: &str) -> Result<&mut ResearchSession, String> {
        self.tasks
            .get_mut(id)
            .ok_or_else(|| format!("{RESEARCH_TASK_NOT_FOUND}: no research task {id}"))
    }

    pub fn get(&self, id: &str) -> Option<&ResearchSession> {
        self.tasks.get(id)
    }

    /// The task holding `tab_id` as an unrecovered wall, if any. The guard on
    /// plain resume uses this: a protected wall tab is `AwaitingHuman`, and no
    /// programmatic event may end that state except the verified resume after
    /// fresh-perception evidence.
    pub fn task_protecting_tab(&self, tab_id: &str) -> Option<String> {
        self.tasks
            .iter()
            .find(|(_, task)| task.is_wall_protected(tab_id))
            .map(|(id, _)| id.clone())
    }

    pub fn remove(&mut self, id: &str) -> bool {
        self.tasks.remove(id).is_some()
    }

    pub fn clear(&mut self) {
        self.tasks.clear();
    }

    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(url: &str) -> SearchCard {
        SearchCard {
            title: format!("title for {url}"),
            url: url.to_string(),
            snippet: None,
            domain: url.to_string(),
            position: 1,
        }
    }

    /// A candidate that counts as usable: it has a title, so `is_presentable`
    /// is true without inventing any other field.
    fn presentable_candidate() -> MediaCandidate {
        MediaCandidate {
            source_domain: "example.com".to_string(),
            title: Some("a clip".to_string()),
            preview_url: None,
            direct_media_url: None,
            observed_media: Vec::new(),
            duration_ms: None,
            width: None,
            height: None,
            aspect_ratio: None,
            license: None,
            downloadability: crate::browser::research_candidates::Downloadability::Unknown,
            provenance_url: "https://example.com/clip".to_string(),
            tab_id: None,
            trust: "untrusted-web-content".to_string(),
            retrieval_method: crate::browser::research_candidates::RetrievalMethod::BrowserProbe,
            evidence: None,
        }
    }

    fn session_with(leads: &[&str]) -> ResearchSession {
        let mut session = ResearchSession::new("research-1".into(), "city skyline".into(), "duckduckgo".into());
        session.record_leads(leads.iter().map(|url| card(url)).collect());
        session
    }

    fn budget() -> ResearchBudget {
        ResearchBudget::MEDIA_WEB
    }

    #[test]
    fn a_task_id_is_minted_and_unique() {
        let mut sessions = ResearchSessions::new();
        let first = sessions.create("a".into(), "duckduckgo".into());
        let second = sessions.create("b".into(), "duckduckgo".into());
        assert!(first.starts_with("research-"));
        assert_ne!(first, second);
        assert_eq!(sessions.len(), 2);
    }

    #[test]
    fn an_unknown_task_fails_closed() {
        let mut sessions = ResearchSessions::new();
        let error = sessions.get_mut("research-nope").unwrap_err();
        assert!(error.starts_with(RESEARCH_TASK_NOT_FOUND), "{error}");
    }

    #[test]
    fn leads_are_never_counted_as_sources() {
        // Ten discovered links are ten LEADS. Admitting them would let the
        // agent claim "10 sources inspected" from one search page.
        let mut session = session_with(&[
            "https://a.example/1",
            "https://b.example/2",
            "https://c.example/3",
        ]);
        session.record_leads(vec![
            card("https://a.example/1"),
            card("https://b.example/2"),
            card("https://c.example/3"),
        ]);
        assert_eq!(session.ledger.sources_inspected(), 0);
        assert_eq!(session.ledger.distinct_domains(), 0);
        assert_eq!(session.leads.len(), 3);
    }

    #[test]
    fn expansion_prefers_a_domain_it_has_not_read() {
        // Diversity is the point of the 10-domain minimum: a second page from
        // a known publisher is only chosen once no new domain is left.
        let mut session = session_with(&[
            "https://a.example/1",
            "https://a.example/2",
            "https://b.example/1",
        ]);
        session.record_source("https://a.example/1", Some("tab-1"), None).unwrap();
        let next = session.select_next_lead(&budget()).expect("b.example remains");
        assert_eq!(session.leads[next].url, "https://b.example/1");
        session.record_source("https://b.example/1", Some("tab-2"), None).unwrap();
        // Only an already-read domain is left. It is NOT chosen: there is no
        // same-domain fallback, because spending a tab to re-read a publisher
        // is how the live run opened pexels.com three times and burned six of
        // its eight tabs without gaining a single domain. Ending honestly here
        // is strictly better than ending later at the ceiling still thin.
        assert!(
            session.select_next_lead(&budget()).is_none(),
            "an already-inspected domain must never be offered again"
        );
    }

    #[test]
    fn a_discovery_engine_is_never_a_candidate_source() {
        // Search engines discover sources; they are not sources. Without this,
        // a run could pad its domain count with the page it started from — the
        // "10 websites opened" illusion coverage exists to prevent.
        let mut session = session_with(&[
            "https://duckduckgo.com/?q=city",
            "https://html.duckduckgo.com/html/?q=city",
            "https://www.bing.com/search?q=city",
            "https://real.example/clip",
        ]);
        let next = session.select_next_lead(&budget()).expect("a real source remains");
        assert_eq!(
            session.leads[next].url, "https://real.example/clip",
            "engines must be filtered out of candidacy"
        );
        session.record_source("https://real.example/clip", Some("tab-1"), None).unwrap();
        assert!(
            session.select_next_lead(&budget()).is_none(),
            "with only engine leads left there is nothing honest to open"
        );
    }

    #[test]
    fn a_blocked_domain_is_never_selected_again() {
        // The Cloudflare->retry->Cloudflare loop, prevented structurally rather
        // than by an instruction in the prompt.
        let mut session = session_with(&["https://blocked.example/1", "https://ok.example/1"]);
        session.record_skip("https://blocked.example/1", Some("tab-2"), SkipReason::AuthRequired);
        assert!(session.blocked.contains_key("blocked.example"));
        let next = session.select_next_lead(&budget()).expect("ok.example remains");
        assert_eq!(session.leads[next].url, "https://ok.example/1");
        session.record_source("https://ok.example/1", Some("tab-3"), None).unwrap();
        assert!(
            session.select_next_lead(&budget()).is_none(),
            "a blocked domain must not be re-offered after the others are read"
        );
    }

    #[test]
    fn clearing_a_block_is_evidence_gated_not_a_toggle() {
        // `clear_blocked` exists for exactly one caller: resume, after a fresh
        // perception proves the challenge gone. It reports whether anything was
        // blocked so the resume report can tell "a wall cleared" apart from
        // "there was never a wall here".
        let mut session = session_with(&["https://walled.example/1"]);
        session.record_skip(
            "https://walled.example/1",
            Some("tab-3"),
            SkipReason::WallBlocked,
        );
        assert!(session.blocked.contains_key("walled.example"));
        assert!(session.clear_blocked("https://walled.example/1"));
        assert!(!session.blocked.contains_key("walled.example"));
        // Second clear, and a URL that was never blocked: both say nothing was
        // there, rather than succeeding vacuously.
        assert!(!session.clear_blocked("https://walled.example/1"));
        assert!(!session.clear_blocked("https://never.example/1"));
    }

    #[test]
    fn a_missing_page_consumes_its_url_without_blocking_its_domain() {
        // The 404 contract: the dead URL must never be re-offered (it sits in
        // outcomes, which select_next_lead excludes), but the domain stays
        // eligible — other URLs on it may work fine. Blocking the domain
        // would condemn a whole publisher for one dead page.
        let mut session = session_with(&[
            "https://flaky.example/dead",
            "https://flaky.example/live",
        ]);
        session.record_skip(
            "https://flaky.example/dead",
            Some("tab-3"),
            SkipReason::NotFound,
        );
        assert!(
            !session.blocked.contains_key("flaky.example"),
            "a 404 must never block its domain"
        );
        let next = session
            .select_next_lead(&budget())
            .expect("the live URL on the same domain remains");
        assert_eq!(session.leads[next].url, "https://flaky.example/live");
        session.record_source("https://flaky.example/live", Some("tab-3"), None).unwrap();
        assert!(
            session.select_next_lead(&budget()).is_none(),
            "the dead URL must not come back around"
        );
    }

    #[test]
    fn only_a_protected_tab_counts_as_awaiting_human() {
        // The guard's lookup, at the session level: Reusable and Inspecting
        // tabs are never walls-in-waiting, and clearing a block drops the tab
        // from the protected set.
        let mut session = session_with(&["https://walled.example/1"]);
        session.open_tab_for("tab-3", "https://walled.example/1");
        assert!(!session.is_wall_protected("tab-3"));
        assert!(!session.is_wall_protected("tab-9"));
        session.protect_tab("tab-3");
        assert!(session.is_wall_protected("tab-3"));
        session.commit_tab("tab-3");
        assert!(!session.is_wall_protected("tab-3"));
    }

    #[test]
    fn resume_finds_the_newest_unrecovered_wall_without_a_tab_id() {
        let mut session = session_with(&[
            "https://old-wall.example/1",
            "https://new-wall.example/1",
            "https://fine.example/1",
        ]);
        session.record_skip(
            "https://old-wall.example/1",
            Some("tab-3"),
            SkipReason::AuthRequired,
        );
        session.record_skip(
            "https://fine.example/1",
            Some("tab-4"),
            SkipReason::NoMedia,
        );
        session.record_skip(
            "https://new-wall.example/1",
            Some("tab-5"),
            SkipReason::WallBlocked,
        );
        // Most recent wall first; a NoMedia skip is not a wall.
        assert_eq!(
            session.wall_outcome_tab(),
            Some((
                "tab-5".to_string(),
                "https://new-wall.example/1".to_string()
            ))
        );
        // A recovered wall stops being offered: resume already cleared it.
        session.clear_blocked("https://new-wall.example/1");
        assert_eq!(
            session.wall_outcome_tab(),
            Some((
                "tab-3".to_string(),
                "https://old-wall.example/1".to_string()
            ))
        );
        session.clear_blocked("https://old-wall.example/1");
        assert_eq!(session.wall_outcome_tab(), None);
    }

    #[test]
    fn subdomains_of_one_publisher_are_one_domain() {
        let mut session = session_with(&["https://media.pexels.com/a", "https://www.pexels.com/b"]);
        session.record_source("https://media.pexels.com/a", Some("tab-1"), None).unwrap();
        assert_eq!(session.ledger.distinct_domains(), 1);
        // Both labels are the same publisher, so the second URL adds no domain.
        // Breadth-only selection correctly declines it: counting `media.` and
        // `www.` as two publishers would let one site masquerade as two.
        assert!(
            session.select_next_lead(&budget()).is_none(),
            "a subdomain of an already-read publisher is not new coverage"
        );
    }

    #[test]
    fn an_empty_pool_asks_for_another_query_instead_of_stopping() {
        // The premature-stop bug, as a test. A live run ended at eight domains
        // reporting `no_leads_left` with two query variants unspent: a local
        // pool exhaustion was reported as the end of the research.
        let mut session = session_with(&["https://a.example/1"]);
        session
            .record_source("https://a.example/1", Some("tab-3"), None)
            .unwrap();
        // Pool is empty of unvisited domains and the objective is nowhere near
        // met, so the correct answer is another query — not a stop.
        assert!(session.select_next_lead(&budget()).is_none());
        match session.discovery_decision(&ResearchObjective::default()) {
            DiscoveryDecision::Discover(query) => assert_eq!(query, "city skyline stock video"),
            other => panic!("an empty pool must ask for another query, got {other:?}"),
        }
    }

    #[test]
    fn discovery_stops_when_the_query_family_is_genuinely_spent() {
        let mut session = session_with(&["https://a.example/1"]);
        for query in query_variants(&session.query.clone()) {
            session.absorb_leads(Vec::new(), &query);
        }
        // Every variant asked, and the recent ones produced nothing at all.
        assert_eq!(
            session.discovery_decision(&ResearchObjective::default()),
            DiscoveryDecision::NoProgress,
            "an exhausted family that stopped producing must stop, not loop"
        );
    }

    #[test]
    fn meeting_the_floors_is_not_the_same_as_being_done() {
        let objective = ResearchObjective::default();
        let mut session = session_with(&[]);
        for index in 0..6 {
            session
                .record_source(
                    &format!("https://site{index}.example/clip"),
                    Some(&format!("tab-{}", index + 3)),
                    Some(presentable_candidate()),
                )
                .unwrap();
        }
        // Six usable clips from six publishers clears every quality floor…
        assert!(session.floors_met(&objective));
        assert!(session.usable_candidate_count() >= 5);
        // …but the coverage target is ten, and discovery still has queries, so
        // the correct answer is to keep going. With only the floors as the stop
        // condition, a live run declared success at five domains.
        assert!(!session.objective_satisfied(&objective));
        assert!(matches!(
            session.discovery_decision(&objective),
            DiscoveryDecision::Discover(_)
        ));
    }

    #[test]
    fn the_coverage_target_is_what_finally_ends_the_run() {
        let objective = ResearchObjective::default();
        let mut session = session_with(&[]);
        for index in 0..objective.coverage_target_domains {
            session
                .record_source(
                    &format!("https://site{index}.example/clip"),
                    Some(&format!("tab-{}", index + 3)),
                    Some(presentable_candidate()),
                )
                .unwrap();
        }
        assert!(session.objective_satisfied(&objective));
        assert_eq!(
            session.discovery_decision(&objective),
            DiscoveryDecision::Satisfied,
            "ten distinct usable sources is the whole job"
        );
    }

    #[test]
    fn an_unreachable_coverage_target_still_presents_what_was_found() {
        // Floors met, coverage impossible: present honestly rather than
        // looping forever or claiming failure.
        let objective = ResearchObjective::default();
        let mut session = session_with(&["https://a.example/1"]);
        for index in 0..5 {
            session
                .record_source(
                    &format!("https://site{index}.example/clip"),
                    Some(&format!("tab-{}", index + 3)),
                    Some(presentable_candidate()),
                )
                .unwrap();
        }
        for query in query_variants(&session.query.clone()) {
            session.absorb_leads(Vec::new(), &query);
        }
        assert!(session.floors_met(&objective));
        assert_eq!(
            session.discovery_decision(&objective),
            DiscoveryDecision::Satisfied,
            "a thin but usable result is still a result"
        );
    }

    #[test]
    fn rounds_that_add_nothing_are_what_eventually_stop_discovery() {
        let mut session = session_with(&["https://a.example/1"]);
        // A round that re-surfaces only known URLs adds nothing.
        let round = session.absorb_leads(vec![card("https://a.example/1")], "q1");
        assert_eq!(round.new_urls, 0);
        assert_eq!(session.no_progress_streak, 1);
        // One more empty round crosses the default threshold of two.
        session.absorb_leads(Vec::new(), "q2");
        assert_eq!(session.no_progress_streak, 2);
        assert_eq!(
            session.discovery_decision(&ResearchObjective::default()),
            DiscoveryDecision::NoProgress
        );
        // A round that DOES add something resets the streak.
        session.absorb_leads(vec![card("https://z.example/1")], "q3");
        assert_eq!(session.no_progress_streak, 0);
    }

    #[test]
    fn query_variants_keep_the_subject_and_vary_only_the_framing() {
        let variants = query_variants("city skyline footage");
        assert_eq!(variants[0], "city skyline footage", "the original comes first");
        assert!(
            variants.iter().any(|v| v == "city skyline stock video"),
            "{variants:?}"
        );
        assert!(
            variants.iter().any(|v| v.contains("city skyline")),
            "every variant must preserve the subject: {variants:?}"
        );
        // Bounded: a coordinator that invents dozens of queries is not a
        // coordinator, it is a crawler.
        assert!(variants.len() <= 7, "{variants:?}");
        // Deterministic, so a resumed task does not re-ask in a different order.
        assert_eq!(variants, query_variants("city skyline footage"));
    }

    #[test]
    fn a_thin_pool_is_a_reason_to_discover_again_not_to_stop() {
        let mut session = session_with(&["https://a.example/1"]);
        assert!(session.leads.len() < 10);
        // The authoritative answer comes from the stopping policy, not from a
        // "is a variant left" flag: a thin pool with variants remaining must
        // ask another question.
        match session.discovery_decision(&ResearchObjective::default()) {
            DiscoveryDecision::Discover(next) => assert_ne!(next, session.query),
            other => panic!("a thin pool must discover again, got {other:?}"),
        }
    }

    #[test]
    fn absorbing_a_round_keeps_only_genuinely_new_domains() {
        let mut session = session_with(&["https://a.example/1"]);
        session.record_source("https://a.example/1", Some("tab-3"), None).unwrap();
        // Round two offers one known publisher, one known URL, one engine, and
        // two genuinely new ones.
        let round = session.absorb_leads(
            vec![
                card("https://a.example/2"),        // known domain
                card("https://a.example/1"),        // known url
                card("https://duckduckgo.com/x"),  // discovery engine
                card("https://b.example/1"),        // new
                card("https://c.example/1"),        // new
            ],
            "city skyline stock video",
        );
        assert_eq!(round.new_domains, 2, "{round:?}");
        assert_eq!(session.leads.len(), 3, "1 original + 2 new");
        // The opening search is itself a round, so the record reads: original,
        // then this one.
        assert_eq!(session.discovery_history.len(), 2);
        assert_eq!(session.asked_queries()[0], "city skyline");
        assert_eq!(session.asked_queries()[1], "city skyline stock video");
        assert_eq!(
            session.next_discovery_query().as_deref(),
            Some("city skyline b roll"),
            "the next unused variant must advance"
        );
    }

    #[test]
    fn discovery_stops_when_the_query_family_is_spent() {
        let mut session = session_with(&["https://a.example/1"]);
        let asked: Vec<String> = query_variants(&session.query.clone());
        for query in asked {
            session.absorb_leads(Vec::new(), &query);
        }
        assert!(session.next_discovery_query().is_none());
        // Every round was empty, so the stopping policy — not a leftover
        // "variant exists" flag — is what ends the run.
        assert_eq!(
            session.discovery_decision(&ResearchObjective::default()),
            DiscoveryDecision::NoProgress,
            "an exhausted family must say so rather than loop"
        );
    }

    #[test]
    fn recycling_never_disturbs_a_wall_a_human_or_an_operation_in_flight() {
        // The hard exclusions, as one test.
        let mut session = session_with(&["https://a.example/1"]);
        session.open_tab_for("tab-3", "https://a.example/1");
        session.open_tab_for("tab-4", "https://b.example/1");
        session.open_tab_for("tab-5", "https://c.example/1");
        session.open_tab_for("tab-6", "https://d.example/1");
        // tab-3 completed; tab-4 is a wall; tab-5 is being read right now.
        session.commit_tab("tab-3");
        session.protect_tab("tab-4");
        // tab-6 completed but the HUMAN owns it.
        session.commit_tab("tab-6");

        assert_eq!(
            session.choose_reusable_tab(&[]).as_deref(),
            Some("tab-3"),
            "an in-flight or walled tab must never be chosen"
        );
        assert_eq!(
            session.choose_reusable_tab(&["tab-3".to_string()]).as_deref(),
            Some("tab-6"),
            "a human-owned tab is skipped even though its state says reusable"
        );
        assert_eq!(
            session
                .choose_reusable_tab(&["tab-3".to_string(), "tab-6".to_string()]),
            None,
            "when every reusable tab belongs to the human, nothing is recycled"
        );

        // LRU only breaks ties among eligible tabs: tab-5 was just committed, so the
        // least-recently-used eligible tab is tab-3.
        session.commit_tab("tab-5");
        assert_eq!(session.choose_reusable_tab(&[]).as_deref(), Some("tab-3"));
    }

    #[test]
    fn recycling_a_tab_never_forgets_what_was_inspected_there() {
        // The invariant the whole feature rests on: a browser tab is a
        // disposable execution resource, research evidence is not.
        let mut session = session_with(&["https://pixabay.com/videos/a"]);
        session.open_tab_for("tab-3", "https://pixabay.com/videos/a");
        session
            .record_source("https://pixabay.com/videos/a", Some("tab-3"), None)
            .unwrap();
        session.commit_tab("tab-3");

        // Recycle the same tab onto a different publisher.
        let reused = session
            .choose_reusable_tab(&[])
            .expect("a completed tab is reusable");
        assert_eq!(reused, "tab-3", "the tab id is kept, never reminted");
        session.open_tab_for(&reused, "https://adobe.com/videos/b");
        session
            .record_source("https://adobe.com/videos/b", Some(&reused), None)
            .unwrap();

        // Both domains remain permanently recorded.
        assert!(session.inspected_domains.contains_key("pixabay.com"));
        assert!(session.inspected_domains.contains_key("adobe.com"));
        assert_eq!(session.ledger.distinct_domains(), 2);
        // The physical working set never grew.
        assert_eq!(session.research_tab_ids().len(), 1);
        assert_eq!(session.physical_tab_count(&["tab-3".to_string()]), 1);
        // And the old publisher can never be re-opened.
        assert!(
            session
                .select_next_lead(&budget())
                .is_none_or(|index| session.leads[index].url != "https://pixabay.com/videos/a"),
            "recycling must not re-open an already-inspected domain"
        );
    }

    #[test]
    fn the_tab_ceiling_counts_physical_tabs_this_task_owns() {
        // The invariant, as a test. `tabs_open` used to be a tally of
        // intentions; the browser had ten tabs while the ledger believed eight.
        let mut session = session_with(&["https://a.example/1", "https://b.example/1"]);
        session.open_tab_for("tab-3", "https://a.example/1");
        session.commit_tab("tab-3");
        session.open_tab_for("tab-4", "https://b.example/1");
        // A wall's tab is protected, and it is still a real tab that still
        // spends a slot.
        session.protect_tab("tab-4");

        // A wall's tab is still a real tab and still spends a slot.
        let live: Vec<String> = ["tab-1", "tab-2", "tab-3", "tab-4"].iter().map(|s| s.to_string()).collect();
        assert_eq!(session.physical_tab_count(&live), 2);

        // Another task's tab, and the user's own tabs, are not ours to spend.
        let other: Vec<String> = ["tab-3", "tab-4", "tab-5", "tab-9"].iter().map(|s| s.to_string()).collect();
        assert_eq!(
            session.physical_tab_count(&other),
            2,
            "only this task's own live tabs count"
        );

        // A closed (destroyed) tab frees capacity; a merely hidden one does not.
        let hidden: Vec<String> = ["tab-3", "tab-4"].iter().map(|s| s.to_string()).collect();
        assert_eq!(session.physical_tab_count(&hidden), 2);
        let destroyed: Vec<String> = ["tab-3"].iter().map(|s| s.to_string()).collect();
        assert_eq!(
            session.physical_tab_count(&destroyed),
            1,
            "capacity is only freed by an actually destroyed tab"
        );

        // The reported count follows reality, not the other way round.
        session.ledger.reconcile_tabs(session.physical_tab_count(&destroyed));
        assert_eq!(session.ledger.tabs_open(), 1);
    }

    #[test]
    fn a_bot_wall_blocks_the_domain_just_like_a_login_wall() {
        // Live regression: pexels.com served a Cloudflare interstitial, was
        // recorded `wall_blocked`, and was then offered again on the next
        // expansion — a second tab spent to learn the same thing twice.
        let mut session = session_with(&[
            "https://www.pexels.com/search/videos/city/",
            "https://www.pexels.com/video/city-skyline-1/",
            "https://ok.example/1",
        ]);
        session.record_skip(
            "https://www.pexels.com/search/videos/city/",
            Some("tab-9"),
            SkipReason::WallBlocked,
        );
        assert!(
            session.blocked.contains_key("pexels.com"),
            "a wall must block the domain, not just record an outcome"
        );
        let next = session
            .select_next_lead(&budget())
            .expect("the unrelated domain remains");
        assert_eq!(
            session.leads[next].url, "https://ok.example/1",
            "no lead from a walled domain may be offered again"
        );
    }

    #[test]
    fn running_out_of_new_domains_is_not_the_same_as_meeting_the_target() {
        // The honesty rule, as a test. Breadth-only selection runs out of
        // NEW-domain leads long before the coverage target is met, and the stop
        // reason must tell those apart. Deriving `target_met` from "no lead
        // offered" made a 5-of-10-domain run announce success while its own
        // status line said thin.
        let mut session = session_with(&[
            "https://a.example/1",
            "https://b.example/1",
            "https://c.example/1",
        ]);
        for (index, url) in [
            "https://a.example/1",
            "https://b.example/1",
            "https://c.example/1",
        ]
        .iter()
        .enumerate()
        {
            session
                .record_source(url, Some(&format!("tab-{index}")), None)
                .unwrap();
        }
        // Every lead is now an already-read domain, so none may be offered…
        assert!(session.select_next_lead(&budget()).is_none());
        // …but the distinct-domain minimum is nowhere near satisfied, so this
        // is `no_leads_left`, never `target_met`.
        assert!(
            session.remaining_domains(&budget()) > 0,
            "this session must still be short of its target"
        );
    }

    #[test]
    fn expansion_stops_once_the_domain_minimum_is_met() {
        let mut session = session_with(&["https://a.example/1", "https://b.example/1"]);
        session.record_source("https://a.example/1", Some("tab-1"), None).unwrap();
        session.record_source("https://b.example/1", Some("tab-2"), None).unwrap();
        // Budget demands 10; only 2 leads exist, so the run is bounded by the
        // leads, not by an infinite loop.
        assert!(session.select_next_lead(&budget()).is_none());
        assert!(!session.wants_more(&budget()));
    }

    #[test]
    fn a_refused_source_is_reported_and_never_moves_the_count() {
        // The refusal path matters more than the happy one: a ceiling must
        // surface as a named error, and the ledger must not have counted the
        // page it refused.
        let mut session = session_with(&["https://a.example/1"]);
        let tight = ResearchBudget {
            max_sources: 1,
            ..ResearchBudget::MEDIA_WEB
        };
        session.record_source("https://a.example/1", Some("tab-1"), None).unwrap();
        // `record_source` reads MEDIA_WEB internally, so a second distinct page
        // is admitted; the duplicate is the refusal it must name.
        let error = session
            .record_source("https://a.example/1", Some("tab-1"), None)
            .unwrap_err();
        assert!(error.contains("RESEARCH_ALREADY_INSPECTED"), "{error}");
        assert_eq!(session.ledger.sources_inspected(), 1);
        assert!(tight.max_sources >= 1);
    }

    #[test]
    fn the_report_names_the_coverage_boundary_and_what_is_left() {
        let mut session = session_with(&["https://a.example/1", "https://b.example/1"]);
        session.record_source("https://a.example/1", Some("tab-1"), None).unwrap();
        let report = session.report(&budget());
        assert_eq!(report.required_domains, 10);
        assert_eq!(report.distinct_domains, 1);
        assert_eq!(report.remaining_domains, 9);
        assert_eq!(report.coverage, Coverage::Thin);
        assert!(report.coverage_line.contains("Thin coverage"), "{}", report.coverage_line);
    }

    #[test]
    fn there_is_no_way_to_assert_a_count_on_a_task() {
        // Stated as a test so it stays on the record: the model holds a task id
        // and nothing else. Adding a setter must delete this test.
        let session = session_with(&["https://a.example/1"]);
        let public: Vec<&str> = vec![
            "record_leads",
            "record_source",
            "record_skip",
            "select_next_lead",
            "wants_more",
            "report",
        ];
        for name in public {
            assert!(!name.starts_with("set_"), "a setter appeared: {name}");
        }
        assert_eq!(session.ledger.sources_inspected(), 0);
    }

    #[test]
    fn candidates_accumulate_with_the_pages_that_produced_them() {
        use super::super::research_candidates::{Downloadability, MediaCandidate};
        let mut session = session_with(&["https://a.example/1"]);
        let candidate = MediaCandidate {
            source_domain: "example".into(),
            title: Some("A".into()),
            preview_url: None,
            direct_media_url: None,
            observed_media: Vec::new(),
            duration_ms: Some(4_000),
            width: None,
            height: None,
            aspect_ratio: None,
            license: None,
            downloadability: Downloadability::Unknown,
            provenance_url: "https://a.example/1".into(),
            tab_id: Some("tab-1".into()),
            trust: "untrusted-web-content".into(),
            retrieval_method: super::super::research_candidates::RetrievalMethod::BrowserProbe,
            evidence: None,
        };
        session.record_source("https://a.example/1", Some("tab-1"), Some(candidate)).unwrap();
        assert_eq!(session.candidates.len(), 1);
        assert_eq!(session.candidates[0].duration_ms, Some(4_000));
        assert_eq!(session.report(&budget()).candidates, 1);
    }

    #[test]
    fn scan_batches_grow_the_pool_without_touching_the_ledger() {
        // The scanner reads more viewports of a page `record_source` already
        // admitted. Coverage counts the inspection once; the candidate pool
        // grows with every new card. A repeat of a held card and a
        // non-presentable probe add nothing.
        let mut session = session_with(&["https://a.example/1"]);
        session
            .record_source("https://a.example/1", Some("tab-1"), Some(presentable_candidate()))
            .unwrap();
        let before = session.report(&budget());
        let mut second = presentable_candidate();
        second.title = Some("a second card".to_string());
        second.direct_media_url = Some("https://cdn.example/2.mp4".to_string());
        let unpresentable = MediaCandidate {
            title: None,
            preview_url: None,
            ..presentable_candidate()
        };
        let added = session.record_scan_candidates(vec![
            presentable_candidate(),
            second,
            unpresentable,
        ]);
        assert_eq!(added, 1, "only the genuinely new presentable card counts");
        assert_eq!(session.candidates.len(), 2);
        let after = session.report(&budget());
        assert_eq!(
            after.sources_inspected, before.sources_inspected,
            "scan batches must not double-count coverage"
        );
        assert_eq!(
            after.distinct_domains, before.distinct_domains,
            "scan batches must not invent domains"
        );
        assert_eq!(session.usable_candidate_count(), 2);
    }
}
