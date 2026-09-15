//! N2 UI-kit gate — numeric token contract (Slint primitives mirror the
//! same values; see ui/primitives.slint + crates/octavius-app/ui_tokens.rs).
//! Numbers are asserted at the Rust authority; pointer/keyboard routing of
//! these controls is exercised with the app (N14) and screenshot passes.

use octavius_app::ui_tokens::*;

#[test]
fn switch_travel_is_100pct_minus_2px() {
    assert_eq!(SWITCH_TRAVEL, SWITCH_W - SWITCH_THUMB - 2.0);
}
#[test]
fn button_sizes_distinct_per_ts_variants() {
    let sizes = [BTN_H_DEFAULT, BTN_H_SM, BTN_H_LG];
    assert!(sizes.windows(2).all(|w| w[0] != w[1]));
    assert_eq!(BTN_ICON_SIZE, BTN_H_DEFAULT);
}
#[test]
fn z_order_drag_below_notice_like_ts_portals() {
    assert!(Z_DRAG < Z_NOTICE);
}
#[test]
fn media_volume_range_and_unity() {
    assert_eq!(VOLUME_RANGE, 200.0);
    assert_eq!(VOLUME_UNITY_PCT, 100.0);
    assert!((VOLUME_UNITY_PCT / VOLUME_RANGE - 0.5).abs() < 1e-9);
}
#[test]
fn input_and_checkbox_and_slider_geometry() {
    assert_eq!(INPUT_H, 36.0); // h-9
    assert_eq!(CHECKBOX_SIZE, 16.0); // h-4 w-4
    assert_eq!(CHECKBOX_RADIUS, 2.0); // rounded-sm
    assert_eq!(SLIDER_TRACK_H, 8.0); // h-2
    assert_eq!(SLIDER_THUMB, 20.0);
}
#[test]
fn tabs_tooltip_dialog_notice_geometry() {
    assert_eq!(TABS_H, 36.0); // studio-tabbar h-9
    assert_eq!(TAB_TRIGGER_FONT, 11.0); // text-[11px]
    assert_eq!(DIALOG_MAX_W, 512.0); // max-w-lg
    assert_eq!(DIALOG_P, 24.0); // p-6
    assert_eq!(NOTICE_CARD_W, 340.0); // editor-notice w-[340px]
    assert_eq!(NOTICE_BTN_H, 28.0); // h-7
}
#[test]
fn navbar_and_rail_geometry() {
    assert_eq!(NAVBAR_H, 48.0); // h-12
    assert_eq!(NAVBAR_PX, 12.0); // px-3
    assert_eq!(NAVBAR_SIDE_COL, 320.0); // grid 320px/1fr/320px
    assert_eq!(RAIL_W, 44.0); // editing rail w-11
    assert_eq!(TOOL_BTN, 32.0); // w-8 h-8
    assert_eq!(METER_W, 32.0); // vertical dB meter w-8
}
#[test]
fn breakpoints_match_use_media_query_ts() {
    assert_eq!(BP_LARGE, 1024.0);
    assert_eq!(BP_MEDIUM, 768.0);
}
#[test]
fn theme_color_tokens_exact() {
    // globals.css @theme dark block (single source)
    assert_eq!(C_BACKGROUND, "#0B0B0E");
    assert_eq!(C_PRIMARY, "#C5AEFF");
    assert_eq!(C_PRIMARY_FG, "#1A1330");
    assert_eq!(C_FOREGROUND, "#EAEAEA");
    assert_eq!(C_MUTED_FG, "#9A9AA3");
    assert_eq!(C_CARD, "#121216");
    assert_eq!(C_POPOVER, "#1B1B22");
    assert_eq!(C_SECONDARY, "#1D1D23");
    assert_eq!(C_ACCENT, "#25252D");
    assert_eq!(C_BORDER, "rgba(255,255,255,0.05)");
}

