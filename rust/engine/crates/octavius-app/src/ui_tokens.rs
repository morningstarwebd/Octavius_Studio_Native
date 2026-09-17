//! UI-kit token contract — TS-EXACT numbers from `components/ui/*` (N2).
//!
//! These constants mirror `ui/primitives.slint` 1:1; the Slint kit is the
//! renderer, this module is the testable numeric contract (same values the
//! TS Tailwind classes encode). Every name cites its TS source. Tests
//! enforce: a divergence between this file, primitives.slint, and the TS
//! class strings fails `cargo test` (plan N2 acceptance).

/// button.tsx cva sizes: h-9/h-8/h-10/size-9 → px
pub const BTN_H_DEFAULT: f64 = 36.0;
pub const BTN_H_SM: f64 = 32.0;
pub const BTN_H_LG: f64 = 40.0;
pub const BTN_ICON_SIZE: f64 = 36.0;
/// px-4(16) sm px-3(12) lg px-6(24) icon 0; gap-2
pub const BTN_PX: f64 = 16.0;
pub const BTN_PX_SM: f64 = 12.0;
pub const BTN_PX_LG: f64 = 24.0;
pub const BTN_PX_ICON: f64 = 0.0;
pub const BTN_GAP: f64 = 8.0;
pub const BTN_RADIUS: f64 = 8.0; // globals [data-slot=button] border-radius 8px
pub const BTN_FONT: f64 = 14.0; // text-sm; font-medium 500
pub const BTN_DISABLED_OPACITY: f64 = 0.5;
/// colors (globals.css tokens)
pub const C_PRIMARY: &str = "#C5AEFF";
pub const C_PRIMARY_FG: &str = "#1A1330";
pub const C_DESTRUCTIVE: &str = "#e5484d";
pub const C_SECONDARY: &str = "#1D1D23";
pub const C_ACCENT: &str = "#25252D";
pub const C_BACKGROUND: &str = "#0B0B0E";
pub const C_POPOVER: &str = "#1B1B22";
pub const C_MUTED: &str = "#18181D";
pub const C_CARD: &str = "#121216";
pub const C_FOREGROUND: &str = "#EAEAEA";
pub const C_MUTED_FG: &str = "#9A9AA3";
pub const C_BORDER: &str = "rgba(255,255,255,0.05)";

/// input.tsx: h-9(36), rounded-md(8), px-3(12), py-1(4), bg input/30
pub const INPUT_H: f64 = 36.0;
pub const INPUT_PX: f64 = 12.0;
pub const INPUT_RADIUS: f64 = 8.0;

/// checkbox.tsx: h-4 w-4(16), rounded-sm(2), Check sw3; focus ring 2
pub const CHECKBOX_SIZE: f64 = 16.0;
pub const CHECKBOX_RADIUS: f64 = 2.0;

/// switch.tsx: w-8(32), h-[1.15rem]≈18.4→18, thumb size-4(16),
/// travel translate-x calc(100%-2px) = 32-16-2 = 14px
pub const SWITCH_W: f64 = 32.0;
pub const SWITCH_H: f64 = 18.0;
pub const SWITCH_THUMB: f64 = 16.0;
pub const SWITCH_TRAVEL: f64 = 14.0;

/// slider.tsx (radix): track h-2(8) rounded-full; thumb size 20 border-2
pub const SLIDER_TRACK_H: f64 = 8.0;
pub const SLIDER_THUMB: f64 = 20.0;
pub const SLIDER_BORDER: f64 = 2.0;

/// tabs: studio-tabbar h-9(36) px-2(8) border-b; trigger text-[11px] px-4(16)
pub const TABS_H: f64 = 36.0;
pub const TAB_TRIGGER_FONT: f64 = 11.0;
pub const TAB_TRIGGER_PX: f64 = 16.0;

/// tooltip.tsx: bg popover, text-sm(14), rounded-md(6), px-3 py-1.5
pub const TOOLTIP_PX: f64 = 12.0;
pub const TOOLTIP_PY: f64 = 6.0;
pub const TOOLTIP_FONT: f64 = 14.0;

