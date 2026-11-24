//! Shared panel visibility state, mirroring React's `panel-visibility-context`.
//! The navbar Window menu mutates this entity; the shell reads it on render.

use gpui::Entity;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKey {
    Source,
    Media,
    Preview,
    EffectControls,
    Transition,
    Timeline,
    VideoScopes,
    Rotoscope,
    AiChat,
}

/// The nine flags from React's `PanelVisibility` in `panel-visibility-context.tsx`.
/// All default to true except videoScopes, rotoscopePanel, and aiChat.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelVisibility {
    pub source: bool,
    pub media: bool,
    pub preview: bool,
    pub effect_controls: bool,
    pub transition: bool,
    pub timeline: bool,
    pub scopes_open: bool,
    pub rotoscope: bool,
    pub ai_chat: bool,
    /// Whether the Window menu dropdown is currently open.
    pub window_menu_open: bool,
    /// Keyframe Editor slide-out strip (toolbar toggle).
    pub keyframes_open: bool,
    /// Menu rails and side panels drawer (default: false per schema/panels/menu_rails.json).
    pub menu_rails_open: bool,
    /// Export settings popover (navbar Export button toggle).
    pub export_popover_open: bool,
    /// Export format submenu choice (MP4 or JSON).
    pub export_format_mp4: bool,
    /// Keyboard shortcuts dialog modal (Help menu or Alt+Ctrl+K).
    pub shortcuts_dialog_open: bool,
    /// Timeline clip 29-row context menu (right-click clip, z=10001).
    pub clip_context_open: bool,
    pub clip_context_origin: (f32, f32),
    /// Label 14-swatch submenu (hover Label ▶, z=110/10002).
    pub label_submenu_open: bool,
    /// Track-header 4-row context menu (right-click track header, z=10001).
    pub track_context_open: bool,
    pub track_context_origin: (f32, f32),
}

impl Default for PanelVisibility {
    fn default() -> Self {
        Self {
            source: true,
            media: true,
            preview: true,
            effect_controls: true,
            transition: true,
            timeline: true,
            scopes_open: false,
            rotoscope: false,
            ai_chat: false,
            window_menu_open: false,
            keyframes_open: false,
            menu_rails_open: false,
            export_popover_open: false,
            export_format_mp4: true,
            shortcuts_dialog_open: false,
            clip_context_open: false,
            clip_context_origin: (670.0, 262.0),
            label_submenu_open: false,
            track_context_open: false,
            track_context_origin: (460.0, 738.0),
        }
    }
}

impl PanelVisibility {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, key: PanelKey) -> bool {
        match key {
            PanelKey::Source => self.source,
            PanelKey::Media => self.media,
            PanelKey::Preview => self.preview,
            PanelKey::EffectControls => self.effect_controls,
            PanelKey::Transition => self.transition,
            PanelKey::Timeline => self.timeline,
            PanelKey::VideoScopes => self.scopes_open,
            PanelKey::Rotoscope => self.rotoscope,
            PanelKey::AiChat => self.ai_chat,
        }
    }

    pub fn toggle(&mut self, key: PanelKey) {
        match key {
            PanelKey::Source => self.source = !self.source,
            PanelKey::Media => self.media = !self.media,
            PanelKey::Preview => self.preview = !self.preview,
            PanelKey::EffectControls => self.effect_controls = !self.effect_controls,
            PanelKey::Transition => self.transition = !self.transition,
            PanelKey::Timeline => self.timeline = !self.timeline,
            PanelKey::VideoScopes => self.scopes_open = !self.scopes_open,
            PanelKey::Rotoscope => self.rotoscope = !self.rotoscope,
            PanelKey::AiChat => self.ai_chat = !self.ai_chat,
        }
    }
}

pub type VisibilityEntity = Entity<PanelVisibility>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_react() {
        let v = PanelVisibility::new();
        assert!(v.source && v.media && v.preview && v.transition);
        assert!(v.timeline && v.effect_controls);
        assert!(!v.window_menu_open);
        assert!(!v.scopes_open);
        assert!(!v.keyframes_open);
        assert!(!v.shortcuts_dialog_open);
        assert!(!v.rotoscope);
        assert!(!v.ai_chat);
    }

    #[test]
    fn all_nine_panels_toggle_involutively() {
        let mut v = PanelVisibility::new();
        let keys = [
            PanelKey::Source,
            PanelKey::Media,
            PanelKey::Preview,
            PanelKey::EffectControls,
            PanelKey::Transition,
            PanelKey::Timeline,
            PanelKey::VideoScopes,
            PanelKey::Rotoscope,
            PanelKey::AiChat,
        ];
        for key in keys {
            let initial = v.get(key);
            v.toggle(key);
            assert_eq!(v.get(key), !initial);
            v.toggle(key);
            assert_eq!(v.get(key), initial);
        }
    }
}
