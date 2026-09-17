//! App shell state — TS-EXACT port of panel visibility + layout contracts.
//!
//! TS sources (N1):
//! - `panel-visibility-context.tsx` (232 lines): 9 panels, exact defaults,
//!   ANIMATED set (all but aiChat), reduced-motion instant fallback,
//!   concurrent-animation guard, resize cache invalidation, FLIP + genie.
//! - `editor.tsx` regions + ResizablePanel sizes: left sourceMonitor 59 /
//!   projectPanel 41 (min 5); center preview 70 / sidepanel 30 (100 solo);
//!   alt scene 65 / media-toolbar 35 (min 10); navbar 48px; editing rail w-11.
//! - `panels/genie-animation.ts`: hide 420ms / show 380ms; easings
//!   hide (0.32,0.72,0,1), show (0.16,1,0.3,1); dock = Window menu button.
//! - `panels/panel-expand-animation.ts`: flight 420ms, reveal-at 260ms,
//!   fold 140ms, timeline 3-stage 135/245/135, expanded maxW 800 (timeline
//!   1440), maxH 700, navbar gap 48+12.

use serde::{Deserialize, Serialize};

/// TS `PanelVisibility` (panel-visibility-context.tsx:8). Defaults are the
/// product contract — N1 panel-visibility matrix test enforces them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelVisibility {
    pub source_monitor: bool,
    pub project_panel: bool,
    pub effect_controls: bool,
    pub preview: bool,
    pub keyframe_panel: bool,
    pub timeline: bool,
    pub video_scopes: bool,
    pub rotoscope_panel: bool,
    pub ai_chat: bool,
}

impl Default for PanelVisibility {
    fn default() -> Self {
        Self {
            source_monitor: true,
            project_panel: true,
            effect_controls: true,
            preview: true,
            keyframe_panel: true,
            timeline: true,
            video_scopes: false,
            rotoscope_panel: false,
            ai_chat: false,
        }
    }
}

/// Panel ids eligible for genie/FLIP animation (TS ANIMATED set: all but aiChat).
pub const ANIMATED_PANELS: [&str; 8] = [
    "sourceMonitor",
    "projectPanel",
    "effectControls",
    "preview",
    "keyframePanel",
    "timeline",
    "videoScopes",
    "rotoscopePanel",
];

pub fn is_animated(panel: &str) -> bool {
    ANIMATED_PANELS.contains(&panel)
}

/// Genie timings (genie-animation.ts GENIE_DURATIONS/GENIE_EASINGS).
pub const GENIE_HIDE_MS: u64 = 420;
pub const GENIE_SHOW_MS: u64 = 380;
pub const GENIE_EASING_HIDE: &str = "cubic-bezier(0.32, 0.72, 0, 1)";
pub const GENIE_EASING_SHOW: &str = "cubic-bezier(0.16, 1, 0.3, 1)";

/// Expand-flight timings (panel-expand-animation.ts).
pub const PANEL_FLIGHT_MS: u64 = 420;
pub const PANEL_CONTENT_REVEAL_AT_MS: u64 = 260;
pub const PANEL_CONTENT_FOLD_MS: u64 = 140;
pub const TIMELINE_COLLAPSE_MS: [u64; 3] = [135, 245, 135];