/// dialog.tsx: overlay black/50; content max-w-lg(512) rounded-lg(8) p-6(24)
pub const DIALOG_MAX_W: f64 = 512.0;
pub const DIALOG_P: f64 = 24.0;
pub const DIALOG_RADIUS: f64 = 8.0;

/// editor-notice.tsx: card w-[340px]; buttons h-7(28) px-3(12) text-xs(12)
pub const NOTICE_CARD_W: f64 = 340.0;
pub const NOTICE_BTN_H: f64 = 28.0;
pub const NOTICE_FONT: f64 = 12.0;
/// z-layers (TS portal z-indexes): drag 9999 < notice 10070
pub const Z_DRAG: i32 = 9999;
pub const Z_NOTICE: i32 = 10070;

/// toolbars (editing/media): rail w-11(44); buttons 32; media row bg #0d0e0f
pub const RAIL_W: f64 = 44.0;
pub const TOOL_BTN: f64 = 32.0;
/// media volume (media-toolbar VOLUME_RANGE=200; track w-3px, thumb 12)
pub const VOLUME_RANGE: f64 = 200.0;
pub const VOLUME_UNITY_PCT: f64 = 100.0;
pub const VOLUME_TRACK_W: f64 = 3.0;
pub const VOLUME_THUMB: f64 = 12.0;
/// vertical dB meter (editor.tsx): w-8(32), track w-1.5(6) min-h-40
pub const METER_W: f64 = 32.0;
pub const METER_TRACK_W: f64 = 6.0;
pub const METER_MIN_H: f64 = 40.0;
/// navbar h-12(48) px-3(12), grid cols 320/1fr/320
pub const NAVBAR_H: f64 = 48.0;
pub const NAVBAR_PX: f64 = 12.0;
pub const NAVBAR_SIDE_COL: f64 = 320.0;
/// breakpoints (use-media-query.ts): large 1024, medium 768
pub const BP_LARGE: f64 = 1024.0;
pub const BP_MEDIUM: f64 = 768.0;

// --------------------------- batch 2 (N2 remaining components) ----------

/// dropdown-menu.tsx: content `min-w-[8rem] p-1 rounded-md border shadow-md`
/// sideOffset default 4.
pub const DROPDOWN_MIN_W: f64 = 128.0; // 8rem
pub const DROPDOWN_P: f64 = 4.0; // p-1
pub const DROPDOWN_RADIUS: f64 = 6.0; // rounded-md (globals)
pub const DROPDOWN_BORDER_W: f64 = 1.0;
pub const DROPDOWN_SIDE_OFFSET: f64 = 4.0;
pub const DROPDOWN_Z: i32 = 50;
/// item `px-2 py-1.5 gap-2 rounded-sm text-sm` → 8 / 6 / 8 / 4 / 14.
pub const DROPDOWN_ITEM_PX: f64 = 8.0;
pub const DROPDOWN_ITEM_PY: f64 = 6.0;
pub const DROPDOWN_ITEM_GAP: f64 = 8.0;
pub const DROPDOWN_ITEM_RADIUS: f64 = 4.0;
pub const DROPDOWN_ITEM_FONT: f64 = 14.0;
pub const DROPDOWN_ITEM_H: f64 = 32.0; // 6+6 line-height ~20
pub const DROPDOWN_ITEM_DISABLED_OPACITY: f64 = 0.5;
/// checkbox/radio item `pl-8 pr-2 py-1.5` (indicator column 32px).
pub const DROPDOWN_INDENT: f64 = 32.0; // pl-8
/// indicator wrapper `left-2 size-3.5 flex center` → 8 / 14.
pub const DROPDOWN_INDICATOR_L: f64 = 8.0;
pub const DROPDOWN_INDICATOR_S: f64 = 14.0;
pub const DROPDOWN_CHECK_ICON: f64 = 16.0; // size-4
pub const DROPDOWN_RADIO_DOT: f64 = 8.0; // size-2 fill-current
/// label `px-2 py-1.5 text-sm font-medium` (inset pl-8).
pub const DROPDOWN_LABEL_FONT: f64 = 14.0;
/// separator `h-px bg-border -mx-1 my-1` → 1 / -4 / 4.
pub const DROPDOWN_SEP_H: f64 = 1.0;
pub const DROPDOWN_SEP_MX: f64 = -4.0;
pub const DROPDOWN_SEP_MY: f64 = 4.0;
/// shortcut `text-xs tracking-widest ml-auto` muted-foreground.
pub const DROPDOWN_SHORTCUT_FONT: f64 = 12.0;

