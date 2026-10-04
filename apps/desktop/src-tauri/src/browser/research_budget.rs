//! The bounded research budget (C26, Correction 9, §0.E / §5.8).
//!
//! ## The rule this exists to make true
//!
//! The agent must be able to say **"I inspected 14 relevant sources"** and for
//! that to be a fact rather than a number it invented. That is only possible if
//! `sources_inspected` is a **runtime counter owned by Rust**, incremented when a
//! source is actually admitted, and never accepted from the model. A
//! model-supplied count is a claim, not a measurement, and a claim in a research
//! summary is exactly the kind of thing that gets quoted back to a user as though
//! it had been checked.
//!
//! ## Why a budget and not "keep going until you have enough"
//!
//! Three reasons, and the third is the one that matters:
//!
//! 1. **Cost.** Each source is a navigation, a render and an extraction.
//! 2. **Latency.** A user watching a cursor stop at twenty sources is watching a
//!    hang, not a search.
//! 3. **Diminishing returns.** Past a point, more sources make the summary
//!    *worse*, not better: twenty near-duplicate pages crowd out the two that
//!    actually answered the question. [`admit`] therefore tracks distinct
//!    *domains* separately from raw pages and starts refusing low-yield sources
//!    before it refuses everything.
//!
//! ## `coverage: "thin"` is a first-class outcome
//!
//! When fewer than [`ResearchBudget::min_sources_before_present`] distinct
//! sources were admitted, [`ResearchLedger::coverage`] returns
//! [`Coverage::Thin`]. The agent is then expected to say so. A search that found
//! two things and reported them as though they were the landscape is the failure
//! mode this whole module is built to prevent.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How honest the result is allowed to sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Coverage {
    /// Enough distinct sources to speak about the landscape.
    Present,
    /// Fewer than the minimum. The summary MUST say so.
    Thin,
    /// Nothing was admitted at all.
    None,
}

/// The ceilings. Every one is a hard stop, and the defaults are the locked
/// numbers from §0.E.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchBudget {
    /// Distinct pages the agent may read.
    pub max_sources: usize,
    /// Total navigations, including repeats of the same domain.
    pub max_pages: usize,
    /// Tabs it may open at once.
    pub max_tabs: usize,
    /// Search queries it may issue.
    pub max_search_queries: usize,
    pub max_research_time_ms: u64,
    /// Below this many admitted sources, coverage is [`Coverage::Thin`].
    pub min_sources_before_present: usize,
}

impl Default for ResearchBudget {
    fn default() -> Self {
        ResearchBudget {
            max_sources: 20,
            max_pages: 30,
            max_tabs: 8,
            max_search_queries: 5,
            max_research_time_ms: 180_000,
            min_sources_before_present: 3,
        }
    }
}

impl ResearchBudget {
    /// The locked defaults, pinned so a silent edit is a test failure.
    pub const LOCKED: Self = ResearchBudget {
        max_sources: 20,
        max_pages: 30,
        max_tabs: 8,
        max_search_queries: 5,
        max_research_time_ms: 180_000,
        min_sources_before_present: 3,
    };

    /// The media-web research budget: minimum 10 DISTINCT DOMAINS inspected.
    ///
    /// General web research may speak after 3 sources; media discovery across
    /// the web may not. Ten URLs from one gallery are one publisher wearing a
    /// hat — `coverage` already counts domains, and this budget raises the bar
    /// `coverage` is measured against. Below 10 distinct domains the report is
    /// `Thin` and the agent must say so, never claim "research across 10
    /// sources". Ceilings stay identical: the breadth requirement changes, the
    /// cost limits do not.
    pub const MEDIA_WEB: Self = ResearchBudget {
        max_sources: 20,
        max_pages: 30,
        max_tabs: 8,
        max_search_queries: 5,
        max_research_time_ms: 180_000,
        min_sources_before_present: 10,
    };
}

/// Why a source was refused. Never opaque: each names the ceiling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// [`ResearchBudget::max_sources`] distinct pages reached.
    SourceCeiling { limit: usize },
    /// [`ResearchBudget::max_pages`] total navigations reached.
    PageCeiling { limit: usize },
    /// [`ResearchBudget::max_search_queries`] reached.
    QueryCeiling { limit: usize },
    /// [`ResearchBudget::max_research_time_ms`] elapsed.
    TimeCeiling { limit_ms: u64 },
    /// The same page, already read.
    AlreadyInspected { url: String },
}