/// editor.tsx ResizablePanel contracts (percent sizes + min sizes).
/// Outer horizontal (edit workspace, large screens): left 25 / center 55 /
/// effect-controls 20 / ai-chat 24.
pub const OUTER_LEFT_DEFAULT: f64 = 25.0;
pub const OUTER_CENTER_DEFAULT: f64 = 55.0;
pub const OUTER_RIGHT_DEFAULT: f64 = 20.0;
pub const OUTER_AI_DEFAULT: f64 = 24.0;
pub const OUTER_CENTER_MIN: f64 = 20.0;
pub const OUTER_RIGHT_MIN: f64 = 10.0;
pub const OUTER_AI_MIN: f64 = 15.0;
/// Left vertical (LeftSidebar): sourceMonitor 59 / projectPanel 41 (min 5).
pub const LEFT_SOURCE_DEFAULT: f64 = 59.0;
pub const LEFT_PROJECT_DEFAULT: f64 = 41.0;
pub const LEFT_MIN: f64 = 5.0;
/// Center vertical (CenterArea): top row 60 / timeline 40 (min 10; 100 solo).
pub const CENTER_TOP_DEFAULT: f64 = 60.0;
pub const CENTER_TIMELINE_DEFAULT: f64 = 40.0;
pub const CENTER_MIN: f64 = 10.0;
/// Center-top horizontal: preview 70 / sidepanel 30 (100 solo; min 20/10).
pub const CENTER_PREVIEW_DEFAULT: f64 = 70.0;
pub const CENTER_SIDE_DEFAULT: f64 = 30.0;
pub const CENTER_PREVIEW_MIN: f64 = 20.0;
pub const CENTER_SIDE_MIN: f64 = 10.0;
/// SceneContainer (small screens / alt): scene 65 / media-toolbar 35 (min 10).
pub const ALT_SCENE_DEFAULT: f64 = 65.0;
pub const ALT_MEDIA_TOOLBAR_DEFAULT: f64 = 35.0;
pub const ALT_MIN: f64 = 10.0;
/// Navbar: h-12 grid 320px/1fr/320px (large) else 3×1fr; z-200; px-3.
pub const NAVBAR_H_PX: f64 = 48.0;
/// Resize-handle thickness (ResizableHandle w-2/h-2 = 8px, iff both neighbors).
pub const HANDLE_PX: f64 = 8.0;
/// Layout-root top padding (pt-2 = 8px).
pub const LAYOUT_PT_PX: f64 = 8.0;
pub const NAVBAR_SIDE_COL_PX: f64 = 320.0;
pub const EDITING_RAIL_W_PX: f64 = 44.0;
/// Large-screen breakpoint: `(min-width: 1024px)` (use-media-query.ts).
/// Below it the shell renders SceneContainer + bottom sheet instead.
pub const LARGE_SCREEN_MIN_PX: f64 = 1024.0;
/// Navbar project title. TS `editor.tsx:1538-1542` passes a **hardcoded**
/// `projectName: "Untitled video"` with `setProjectName: () => {}` — the
/// navbar string is NOT derived from `project.name` and never changes.
pub const DEFAULT_PROJECT_NAME: &str = "Untitled video";
/// The name actually stored on the project object by TS `createEmptyProject`
/// (`engine-core.ts:506`). This is what lands in the saved project JSON, so it
/// is what the persistence/N12 interchange path must emit. It deliberately
/// differs from [`DEFAULT_PROJECT_NAME`] (the navbar label).
pub const DEFAULT_STORED_PROJECT_NAME: &str = "Untitled Project";
/// RightSidebar tabs (RightSidebar TabsList: h-9, 11px triggers, px-4).
pub const RIGHT_TABS: [&str; 3] = ["Effect Controls", "Text", "Subtitle"];
/// EffectControlsEmptyState exact strings (no clip selected).
pub const EMPTY_EFFECTS_HEADING: &str = "Effect Controls Panel";
pub const EMPTY_EFFECTS_BODY: &str = "Here you can edit or control the effects.";
/// Floating ids eligible for expand-flight (FLOATING_PANEL_IDS, editor.tsx:447).
pub const FLOATING_PANELS: [&str; 5] = ["sidepanel", "timeline", "scene", "source", "project"];

/// Full shell state: panel visibility (React context) + engine ui layout
/// (UiState owns the serializable half; this struct owns view-only halves
/// like `revealing` + resizable sizes).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    pub panels: PanelVisibility,
    /// Panels mid-show rendering invisibly until genie reveal (TS `revealing`).
    #[serde(default)]
    pub revealing: Vec<String>,
    /// Reduced-motion → instant toggle, no genie/FLIP (TS prefersReducedMotion).
    #[serde(default)]
    pub reduced_motion: bool,
    /// Click-selected panel id for the selection ring (PanelSelectionContext).
    #[serde(default)]
    pub selected_panel: Option<String>,
    /// Fullscreen-expanded panel id (FullscreenProvider; Esc exits).
    #[serde(default)]
    pub fullscreen_panel: Option<String>,
    /// RightSidebar active tab: "effects" | "text" | "subtitle".
    #[serde(default = "default_right_tab")]
    pub right_tab: String,
    /// Compact layout branch (viewport < 1024px): SceneContainer + bottom sheet.
    #[serde(default)]
    pub compact: bool,
    /// Engine workspace ("edit" | "color"; SET_LAYOUT{workspace} target).
    #[serde(default = "default_workspace")]
    pub workspace: String,
    pub left_width_pct: f64,
    pub right_width_px: f64,
    pub timeline_height_px: f64,
}

fn default_right_tab() -> String {
    "effects".to_string()
}

fn default_workspace() -> String {
    "edit".to_string()
}

/// TS `useMinSizePx(300)`: `min(40, 300/viewport_w*100)` percent, live on resize.
pub fn min_size_pct(min_px: f64, viewport_w: f64) -> f64 {
    if viewport_w <= 0.0 {
        return 40.0;
    }
    (min_px / viewport_w * 100.0).min(40.0)
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            panels: PanelVisibility::default(),
            revealing: Vec::new(),
            reduced_motion: false,
            selected_panel: None,
            fullscreen_panel: None,
            right_tab: default_right_tab(),
            compact: false,
            workspace: default_workspace(),
            left_width_pct: OUTER_LEFT_DEFAULT,
            right_width_px: 340.0,
            timeline_height_px: 300.0,
        }
    }
}