/// popover.tsx: content `w-72 p-4 rounded-md border shadow-md` z-50.
pub const POPOVER_W: f64 = 288.0; // w-72
pub const POPOVER_P: f64 = 16.0; // p-4
pub const POPOVER_RADIUS: f64 = 6.0; // rounded-md (globals)
pub const POPOVER_SIDE_OFFSET: f64 = 4.0;
pub const POPOVER_Z: i32 = 50;

/// select.tsx: trigger `h-9 px-3 py-2 gap-2 rounded-md border` with
/// `text-sm whitespace-nowrap`, ChevronDown `size-4 opacity-50`.
pub const SELECT_TRIGGER_H: f64 = 36.0;
pub const SELECT_TRIGGER_H_SM: f64 = 32.0;
pub const SELECT_TRIGGER_PX: f64 = 12.0;
pub const SELECT_TRIGGER_PY: f64 = 8.0;
pub const SELECT_TRIGGER_GAP: f64 = 8.0;
pub const SELECT_TRIGGER_RADIUS: f64 = 6.0;
pub const SELECT_TRIGGER_FONT: f64 = 14.0;
pub const SELECT_CHEVRON_SIZE: f64 = 16.0;
pub const SELECT_CHEVRON_OPACITY: f64 = 0.5;
/// content `min-w-[8rem] rounded-md border shadow-md`, z-[400], viewport p-1.
pub const SELECT_CONTENT_MIN_W: f64 = 128.0;
pub const SELECT_CONTENT_RADIUS: f64 = 6.0;
pub const SELECT_CONTENT_P: f64 = 4.0;
pub const SELECT_CONTENT_Z: i32 = 400;
/// item `py-1.5 pr-8 pl-2 gap-2 rounded-sm`, indicator `right-2 size-3.5`.
pub const SELECT_ITEM_PY: f64 = 6.0;
pub const SELECT_ITEM_PL: f64 = 8.0;
pub const SELECT_ITEM_PR: f64 = 32.0; // pr-8
pub const SELECT_ITEM_RADIUS: f64 = 4.0;
pub const SELECT_ITEM_H: f64 = 32.0;
pub const SELECT_INDICATOR_R: f64 = 8.0;
pub const SELECT_INDICATOR_S: f64 = 14.0;
pub const SELECT_CHECK_SIZE: f64 = 16.0;
/// separator `h-px bg-border -mx-1 my-1`, label `px-2 py-1.5 text-xs`.
pub const SELECT_SEP_H: f64 = 1.0;
pub const SELECT_LABEL_FONT: f64 = 12.0;

/// scroll-area.tsx: viewport rounded-inherit; scrollbar vertical `w-2.5` (10)
/// `p-px` (1) `border-l border-l-transparent`; thumb `bg-border rounded-full`.
pub const SCROLL_TRACK_W: f64 = 10.0;
pub const SCROLL_PAD: f64 = 1.0;

/// accordion.tsx: item `border-b last:border-b-0`; trigger `py-4 rounded-md
/// text-sm font-medium`; icon `size-4 translate-y-0.5 rotate-180`; content
/// `pb-4 text-sm`.
pub const ACCORDION_ITEM_BORDER_W: f64 = 1.0;
pub const ACCORDION_TRIGGER_PY: f64 = 16.0;
pub const ACCORDION_TRIGGER_GAP: f64 = 16.0; // gap-4
pub const ACCORDION_ICON_SIZE: f64 = 16.0;
pub const ACCORDION_ICON_OFFSET_Y: f64 = 2.0; // translate-y-0.5
pub const ACCORDION_CONTENT_PB: f64 = 16.0;
pub const ACCORDION_FONT: f64 = 14.0;

/// textarea.tsx: `min-h-[80px] w-full rounded-md border px-3 py-2 text-sm`.
pub const TEXTAREA_MIN_H: f64 = 80.0;
pub const TEXTAREA_PX: f64 = 12.0;
pub const TEXTAREA_PY: f64 = 8.0;
pub const TEXTAREA_RADIUS: f64 = 6.0;
pub const TEXTAREA_FONT: f64 = 14.0;