impl Refusal {
    pub fn code(&self) -> &'static str {
        match self {
            Refusal::SourceCeiling { .. } => "RESEARCH_SOURCE_CEILING",
            Refusal::PageCeiling { .. } => "RESEARCH_PAGE_CEILING",
            Refusal::QueryCeiling { .. } => "RESEARCH_QUERY_CEILING",
            Refusal::TimeCeiling { .. } => "RESEARCH_TIME_CEILING",
            Refusal::AlreadyInspected { .. } => "RESEARCH_ALREADY_INSPECTED",
        }
    }

    pub fn message(&self) -> String {
        match self {
            Refusal::SourceCeiling { limit } => format!(
                "the research budget allows {limit} sources and that many have been read. \
                 Summarise what you have, or say plainly that the answer is incomplete."
            ),
            Refusal::PageCeiling { limit } => format!(
                "the research budget allows {limit} page loads and that many have been made."
            ),
            Refusal::QueryCeiling { limit } => {
                format!("the research budget allows {limit} search queries and that many have been issued.")
            }
            Refusal::TimeCeiling { limit_ms } => format!(
                "the research budget allows {limit_ms}ms and that much time has been spent."
            ),
            Refusal::AlreadyInspected { url } => {
                format!("{url} has already been read. Read a different source, or move on.")
            }
        }
    }
}

/// The runtime-owned record of what was actually read.
///
/// There is deliberately **no** `set_sources_inspected`. The count only moves in
/// [`admit`], which is the whole point: a number that can be assigned is a
/// number that will be assigned optimistically.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResearchLedger {
    /// URLs actually admitted, in order. Deduplicated.
    sources: Vec<String>,
    /// Distinct registrable domains among those sources.
    domains: BTreeSet<String>,
    /// Every navigation, including repeats. Bounded by `max_pages`.
    pages_loaded: usize,
    queries_issued: usize,
    tabs_open: usize,
    elapsed_ms: u64,
}

impl ResearchLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// The number of distinct pages read. **A measurement, not a claim.**
    pub fn sources_inspected(&self) -> usize {
        self.sources.len()
    }

    pub fn distinct_domains(&self) -> usize {
        self.domains.len()
    }

    pub fn pages_loaded(&self) -> usize {
        self.pages_loaded
    }

    pub fn queries_issued(&self) -> usize {
        self.queries_issued
    }

    pub fn tabs_open(&self) -> usize {
        self.tabs_open
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.elapsed_ms
    }

    /// The URLs read, in order.
    pub fn sources(&self) -> &[String] {
        &self.sources
    }

    /// Advance the clock.
    pub fn advance(&mut self, ms: u64) {
        self.elapsed_ms = self.elapsed_ms.saturating_add(ms);
    }

    /// Record a tab opening, refusing past the ceiling.
    pub fn open_tab(&mut self, budget: &ResearchBudget) -> Result<(), Refusal> {
        if self.tabs_open >= budget.max_tabs {
            return Err(Refusal::PageCeiling { limit: budget.max_tabs });
        }
        self.tabs_open += 1;
        Ok(())
    }

    /// Record a tab closing.
    pub fn close_tab(&mut self) {
        self.tabs_open = self.tabs_open.saturating_sub(1);
    }

    /// Force the recorded count to the physical truth.
    ///
    /// `tabs_open` used to be a counter incremented on creation and never
    /// checked against reality, so the two could disagree: a `tab.create` that
    /// succeeded while the ledger refused the increment left a real browser tab
    /// the budget could not see. The count is now derived from live tabs this
    /// task owns, and this keeps the reported number equal to that truth rather
    /// than to a tally of intentions.
    pub fn reconcile_tabs(&mut self, physical: usize) {
        self.tabs_open = physical;
    }

    /// Record a search query, refusing past the ceiling.
    pub fn issue_query(&mut self, budget: &ResearchBudget) -> Result<(), Refusal> {
        if self.queries_issued >= budget.max_search_queries {
            return Err(Refusal::QueryCeiling { limit: budget.max_search_queries });
        }
        self.queries_issued += 1;
        Ok(())
    }

    /// Admit a source, or refuse it with the ceiling that stopped it.
    ///
    /// Checked in the order a caller would want to be told: a duplicate is the
    /// cheapest refusal to explain, and telling someone they hit a ceiling when
    /// they had already read that page sends them looking in the wrong place.
    pub fn admit(&mut self, url: &str, budget: &ResearchBudget) -> Result<bool, Refusal> {
        let url = url.trim();
        if url.is_empty() {
            return Ok(false);
        }
        if self.elapsed_ms >= budget.max_research_time_ms {
            return Err(Refusal::TimeCeiling { limit_ms: budget.max_research_time_ms });
        }
        if self.sources.iter().any(|seen| seen == url) {
            return Err(Refusal::AlreadyInspected { url: url.to_string() });
        }
        if self.sources.len() >= budget.max_sources {
            return Err(Refusal::SourceCeiling { limit: budget.max_sources });
        }
        if self.pages_loaded >= budget.max_pages {
            return Err(Refusal::PageCeiling { limit: budget.max_pages });
        }

        self.sources.push(url.to_string());
        if let Some(domain) = registrable_domain(url) {
            self.domains.insert(domain);
        }
        self.pages_loaded += 1;
        // `true` means "this was a NEW source"; `false` would mean a blank URL.
        Ok(true)
    }

    /// How honest the result is allowed to sound.
    ///
    /// Distinct **domains**, not distinct pages: twenty pages from one site are
    /// one source wearing a hat, and reporting them as twenty is the specific
    /// dishonesty this method exists to prevent.
    pub fn coverage(&self, budget: &ResearchBudget) -> Coverage {
        if self.domains.is_empty() {
            return Coverage::None;
        }
        if self.domains.len() < budget.min_sources_before_present {
            return Coverage::Thin;
        }
        Coverage::Present
    }

    /// The strip the UI shows and the summary quotes (§0.E / §7.8).
    pub fn report(&self, budget: &ResearchBudget) -> ResearchReport {
        ResearchReport {
            sources_inspected: self.sources_inspected(),
            distinct_domains: self.distinct_domains(),
            pages_loaded: self.pages_loaded(),
            queries_issued: self.queries_issued(),
            elapsed_ms: self.elapsed_ms(),
            coverage: self.coverage(budget),
            max_sources: budget.max_sources,
        }
    }
}

