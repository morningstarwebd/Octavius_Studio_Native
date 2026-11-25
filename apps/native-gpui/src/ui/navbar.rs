//! Navbar — mirrors apps/editor-ui/src/features/editor/navbar.tsx.
//! 48px tall, three zones: branding/history, menus, workspace switch + agent/download.
//! The Window menu exposes real panel show/hide toggles backed by one shared entity.

use crate::bridge::BridgeEntity;
use crate::design_tokens;
use crate::geometry;
use crate::ui::panel_visibility::VisibilityEntity;
use gpui::{
    div, px, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use octavius_core::commands::EditorCommand;

pub const EXPORT_LABEL: &str = "Export";
pub const WORKSPACE_PILLS: [&str; 4] = ["Edit", "Agenting", "Color", "Audio"];
pub const WINDOW_MENU_ITEMS: [&str; 9] = [
    "Source Monitor",
    "Project Panel",
    "Preview",
    "Effect Controls",
    "Keyframe Panel",
    "Timeline",
    "Video Scopes",
    "Rotoscope Panel",
    "Browser",
];

pub struct Navbar {
    workspace: SharedString,
    bridge: BridgeEntity,
    visibility: VisibilityEntity,
}

impl Navbar {
    pub fn new(
        workspace: impl Into<SharedString>,
        bridge: BridgeEntity,
        visibility: VisibilityEntity,
    ) -> Self {
        Self {
            workspace: workspace.into(),
            bridge,
            visibility,
        }
    }

    /// History button wired to the same typed command boundary as the engine.
    fn history_button(
        &self,
        label: &'static str,
        key: &'static str,
        command: EditorCommand,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(key)
            .px(px(6.0))
            .py(px(3.0))
            .text_size(px(13.0))
            .text_color(design_tokens::foreground())
            .child(label)
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.bridge.update(cx, |bridge, cx| {
                    bridge.dispatch(command.clone(), cx);
                });
            }))
    }

    pub fn workspace(&self) -> &str { self.workspace.as_ref() }
    pub fn set_workspace(&mut self, label: impl Into<SharedString>) { self.workspace = label.into(); }
    fn set_workspace_to(&mut self, workspace: &'static str, cx: &mut Context<Self>) {
        self.workspace = workspace.into();
        // React sends a lowercase token; the local SharedString is only a latch.
        let token = crate::ui::workspace_model::workspace_token(workspace);
        let command = octavius_core::commands::set_workspace(token);
        self.bridge.update(cx, |bridge, cx| bridge.dispatch(command, cx));
        cx.notify();
    }

    /// One of the four React workspace pills: Edit / Agenting / Color / Audio.
    fn workspace_pill(
        &self,
        name: &'static str,
        glyph: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.workspace.as_ref() == name;
        div()
            .id(SharedString::from(format!("workspace-{}", name)))
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(12.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .bg(if active {
                gpui::rgba(0xA78BFA26)
            } else {
                gpui::rgba(0x00000000)
            })
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if active {
                design_tokens::primary()
            } else {
                design_tokens::muted_foreground()
            })
            .child(glyph)
            .child(name)
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.set_workspace_to(name, cx);
            }))
    }

    fn menu(&self, label: &'static str) -> impl IntoElement {
        div()
            .px(px(7.0))
            .text_size(px(11.0))
            .text_color(design_tokens::muted_foreground())
            .child(label)
    }

    /// Window menu label with a click handler that opens the panel list.
    fn window_menu_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("menu-window")
            .px(px(7.0))
            .text_size(px(11.0))
            .text_color(design_tokens::muted_foreground())
            .child("Window")
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.visibility.update(cx, |visibility, cx| {
                    visibility.window_menu_open = !visibility.window_menu_open;
                    cx.notify();
                });
                cx.notify();
            }))
    }
}

impl Render for Navbar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .relative()
            .h(px(geometry::NAVBAR_HEIGHT))
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .px(px(geometry::NAVBAR_PAD_X))
            .bg(design_tokens::background())
            .border_b_1()
            .border_color(design_tokens::border())
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(32.0))
                            .h(px(40.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(16.0))
                            .text_color(design_tokens::foreground())
                            .child("▣"),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(design_tokens::foreground())
                            .child("Octavius Studio"),
                    )
                    .child(self.history_button("↶", "undo", EditorCommand::Undo, cx))
                    .child(self.history_button("↷", "redo", EditorCommand::Redo, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(self.menu("File"))
                            .child(self.menu("Edit"))
                            .child(self.menu("Clip"))
                            .child(self.menu("Sequence"))
                            .child(self.menu("Markers"))
                            .child(self.menu("Graphics & Titles"))
                            .child(self.menu("View"))
                            .child(self.window_menu_button(cx))
                            .child(self.menu("Help")),
                    )
                    .child(
                        div()
                            .w(px(1.0))
                            .h(px(20.0))
                            .mx(px(4.0))
                            .bg(design_tokens::border()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .px(px(2.0))
                            .py(px(2.0))
                            .rounded(px(6.0))
                            .bg(design_tokens::card())
                            .border_1()
                            .border_color(design_tokens::border())
                            .child(self.workspace_pill("Edit", "✎", cx))
                            .child(self.workspace_pill("Agenting", "✧", cx))
                            .child(self.workspace_pill("Color", "◐", cx))
                            .child(self.workspace_pill("Audio", "♫", cx)),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("agent-x")
                            .h(px(32.0))
                            .px(px(14.0))
                            .flex()
                            .items_center()
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(design_tokens::border())
                            .text_size(px(12.0))
                            .text_color(design_tokens::muted_foreground())
                            .child("Agent X")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.visibility.update(cx, |visibility, cx| {
                                    visibility.ai_chat = !visibility.ai_chat;
                                    cx.notify();
                                });
                            })),
                    )
                    .child(
                        div()
                            .id("export")
                            .h(px(32.0))
                            .px(px(16.0))
                            .flex()
                            .items_center()
                            .rounded(px(6.0))
                            .bg(design_tokens::export_bg())
                            .text_color(design_tokens::export_text())
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(EXPORT_LABEL)
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.visibility.update(cx, |visibility, cx| {
                                    visibility.export_popover_open = !visibility.export_popover_open;
                                    cx.notify();
                                });
                            })),
                    ),
            );
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navbar_constants_match_spec() {
        assert_eq!(geometry::NAVBAR_HEIGHT, 48.0);
        assert_eq!(geometry::NAVBAR_PAD_X, 12.0);
    }

    #[test]
    fn workspace_pills_order_matches_react() {
        assert_eq!(WORKSPACE_PILLS, ["Edit", "Agenting", "Color", "Audio"]);
    }

    #[test]
    fn window_menu_order_matches_spec() {
        assert_eq!(
            WINDOW_MENU_ITEMS,
            [
                "Source Monitor",
                "Project Panel",
                "Preview",
                "Effect Controls",
                "Keyframe Panel",
                "Timeline",
                "Video Scopes",
                "Rotoscope Panel",
                "Browser",
            ]
        );
    }

    #[test]
    fn export_label_is_export_never_download() {
        assert_eq!(EXPORT_LABEL, "Export");
    }
}