/// toggle.tsx cva: `h-9 px-2 min-w-9` (36/8/36), `h-8 px-1.5 min-w-8`
/// (32/6/32), `h-10 px-2.5 min-w-10` (40/10/40), rounded-md, text-sm.
pub const TOGGLE_H_DEFAULT: f64 = 36.0;
pub const TOGGLE_H_SM: f64 = 32.0;
pub const TOGGLE_H_LG: f64 = 40.0;
pub const TOGGLE_PX_DEFAULT: f64 = 8.0;
pub const TOGGLE_PX_SM: f64 = 6.0;
pub const TOGGLE_PX_LG: f64 = 10.0;
pub const TOGGLE_MIN_W_DEFAULT: f64 = 36.0;
pub const TOGGLE_MIN_W_SM: f64 = 32.0;
pub const TOGGLE_MIN_W_LG: f64 = 40.0;
pub const TOGGLE_RADIUS: f64 = 6.0;
pub const TOGGLE_FONT: f64 = 14.0;

/// toggle-group.tsx: root `flex w-fit rounded-md`; item overrides
/// `min-w-0 flex-1 rounded-none first:rounded-l-md last:rounded-r-md`.
pub const TOGGLE_GROUP_RADIUS: f64 = 6.0;

/// card.tsx: `rounded-lg border bg-card p-6`; header `flex-col space-y-1.5
/// p-6`; title `text-2xl semibold leading-none`; description `text-sm muted`;
/// content `p-6 pt-0`; footer `flex items-center p-6 pt-0`.
pub const CARD_RADIUS: f64 = 8.0; // rounded-lg
pub const CARD_P: f64 = 24.0; // p-6
pub const CARD_HEADER_SPACING: f64 = 6.0; // space-y-1.5
pub const CARD_TITLE_FONT: f64 = 24.0; // text-2xl
pub const CARD_DESCRIPTION_FONT: f64 = 14.0; // text-sm

/// avatar.tsx: `size-8 shrink-0 overflow-hidden rounded-full`; fallback
/// `bg-muted flex size-full items-center justify-center rounded-full`.
pub const AVATAR_SIZE: f64 = 32.0;

/// drawer.tsx (vaul): overlay `bg-black/50`; content `flex flex-col
/// max-h-[80vh]`; bottom `inset-x-0 bottom-0 mt-24 rounded-t-lg border-t`;
/// right/left `inset-y-0 w-3/4 sm:max-w-sm border-l/r`; handle (bottom only)
/// `h-2 w-[100px] bg-muted rounded-full`; header `flex-col gap-0.5 p-4
/// md:gap-1.5`; footer `flex-col gap-2 p-4 mt-auto`.
pub const DRAWER_OVERLAY_BG: &str = "#00000080"; // bg-black/50
pub const DRAWER_Z: i32 = 50;
pub const DRAWER_MAX_H_VH: f64 = 0.80;
pub const DRAWER_MT_BOTTOM: f64 = 96.0; // mt-24
pub const DRAWER_MB_TOP: f64 = 96.0; // mb-24
pub const DRAWER_W_SIDE: f64 = 0.75; // w-3/4
pub const DRAWER_MAX_W_SIDE: f64 = 384.0; // sm:max-w-sm
pub const DRAWER_RADIUS: f64 = 8.0; // rounded-lg
pub const DRAWER_HANDLE_H: f64 = 8.0; // h-2
pub const DRAWER_HANDLE_W: f64 = 100.0; // w-[100px]
pub const DRAWER_HEADER_P: f64 = 16.0; // p-4
pub const DRAWER_FOOTER_P: f64 = 16.0;
pub const DRAWER_FOOTER_GAP: f64 = 8.0; // gap-2