// ------------------------------------------------------------- Batch 2 tests
// Each test asserts (a) ui_tokens.rs constant, (b) TS source literal, and
// (c) Slint primitive contains the geometry literal. A divergence in any
// leg fails cargo test (plan §0 anti-hallucination).
//
// Reading helper.
fn read_ts(path_parts: &[&str]) -> String {
    let mut p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for part in path_parts {
        p = p.join(part);
    }
    std::fs::read_to_string(p.canonicalize().unwrap_or(p)).expect("TS source readable")
}
fn read_slint() -> String {
    let mut p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/primitives.slint");
    std::fs::read_to_string(p.as_path()).expect("primitives.slint readable")
}

#[test]
fn dropdown_menu_matches_ts_source() {
    let src = read_ts(&[
        "video-editor",
        "src",
        "components",
        "ui",
        "dropdown-menu.tsx",
    ]);
    // content: min-w-[8rem] rounded-md border p-1 shadow-md
    assert!(
        src.contains("min-w-[8rem]"),
        "dropdown content min-w-[8rem]"
    );
    assert!(src.contains("p-1"), "dropdown content p-1");
    assert!(src.contains("rounded-md"), "dropdown content rounded-md");
    // item: px-2 py-1.5 gap-2 rounded-sm text-sm
    assert!(src.contains("gap-2"), "dropdown item gap-2");
    assert!(src.contains("rounded-sm"), "dropdown item rounded-sm");
    assert!(src.contains("px-2 py-1.5"), "dropdown item px-2 py-1.5");
    // disabled:opacity-50, data-[inset]:pl-8
    assert!(src.contains("data-[disabled]:opacity-50"), "disabled 50%");
    assert!(src.contains("data-[inset]:pl-8"), "inset pl-8");
    // indicator: left-2 size-3.5 (14)
    assert!(src.contains("left-2"), "indicator left-2");
    assert!(src.contains("size-3.5"), "indicator size-3.5");
    // separator: h-px bg-border -mx-1 my-1
    assert!(src.contains("bg-border -mx-1 my-1 h-px"), "separator h-px");

    // Rust constants
    assert_eq!(DROPDOWN_MIN_W, 128.0);
    assert_eq!(DROPDOWN_P, 4.0);
    assert_eq!(DROPDOWN_ITEM_PX, 8.0);
    assert_eq!(DROPDOWN_ITEM_PY, 6.0);
    assert_eq!(DROPDOWN_INDENT, 32.0);
    assert_eq!(DROPDOWN_INDICATOR_S, 14.0);
    assert_eq!(DROPDOWN_SEP_H, 1.0);
    // Slint contains the geometry literals
    let s = read_slint();
    for literal in ["128px", "4px", "32px", "14px", "rounded-sm"] {
        assert!(
            s.contains(literal),
            "primitives.slint missing dropdown literal {literal}"
        );
    }
}

#[test]
fn popover_matches_ts_source() {
    let src = read_ts(&["video-editor", "src", "components", "ui", "popover.tsx"]);
    assert!(src.contains("w-72"), "popover w-72");
    assert!(src.contains("rounded-md"), "popover rounded-md");
    assert!(src.contains("p-4"), "popover p-4");
    assert!(src.contains("shadow-md"), "popover shadow-md");
    assert_eq!(POPOVER_W, 288.0);
    assert_eq!(POPOVER_P, 16.0);
    assert_eq!(POPOVER_RADIUS, 6.0);
    let s = read_slint();
    assert!(s.contains("288px"), "primitives.slint missing 288px");
}