impl AppState {
    /// TS `togglePanel` — instant flip (non-animated path).
    pub fn toggle_panel(&mut self, panel: PanelId) {
        let v = self.panels.get_mut(panel);
        *v = !*v;
    }
    /// TS `setPanelVisible`.
    pub fn set_panel_visible(&mut self, panel: PanelId, visible: bool) {
        *self.panels.get_mut(panel) = visible;
    }
    /// Left column visible iff sourceMonitor || projectPanel (editor.tsx guard).
    pub fn left_column_visible(&self) -> bool {
        self.panels.source_monitor || self.panels.project_panel
    }
    /// Center top row visible iff preview || keyframePanel (editor.tsx showTopRow).
    pub fn top_row_visible(&self) -> bool {
        self.panels.preview || self.panels.keyframe_panel
    }
    /// Preview share: 70 when sidepanel open else 100 (editor.tsx defaultSize).
    pub fn preview_share(&self) -> f64 {
        if self.panels.keyframe_panel {
            CENTER_PREVIEW_DEFAULT
        } else {
            100.0
        }
    }
    /// Sidepanel share: 30 when preview open else 100.
    pub fn sidepanel_share(&self) -> f64 {
        if self.panels.preview {
            CENTER_SIDE_DEFAULT
        } else {
            100.0
        }
    }
}

/// Panel ids (TS `keyof PanelVisibility`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelId {
    SourceMonitor,
    ProjectPanel,
    EffectControls,
    Preview,
    KeyframePanel,
    Timeline,
    VideoScopes,
    RotoscopePanel,
    AiChat,
}

impl PanelVisibility {
    pub fn get_mut(&mut self, panel: PanelId) -> &mut bool {
        match panel {
            PanelId::SourceMonitor => &mut self.source_monitor,
            PanelId::ProjectPanel => &mut self.project_panel,
            PanelId::EffectControls => &mut self.effect_controls,
            PanelId::Preview => &mut self.preview,
            PanelId::KeyframePanel => &mut self.keyframe_panel,
            PanelId::Timeline => &mut self.timeline,
            PanelId::VideoScopes => &mut self.video_scopes,
            PanelId::RotoscopePanel => &mut self.rotoscope_panel,
            PanelId::AiChat => &mut self.ai_chat,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// N1 acceptance: panel visibility matrix = TS defaults exactly.
    #[test]
    fn default_visibility_matrix_matches_ts() {
        let s = AppState::default();
        assert!(s.panels.source_monitor);
        assert!(s.panels.project_panel);
        assert!(s.panels.effect_controls);
        assert!(s.panels.preview);
        assert!(s.panels.keyframe_panel);
        assert!(s.panels.timeline);
        assert!(!s.panels.video_scopes);
        assert!(!s.panels.rotoscope_panel);
        assert!(!s.panels.ai_chat);
        // aiChat is the only non-animated panel.
        assert!(!is_animated("aiChat"));
        for p in ANIMATED_PANELS {
            assert!(is_animated(p));
        }
    }
    #[test]
    fn layout_guards_match_editor_tsx() {
        let mut s = AppState::default();
        assert!(s.left_column_visible());
        assert!(s.top_row_visible());
        assert_eq!(s.preview_share(), 70.0);
        assert_eq!(s.sidepanel_share(), 30.0);
        s.set_panel_visible(PanelId::SourceMonitor, false);
        s.set_panel_visible(PanelId::ProjectPanel, false);
        assert!(!s.left_column_visible());
        s.set_panel_visible(PanelId::KeyframePanel, false);
        assert_eq!(s.preview_share(), 100.0);
    }
    #[test]
    fn motion_budgets_match_ts() {
        assert_eq!(GENIE_HIDE_MS, 420);
        assert_eq!(GENIE_SHOW_MS, 380);
        assert_eq!(PANEL_FLIGHT_MS, 420);
        assert_eq!(PANEL_CONTENT_REVEAL_AT_MS, 260);
        assert_eq!(TIMELINE_COLLAPSE_MS.iter().sum::<u64>(), 515);
    }
    #[test]
    fn outer_and_center_splits_match_editor_tsx() {
        assert_eq!(
            (
                OUTER_LEFT_DEFAULT,
                OUTER_CENTER_DEFAULT,
                OUTER_RIGHT_DEFAULT
            ),
            (25.0, 55.0, 20.0)
        );
        assert_eq!(OUTER_AI_DEFAULT, 24.0);
        assert_eq!((CENTER_TOP_DEFAULT, CENTER_TIMELINE_DEFAULT), (60.0, 40.0));
        assert_eq!(DEFAULT_PROJECT_NAME, "Untitled video");
        assert_eq!(RIGHT_TABS, ["Effect Controls", "Text", "Subtitle"]);
        assert_eq!(LARGE_SCREEN_MIN_PX, 1024.0);
        // useMinSizePx(300) at 1536px viewport → 19.53%, capped at 40.
        assert!((min_size_pct(300.0, 1536.0) - 19.53125).abs() < 1e-9);
        assert_eq!(min_size_pct(300.0, 500.0), 40.0);
        // Floating ids for expand-flight eligibility.
        assert!(FLOATING_PANELS.contains(&"timeline"));
        assert!(!FLOATING_PANELS.contains(&"aiChat"));
    }
}