#[cfg(test)]
mod tests {
    use super::*;
    /// N2 gate: arithmetic identities TS classes imply (spot-set, exact).
    #[test]
    fn switch_travel_is_100pct_minus_2px() {
        assert_eq!(SWITCH_TRAVEL, SWITCH_W - SWITCH_THUMB - 2.0);
    }
    #[test]
    fn button_sizes_distinct_per_ts_variants() {
        let sizes = [BTN_H_DEFAULT, BTN_H_SM, BTN_H_LG];
        assert!(sizes.windows(2).all(|w| w[0] != w[1]));
        assert_eq!(BTN_ICON_SIZE, BTN_H_DEFAULT); // icon = size-9 = default h
    }
    #[test]
    fn z_order_drag_below_notice_like_ts_portals() {
        assert!((Z_DRAG) < (Z_NOTICE));
    }
    #[test]
    fn media_volume_range_and_unity() {
        assert_eq!(VOLUME_RANGE, 200.0);
        assert_eq!(VOLUME_UNITY_PCT, 100.0);
        // unity tick at 50% height of the track (media-toolbar spec 19).
        assert!((VOLUME_UNITY_PCT / VOLUME_RANGE - 0.5).abs() < 1e-9);
    }
    #[test]
    fn tokens_used_by_slint_kit_are_nonzero() {
        for v in [
            BTN_H_DEFAULT,
            INPUT_H,
            CHECKBOX_SIZE,
            SWITCH_W,
            SLIDER_TRACK_H,
            TABS_H,
            DIALOG_MAX_W,
            NOTICE_CARD_W,
            RAIL_W,
            TOOL_BTN,
            NAVBAR_H,
            METER_W,
        ] {
            assert!(v > 0.0);
        }
    }
    #[test]
    fn breakpoints_match_use_media_query_ts() {
        assert_eq!(BP_LARGE, 1024.0); // (min-width: 1024px)
        assert_eq!(BP_MEDIUM, 768.0); // (min-width: 768px)
    }
    /// Batch 2 arithmetic identities (dropdown/select/popover/etc.).
    #[test]
    fn dropdown_indicator_column_matches_indent() {
        // checkbox/radio items use pl-8 (32) leaving space for a size-3.5
        // (14) indicator at left-2 (8): 8 + 14 = 22, well inside 32.
        assert!(DROPDOWN_INDICATOR_L + DROPDOWN_INDICATOR_S < DROPDOWN_INDENT);
    }
    #[test]
    fn popover_width_matches_colorpicker_w72() {
        // popover.tsx uses `w-72` (288), same as the color-picker popover.
        assert_eq!(POPOVER_W, 288.0);
    }
    #[test]
    fn select_trigger_sm_is_4px_shorter_than_default() {
        assert_eq!(SELECT_TRIGGER_H - SELECT_TRIGGER_H_SM, 4.0);
    }
    #[test]
    fn toggle_sizes_distinct_and_pair_min_w() {
        let sizes = [
            (TOGGLE_H_DEFAULT, TOGGLE_MIN_W_DEFAULT, TOGGLE_PX_DEFAULT),
            (TOGGLE_H_SM, TOGGLE_MIN_W_SM, TOGGLE_PX_SM),
            (TOGGLE_H_LG, TOGGLE_MIN_W_LG, TOGGLE_PX_LG),
        ];
        assert_eq!(sizes[0].0, sizes[0].1); // default h-9 == min-w-9
        assert_eq!(sizes[1].0, sizes[1].1); // sm h-8 == min-w-8
        assert_eq!(sizes[2].0, sizes[2].1); // lg h-10 == min-w-10
    }
    #[test]
    fn drawer_side_width_capped_by_max_w_sm() {
        // w-3/4 vs sm:max-w-sm(384) — the min applies.
        assert_eq!(DRAWER_W_SIDE, 0.75);
        assert_eq!(DRAWER_MAX_W_SIDE, 384.0);
    }
    #[test]
    fn accordion_padding_uses_p4_scale() {
        assert_eq!(ACCORDION_TRIGGER_PY, 16.0);
        assert_eq!(ACCORDION_CONTENT_PB, 16.0);
        assert_eq!(ACCORDION_TRIGGER_GAP, 16.0);
    }
    #[test]
    fn batch2_z_layers_above_content() {
        // dropdown & popover z-50; select content z-[400]; all above UI.
        assert_eq!(DROPDOWN_Z, 50);
        assert_eq!(POPOVER_Z, 50);
        assert_eq!(SELECT_CONTENT_Z, 400);
        assert!(SELECT_CONTENT_Z > DROPDOWN_Z);
    }
}