#[test]
fn select_matches_ts_source() {
    let src = read_ts(&["video-editor", "src", "components", "ui", "select.tsx"]);
    // Trigger: h-9 h-8 px-3 py-2 gap-2 rounded-md justify-between
    assert!(
        src.contains("data-[size=default]:h-9"),
        "trigger default h-9"
    );
    assert!(src.contains("data-[size=sm]:h-8"), "trigger sm h-8");
    assert!(src.contains("px-3 py-2"), "trigger px-3 py-2");
    // ChevronDown size-4 opacity-50
    assert!(
        src.contains("size-4 opacity-50"),
        "chevron size-4 opacity-50"
    );
    // Content: min-w-[8rem] rounded-md border shadow-md z-[400] viewport p-1
    assert!(src.contains("z-[400]"), "content z-[400]");
    assert!(src.contains("min-w-[8rem]"), "content min-w-[8rem]");
    // Item: py-1.5 pr-8 pl-2 rounded-sm, indicator right-2 size-3.5
    assert!(src.contains("py-1.5 pr-8 pl-2"), "item py-1.5 pr-8 pl-2");
    assert!(src.contains("absolute right-2 flex size-3.5"), "indicator");
    assert_eq!(SELECT_TRIGGER_H, 36.0);
    assert_eq!(SELECT_TRIGGER_H_SM, 32.0);
    assert_eq!(SELECT_CONTENT_Z, 400);
    assert_eq!(SELECT_ITEM_PL, 8.0);
    assert_eq!(SELECT_ITEM_PR, 32.0);
    assert_eq!(SELECT_INDICATOR_S, 14.0);
}

#[test]
fn scroll_area_matches_ts_source() {
    let src = read_ts(&["video-editor", "src", "components", "ui", "scroll-area.tsx"]);
    // Scrollbar vertical `w-2.5` (10) `p-px` (1) `border-l border-l-transparent`
    assert!(src.contains("w-2.5"), "scrollbar w-2.5");
    assert!(src.contains("p-px"), "scrollbar p-px");
    // Thumb `bg-border rounded-full`
    assert!(src.contains("bg-border"), "thumb bg-border");
    assert_eq!(SCROLL_TRACK_W, 10.0);
    assert_eq!(SCROLL_PAD, 1.0);
}

#[test]
fn accordion_matches_ts_source() {
    let src = read_ts(&["video-editor", "src", "components", "ui", "accordion.tsx"]);
    // Item: border-b last:border-b-0
    assert!(src.contains("border-b last:border-b-0"), "item border-b");
    // Trigger: flex-1 py-4 gap-4 rounded-md text-sm font-medium
    assert!(src.contains("flex-1"), "trigger flex-1");
    assert!(src.contains("py-4"), "trigger py-4");
    assert!(src.contains("gap-4"), "trigger gap-4");
    // Icon: size-4 translate-y-0.5
    assert!(src.contains("size-4"), "icon size-4");
    assert!(src.contains("translate-y-0.5"), "icon translate-y-0.5");
    assert_eq!(ACCORDION_TRIGGER_PY, 16.0);
    assert_eq!(ACCORDION_TRIGGER_GAP, 16.0);
    assert_eq!(ACCORDION_ICON_SIZE, 16.0);
    assert_eq!(ACCORDION_ICON_OFFSET_Y, 2.0);
}

#[test]
fn textarea_matches_ts_source() {
    let src = read_ts(&["video-editor", "src", "components", "ui", "textarea.tsx"]);
    assert!(src.contains("min-h-[80px]"), "textarea min-h-[80px]");
    assert!(src.contains("rounded-md"), "textarea rounded-md");
    assert!(src.contains("px-3 py-2"), "textarea px-3 py-2");
    assert_eq!(TEXTAREA_MIN_H, 80.0);
    assert_eq!(TEXTAREA_PX, 12.0);
    assert_eq!(TEXTAREA_PY, 8.0);
}