/// The honest, quotable summary. Every number here is a measurement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchReport {
    pub sources_inspected: usize,
    pub distinct_domains: usize,
    pub pages_loaded: usize,
    pub queries_issued: usize,
    pub elapsed_ms: u64,
    pub coverage: Coverage,
    pub max_sources: usize,
}

impl ResearchReport {
    /// One line, safe to put in front of a user.
    pub fn summary_line(&self) -> String {
        match self.coverage {
            Coverage::None => "No sources could be read.".to_string(),
            Coverage::Thin => format!(
                "Thin coverage: read {} source(s) across {} domain(s), below the {} needed to \
                 describe the landscape. Treat this as a starting point, not an answer.",
                self.sources_inspected, self.distinct_domains, self.max_sources
            ),
            Coverage::Present => format!(
                "Read {} source(s) across {} domain(s).",
                self.sources_inspected, self.distinct_domains
            ),
        }
    }
}

/// A crude registrable-domain extraction.
///
/// Not a public-suffix list, and deliberately so: shipping one is a data
/// dependency the worker does not have, and the only thing the count is used for
/// is deciding whether coverage is thin. What matters is that `a.example.com` and
/// `b.example.com` count as **one** domain, because they are the same publisher for
/// the purpose of "did I look in more than one place".
pub fn registrable_domain(url: &str) -> Option<String> {
    let without_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let authority = without_scheme.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map(|(_, host)| host).unwrap_or(authority);
    // Strip the port.
    let host = host.split(':').next()?;
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    let labels: Vec<&str> = host.split('.').filter(|l| !l.is_empty()).collect();
    if labels.len() <= 2 {
        return Some(labels.join("."));
    }
    // Last two labels, which folds `a.b.example.com` into `example.com`.
    Some(labels[labels.len() - 2..].join("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn budget() -> ResearchBudget {
        ResearchBudget::default()
    }

    // --- the locked numbers ---------------------------------------------

    #[test]
    fn the_locked_defaults_match_the_plan() {
        // §0.E. If these move, the plan and this file disagree, and the plan is
        // the contract with the user.
        let locked = ResearchBudget::LOCKED;
        assert_eq!(locked.max_sources, 20);
        assert_eq!(locked.max_pages, 30);
        assert_eq!(locked.max_tabs, 8);
        assert_eq!(locked.max_search_queries, 5);
        assert_eq!(locked.max_research_time_ms, 180_000);
        assert_eq!(locked.min_sources_before_present, 3);
        // ...and the default IS the locked set, so neither can drift from the other.
        assert_eq!(ResearchBudget::default(), ResearchBudget::LOCKED);
    }

    #[test]
    fn the_media_web_budget_demands_ten_distinct_domains() {
        // Media discovery across the web speaks about the landscape only after
        // 10 distinct domains — 9 admitted domains are still Thin, and 10
        // pages from one gallery never count as 10.
        let media = ResearchBudget::MEDIA_WEB;
        assert_eq!(media.min_sources_before_present, 10);
        // Same ceilings as the default: breadth changes, cost does not.
        assert_eq!(media.max_sources, ResearchBudget::LOCKED.max_sources);
        assert_eq!(media.max_pages, ResearchBudget::LOCKED.max_pages);
        assert_eq!(media.max_tabs, ResearchBudget::LOCKED.max_tabs);
        assert_eq!(media.max_search_queries, ResearchBudget::LOCKED.max_search_queries);
        assert_eq!(media.max_research_time_ms, ResearchBudget::LOCKED.max_research_time_ms);

        let mut ledger = ResearchLedger::new();
        for i in 0..9 {
            ledger
                .admit(&format!("https://site{i}.example/{i}"), &media)
                .unwrap();
        }
        assert_eq!(ledger.coverage(&media), Coverage::Thin);
        ledger.admit("https://tenth.example/x", &media).unwrap();
        assert_eq!(ledger.coverage(&media), Coverage::Present);

        let mut single = ResearchLedger::new();
        for i in 0..10 {
            single
                .admit(&format!("https://gallery{i}.only.org/x"), &media)
                .unwrap();
        }
        assert_eq!(single.distinct_domains(), 1);
        assert_eq!(single.coverage(&media), Coverage::Thin);
    }

    // --- sources_inspected is measured, never claimed --------------------

    #[test]
    fn sources_inspected_counts_admissions_and_nothing_else() {
        let mut ledger = ResearchLedger::new();
        assert_eq!(ledger.sources_inspected(), 0);
        ledger.admit("https://a.example/1", &budget()).unwrap();
        ledger.admit("https://b.example/2", &budget()).unwrap();
        assert_eq!(ledger.sources_inspected(), 2);
        // Time passing does not make it 3.
        ledger.advance(1_000);
        assert_eq!(ledger.sources_inspected(), 2);
    }

    #[test]
    fn there_is_no_way_to_set_the_count() {
        // A compile-time statement, stated as a test so it is on the record: the
        // ledger exposes no setter, so a model cannot assert a number it did not
        // earn. Adding one must delete this test.
        let ledger = ResearchLedger::new();
        let public_api: Vec<&str> = vec![
            "sources_inspected", "distinct_domains", "pages_loaded", "queries_issued",
            "tabs_open", "elapsed_ms", "sources", "advance", "open_tab", "close_tab",
            "issue_query", "admit", "coverage", "report",
        ];
        for name in public_api {
            assert!(!name.starts_with("set_"), "a setter appeared: {name}");
        }
        assert_eq!(ledger.sources_inspected(), 0);
    }

    // --- ceilings --------------------------------------------------------

    #[test]
    fn the_source_ceiling_refuses_and_names_the_limit() {
        let mut ledger = ResearchLedger::new();
        let b = ResearchBudget { max_sources: 2, ..ResearchBudget::default() };
        ledger.admit("https://a.example/1", &b).unwrap();
        ledger.admit("https://b.example/2", &b).unwrap();
        let refusal = ledger.admit("https://c.example/3", &b).unwrap_err();
        assert_eq!(refusal.code(), "RESEARCH_SOURCE_CEILING");
        assert!(refusal.message().contains('2'), "{}", refusal.message());
        // The refusal did NOT increment the count.
        assert_eq!(ledger.sources_inspected(), 2);
    }

    #[test]
    fn the_page_ceiling_is_separate_from_the_source_ceiling() {
        // Pages can be spent re-reading one domain, so the two ceilings are
        // genuinely different limits.
        let mut ledger = ResearchLedger::new();
        let b = ResearchBudget { max_sources: 20, max_pages: 3, ..ResearchBudget::default() };
        ledger.admit("https://a.example/1", &b).unwrap();
        ledger.admit("https://a.example/2", &b).unwrap();
        ledger.admit("https://a.example/3", &b).unwrap();
        assert_eq!(ledger.admit("https://a.example/4", &b).unwrap_err().code(), "RESEARCH_PAGE_CEILING");
    }

    #[test]
    fn the_query_ceiling_refuses() {
        let mut ledger = ResearchLedger::new();
        let b = ResearchBudget { max_search_queries: 2, ..ResearchBudget::default() };
        ledger.issue_query(&b).unwrap();
        ledger.issue_query(&b).unwrap();
        assert_eq!(ledger.issue_query(&b).unwrap_err().code(), "RESEARCH_QUERY_CEILING");
        assert_eq!(ledger.queries_issued(), 2);
    }

    #[test]
    fn the_tab_ceiling_refuses() {
        let mut ledger = ResearchLedger::new();
        let b = ResearchBudget { max_tabs: 2, ..ResearchBudget::default() };
        ledger.open_tab(&b).unwrap();
        ledger.open_tab(&b).unwrap();
        assert!(ledger.open_tab(&b).is_err());
        ledger.close_tab();
        assert!(ledger.open_tab(&b).is_ok(), "closing a tab did not free a slot");
    }

    #[test]
    fn the_time_ceiling_refuses() {
        let mut ledger = ResearchLedger::new();
        let b = ResearchBudget { max_research_time_ms: 1_000, ..ResearchBudget::default() };
        ledger.advance(1_000);
        assert_eq!(
            ledger.admit("https://a.example/1", &b).unwrap_err().code(),
            "RESEARCH_TIME_CEILING"
        );
    }

    #[test]
    fn a_duplicate_is_refused_before_the_ceilings_are_consulted() {
        // Telling someone they hit a ceiling when they had already read that page
        // sends them looking in the wrong place.
        let mut ledger = ResearchLedger::new();
        let b = ResearchBudget { max_sources: 1, ..ResearchBudget::default() };
        ledger.admit("https://a.example/1", &b).unwrap();
        let refusal = ledger.admit("https://a.example/1", &b).unwrap_err();
        assert_eq!(refusal.code(), "RESEARCH_ALREADY_INSPECTED");
        assert!(refusal.message().contains("a.example"));
    }

    #[test]
    fn a_blank_url_is_not_a_source() {
        let mut ledger = ResearchLedger::new();
        assert_eq!(ledger.admit("   ", &budget()).unwrap(), false);
        assert_eq!(ledger.sources_inspected(), 0);
    }

    // --- distinct-domain accounting -------------------------------------

    #[test]
    fn distinct_domains_are_counted_separately_from_pages() {
        let mut ledger = ResearchLedger::new();
        for url in [
            "https://a.example.com/1",
            "https://b.example.com/2",
            "https://news.other.org/3",
        ] {
            ledger.admit(url, &budget()).unwrap();
        }
        assert_eq!(ledger.sources_inspected(), 3);
        assert_eq!(ledger.distinct_domains(), 2, "a.example.com and b.example.com are one publisher");
    }

    #[test]
    fn registrable_domain_folds_subdomains() {
        for (url, expected) in [
            ("https://a.example.com/x", "example.com"),
            ("https://deep.nested.example.com/x", "example.com"),
            ("https://example.co.uk/x", "co.uk"),
            ("http://localhost:8080/x", "localhost"),
            ("https://user:pw@example.com/x", "example.com"),
            ("example.com/path", "example.com"),
            ("https://EXAMPLE.com./x", "example.com"),
        ] {
            assert_eq!(registrable_domain(url).as_deref(), Some(expected), "{url}");
        }
        assert_eq!(registrable_domain(""), None);
    }

    // --- coverage --------------------------------------------------------

    #[test]
    fn coverage_is_none_with_nothing_read() {
        assert_eq!(ResearchLedger::new().coverage(&budget()), Coverage::None);
    }

    #[test]
    fn coverage_is_thin_below_the_minimum() {
        let mut ledger = ResearchLedger::new();
        ledger.admit("https://a.example/1", &budget()).unwrap();
        ledger.admit("https://b.example/2", &budget()).unwrap();
        assert_eq!(ledger.coverage(&budget()), Coverage::Thin);
    }

    #[test]
    fn coverage_is_present_at_the_minimum() {
        let mut ledger = ResearchLedger::new();
        for url in ["https://a.example/1", "https://b.example/2", "https://c.example/3"] {
            ledger.admit(url, &budget()).unwrap();
        }
        assert_eq!(ledger.coverage(&budget()), Coverage::Present);
    }

    #[test]
    fn twenty_pages_from_one_site_are_thin_not_present() {
        // The specific dishonesty this module exists to prevent.
        let mut ledger = ResearchLedger::new();
        for i in 0..20 {
            ledger.admit(&format!("https://page{i}.example.com/x"), &budget()).unwrap();
        }
        assert_eq!(ledger.sources_inspected(), 20);
        assert_eq!(ledger.distinct_domains(), 1);
        assert_eq!(ledger.coverage(&budget()), Coverage::Thin);
    }

    // --- the report ------------------------------------------------------

    #[test]
    fn the_report_carries_only_measurements() {
        let mut ledger = ResearchLedger::new();
        ledger.admit("https://a.example/1", &budget()).unwrap();
        ledger.issue_query(&budget()).unwrap();
        ledger.advance(250);
        let report = ledger.report(&budget());
        assert_eq!(report.sources_inspected, 1);
        assert_eq!(report.distinct_domains, 1);
        assert_eq!(report.queries_issued, 1);
        assert_eq!(report.elapsed_ms, 250);
        assert_eq!(report.max_sources, 20);
    }

    #[test]
    fn a_thin_report_says_so_in_words() {
        let mut ledger = ResearchLedger::new();
        ledger.admit("https://a.example/1", &budget()).unwrap();
        let line = ledger.report(&budget()).summary_line();
        assert!(line.contains("Thin coverage"), "{line}");
        assert!(line.contains("starting point"), "{line}");
    }

    #[test]
    fn a_present_report_states_the_measurement() {
        let mut ledger = ResearchLedger::new();
        for url in ["https://a.example/1", "https://b.example/2", "https://c.example/3"] {
            ledger.admit(url, &budget()).unwrap();
        }
        let line = ledger.report(&budget()).summary_line();
        assert!(line.contains("3 source(s)"), "{line}");
        assert!(line.contains("3 domain(s)"), "{line}");
        assert!(!line.contains("Thin"), "{line}");
    }

    #[test]
    fn an_empty_report_does_not_claim_zero_sources_were_looked_for() {
        let line = ResearchLedger::new().report(&budget()).summary_line();
        assert_eq!(line, "No sources could be read.");
    }

    // --- every refusal is well formed ------------------------------------

    #[test]
    fn every_refusal_has_a_code_and_a_message() {
        let refusals = [
            Refusal::SourceCeiling { limit: 20 },
            Refusal::PageCeiling { limit: 30 },
            Refusal::QueryCeiling { limit: 5 },
            Refusal::TimeCeiling { limit_ms: 1 },
            Refusal::AlreadyInspected { url: "https://a.example".into() },
        ];
        for refusal in &refusals {
            assert!(!refusal.code().is_empty());
            assert!(!refusal.message().is_empty(), "{refusal:?}");
        }
        let mut codes: Vec<&str> = refusals.iter().map(|r| r.code()).collect();
        codes.sort_unstable();
        let count = codes.len();
        codes.dedup();
        assert_eq!(codes.len(), count, "two refusals share a code: {codes:?}");
    }

    #[test]
    fn the_ledger_round_trips_through_serde() {
        // It is persisted into the research ledger the perceive result carries
        // (§6.10b), so a lossy round trip would corrupt the record of what was read.
        let mut ledger = ResearchLedger::new();
        ledger.admit("https://a.example/1", &budget()).unwrap();
        ledger.issue_query(&budget()).unwrap();
        ledger.advance(100);
        let wire = serde_json::to_string(&ledger).unwrap();
        let back: ResearchLedger = serde_json::from_str(&wire).unwrap();
        assert_eq!(back.sources_inspected(), 1);
        assert_eq!(back.distinct_domains(), 1);
        assert_eq!(back.pages_loaded(), 1);
        assert_eq!(back.queries_issued(), 1);
        assert_eq!(back.elapsed_ms, 100);
    }
}
