//! Production handler for the Transitions browser. React truth:
//! `adopted-transition-panel.tsx:185-318` — guard, dispatch, verify, select,
//! toast. Kept out of the grandfathered `panels.rs`.

use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, div, px};

use crate::bridge::BridgeEntity;
use crate::design_tokens;
use crate::ui::panels::InteractivePanel;
use crate::ui::transition_catalog::host_kind_for;
use crate::ui::transition_patch as patch;
use crate::ui::transition_patch::Notice;
use crate::ui::transitions_panel::TRANSITIONS;

const DEFAULT_DURATION_MS: f64 = 500.0;

/// React `AdoptedRow.available`: pending-kernel rows are never applied.
fn available(index: usize) -> bool {
    TRANSITIONS.get(index).is_some_and(|item| item.badge.is_none())
}

pub fn on_row_click<T: 'static>(
    panel: &mut InteractivePanel,
    index: usize,
    _kind: &'static str,
    cx: &mut Context<T>,
) {
    if !available(index) {
        return;
    }
    let Some(item) = TRANSITIONS.get(index) else {
        return;
    };
    let Some(host_kind) = host_kind_for(item.id) else {
        // The lone pending-kernel row has no hostKind and is never applied.
        return;
    };
    let project = panel.bridge.read(cx).project_snapshot();
    let plan = match patch::plan_apply(&project, host_kind, DEFAULT_DURATION_MS) {
        Ok(plan) => plan,
        Err(notice) => {
            panel.transition_notice = Some(notice);
            panel.selected_transition = Some(index);
            cx.notify();
            return;
        }
    };
    let transition_id = plan.transition_id.clone();
    let outcome = panel
        .bridge
        .update(cx, |bridge, cx| bridge.dispatch(plan.command, cx));
    if !outcome.applied {
        panel.transition_notice = Some(patch::decline_notice());
        cx.notify();
        return;
    }
    // React verifies the stored transition BEFORE toasting success or
    // selecting it. The bridge dispatch is synchronous, so this snapshot is
    // already authoritative.
    let stored = panel.bridge.read(cx).project_snapshot();
    if stored.transitions.contains_key(&transition_id) {
        panel
            .bridge
            .update(cx, |bridge, cx| bridge.dispatch(patch::select_command(&transition_id), cx));
        panel.transition_notice = Some(patch::success_notice(
            item.name,
            DEFAULT_DURATION_MS,
            plan.placement,
        ));
    } else {
        panel.transition_notice = Some(patch::decline_notice());
    }
    panel.selected_transition = Some(index);
    cx.notify();
}

/// Clicking an applied timeline chip selects only (React `timeline.tsx:671`).
pub fn select_chip<T: 'static>(bridge: &BridgeEntity, id: &str, cx: &mut Context<T>) {
    bridge.update(cx, |bridge, cx| {
        bridge.dispatch(patch::select_command(id), cx);
    });
}

/// GPUI 0.2.2 has no drag bounds; chip resize uses click stepping of 100 ms,
/// clamped to React's 100 ms minimum. Documented approximation.
pub fn step_duration<T: 'static>(bridge: &BridgeEntity, id: &str, current: f64, delta: f64, cx: &mut Context<T>) {
    bridge.update(cx, |bridge, cx| {
        bridge.dispatch(patch::duration_command(id, current, delta), cx);
    });
}

pub fn notice_element(notice: Option<&Notice>) -> AnyElement {
    let Some(notice) = notice else {
        return div().into_any_element();
    };
    // design_tokens has no success token; use the same green as the audio
    // track accent. Errors use the destructive token, info the primary accent.
    let color = match notice.tone {
        patch::Tone::Success => gpui::rgba(0x54E3A8FF),
        patch::Tone::Info => design_tokens::primary(),
        patch::Tone::Error => design_tokens::destructive(),
    };
    div()
        .id("transition-notice")
        .w_full()
        .px(px(10.0))
        .py(px(4.0))
        .border_b_1()
        .border_color(design_tokens::border())
        .text_size(px(9.0))
        .text_color(color)
        .child(notice.title.clone())
        .child(div().text_size(px(8.0)).child(notice.description.clone()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_kernel_rows_are_not_available() {
        // Morph Cut is the lone "Soon" row in the rendered 112-entry catalogue.
        let index = TRANSITIONS.iter().position(|item| item.badge == Some("Soon")).unwrap();
        assert!(!available(index));
        assert!(available(0));
    }

    #[test]
    fn default_duration_matches_react_catalogue_builder() {
        assert_eq!(DEFAULT_DURATION_MS, 500.0);
    }
}