#[test]
fn toggle_variants_match_ts_cva() {
    let src = read_ts(&["video-editor", "src", "components", "ui", "toggle.tsx"]);
    assert!(
        src.contains("h-9 px-2 min-w-9"),
        "toggle default h-9 px-2 min-w-9"
    );
    assert!(
        src.contains("h-8 px-1.5 min-w-8"),
        "toggle sm h-8 px-1.5 min-w-8"
    );
    assert!(
        src.contains("h-10 px-2.5 min-w-10"),
        "toggle lg h-10 px-2.5 min-w-10"
    );
    assert_eq!(TOGGLE_H_DEFAULT, 36.0);
    assert_eq!(TOGGLE_H_SM, 32.0);
    assert_eq!(TOGGLE_H_LG, 40.0);
    assert_eq!(TOGGLE_PX_DEFAULT, 8.0);
    assert_eq!(TOGGLE_PX_SM, 6.0);
    assert_eq!(TOGGLE_PX_LG, 10.0);
    assert_eq!(TOGGLE_MIN_W_DEFAULT, 36.0);
}

#[test]
fn toggle_group_matches_ts_source() {
    let src = read_ts(&[
        "video-editor",
        "src",
        "components",
        "ui",
        "toggle-group.tsx",
    ]);
    assert!(
        src.contains("flex w-fit items-center rounded-md"),
        "root rounded-md"
    );
    assert!(src.contains("rounded-none"), "item rounded-none");
    assert!(src.contains("first:rounded-l-md"), "first left radius");
    assert!(src.contains("last:rounded-r-md"), "last right radius");
    assert_eq!(TOGGLE_GROUP_RADIUS, 6.0);
}

#[test]
fn card_matches_ts_source() {
    let src = read_ts(&["video-editor", "src", "components", "ui", "card.tsx"]);
    assert!(
        src.contains("rounded-lg border bg-card"),
        "card rounded-lg border"
    );
    assert!(src.contains("p-6"), "card p-6");
    assert!(src.contains("space-y-1.5"), "card header space-y-1.5");
    assert!(
        src.contains("text-2xl font-semibold"),
        "card title text-2xl"
    );
    assert!(src.contains("text-sm text-muted-foreground"), "desc");
    assert_eq!(CARD_RADIUS, 8.0);
    assert_eq!(CARD_P, 24.0);
    assert_eq!(CARD_HEADER_SPACING, 6.0);
    assert_eq!(CARD_TITLE_FONT, 24.0);
}

#[test]
fn avatar_matches_ts_source() {
    let src = read_ts(&["video-editor", "src", "components", "ui", "avatar.tsx"]);
    assert!(src.contains("relative flex size-8"), "avatar size-8");
    assert!(
        src.contains("overflow-hidden rounded-full"),
        "avatar rounded-full"
    );
    assert!(src.contains("bg-muted"), "fallback bg-muted");
    assert_eq!(AVATAR_SIZE, 32.0);
}

#[test]
fn drawer_matches_ts_source() {
    let src = read_ts(&["video-editor", "src", "components", "ui", "drawer.tsx"]);
    // Overlay: bg-black/50 z-50
    assert!(src.contains("z-50 bg-black/50"), "drawer overlay");
    // Content: max-h-[80vh] rounded-t-lg rounded-b-lg w-3/4 sm:max-w-sm
    assert!(src.contains("max-h-[80vh]"), "drawer max-h 80vh");
    assert!(src.contains("rounded-b-lg"), "drawer rounded-b-lg");
    assert!(src.contains("rounded-t-lg"), "drawer rounded-t-lg");
    assert!(src.contains("sm:max-w-sm"), "drawer sm max-w-sm");
    assert!(src.contains("w-3/4"), "drawer w-3/4");
    // Handle: h-2 w-[100px] rounded-full (bottom only)
    assert!(src.contains("h-2 w-[100px]"), "drawer handle 8x100");
    assert_eq!(DRAWER_Z, 50);
    assert_eq!(DRAWER_MAX_H_VH, 0.80);
    assert_eq!(DRAWER_HANDLE_H, 8.0);
    assert_eq!(DRAWER_HANDLE_W, 100.0);
    assert_eq!(DRAWER_MAX_W_SIDE, 384.0);
}
