//! N2 color-picker geometry contract, extracted from the actual TS/CSS sources.

fn repo_file(parts: &[&str]) -> std::path::PathBuf {
    let mut path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for part in parts {
        path = path.join(part);
    }
    path.canonicalize().unwrap_or(path)
}

fn read(parts: &[&str]) -> String {
    std::fs::read_to_string(repo_file(parts)).expect("source file")
}

#[test]
fn color_picker_css_and_component_sizes_are_exact() {
    let css = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "colorpicker.css",
    ]);
    let panel = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "color-panel",
        "index.tsx",
    ]);
    let board = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "color-panel",
        "board.tsx",
    ]);
    let alpha = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "color-panel",
        "alpha.tsx",
    ]);
    let ribbon = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "color-panel",
        "ribbon.tsx",
    ]);
    let popover = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "popover.tsx",
    ]);
    let solid = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "solid",
        "index.tsx",
    ]);
    let tabs = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "tabs.tsx",
    ]);

    assert!(css.contains("height: 74px")); // gradient-result
    assert!(board.contains("width: 14px"));
    assert!(board.contains("height: 14px"));
    assert!(board.contains("border: solid 2px #ffffff"));
    assert!(board.contains("height: `${154}px`"));
    assert!(alpha.contains("height: 14px"));
    assert!(alpha.contains("background-size: 100%, 6px"));
    assert!(ribbon.contains("background: white") || ribbon.contains("backgroundColor"));
    assert!(panel.contains("h-2.5")); // ribbon and alpha track height (10px)
    assert!(panel.contains("gap-4")); // panel/input gap (16px)
    assert!(solid.contains("flex flex-col gap-4"));
    assert!(popover.contains("w-72")); // 288px
    assert!(popover.contains("p-4")); // 16px
    assert!(popover.contains("rounded-md")); // 6px via globals --radius
    assert!(tabs.contains("h-10")); // 40px tabs
    assert!(tabs.contains("rounded-md")); // tab list 6px
    assert!(tabs.contains("rounded-sm")); // trigger 4px
    assert!(tabs.contains("px-3 py-1.5"));
}

#[test]
fn slint_color_picker_mirrors_exact_token_constants() {
    use octavius_app::color_picker_tokens as t;
    assert_eq!(t::BOARD_H, 154.0);
    assert_eq!(t::POINTER_D, 14.0);
    assert_eq!(t::POINTER_BORDER, 2.0);
    assert_eq!(t::TRACK_H, 10.0); // h-2.5
    assert_eq!(t::PANEL_GAP, 4.0); // gap-1 in track container
    assert_eq!(t::INPUT_GAP, 16.0); // flex-col gap-4 / board margin
    assert_eq!(t::TRACK_RADIUS, 4.0); // rounded-4
    assert_eq!(t::CHECKER, 6.0); // background-size 6px
    assert_eq!(t::POPOVER_W, 288.0); // w-72
    assert_eq!(t::POPOVER_P, 16.0); // p-4
    assert_eq!(t::POPOVER_RADIUS, 6.0); // rounded-md (globals)
    assert_eq!(t::TAB_H, 40.0); // h-10
    assert_eq!(t::TAB_P, 4.0); // p-1
    assert_eq!(t::TAB_RADIUS, 6.0); // rounded-md
    assert_eq!(t::TAB_TRIGGER_RADIUS, 4.0); // rounded-sm
    assert_eq!(t::TAB_TRIGGER_PX, 12.0); // px-3
    assert_eq!(t::TAB_TRIGGER_PY, 6.0); // py-1.5
    assert_eq!(t::INPUT_H, 36.0); // h-9

    let slint = read(&["video-editor-native", "ui", "color-picker.slint"]);
    for literal in [
        "154px", "14px", "10px", "4px", "16px", "6px", "288px", "40px", "36px",
    ] {
        assert!(slint.contains(literal), "missing size literal {literal}");
    }
}

/// N2 batch 2 — gradient-panel visual. Every literal is read straight from
/// colorpicker.css + gradient-panel/index.tsx + gradient-panel/Markers.tsx.
/// A Slint file that fails to include the same literal (in px form) fails
/// the assertion, so `slint color-picker.slint` cannot drift from the
/// React reference.
#[test]
fn gradient_panel_css_and_markers_are_exact() {
    use octavius_app::color_picker_tokens as t;
    let css = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "colorpicker.css",
    ]);
    let markers = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "gradient-panel",
        "Markers.tsx",
    ]);
    let panel = read(&[
        "video-editor",
        "src",
        "components",
        "color-picker",
        "gradient-panel",
        "index.tsx",
    ]);
    // colorpicker.css .gradient-result 74px, radius 6px, font 16px
    assert!(css.contains(".gradient-result"));
    assert!(css.contains("height: 74px"));
    assert!(css.contains("border-radius: 6px"));
    assert!(css.contains("font-size: 16px"));
    // .gradient-mode 32×32, top 20 left 16, border 2, radius 0.15em
    assert!(css.contains(".gradient-mode"));
    assert!(css.contains("height: 32px"));
    assert!(css.contains("width: 32px"));
    assert!(css.contains("top: 20px"));
    assert!(css.contains("left: 16px"));
    assert!(css.contains("border: 2px solid white"));
    assert!(css.contains("border-radius: 0.15em"));
    // .gradient-angle 0.35em; child line 2px h, 2em w, transform-origin left
    assert!(css.contains(".gradient-angle"));
    assert!(css.contains("height: 0.35em"));
    assert!(css.contains("width: 0.35em"));
    assert!(css.contains("height: 2px"));
    assert!(css.contains("width: 2em"));
    // .gradient-pos 5em×5em; children 15×15, dot 5×5
    assert!(css.contains(".gradient-pos"));
    assert!(css.contains("height: 5em"));
    assert!(css.contains("width: 5em"));
    assert!(css.contains("height: 15px"));
    assert!(css.contains("width: 15px"));
    assert!(css.contains("height: 5px"));
    assert!(css.contains("width: 5px"));
    // Markers.tsx: stop preview 10px rounded 6, checker 8px; markers 14,
    // border 2 (3 active) white, margin -11 / -7, checker 4.
    assert!(markers.contains("height: 10px"));
    assert!(markers.contains("border-radius: 6px"));
    assert!(markers.contains("background-size: 8px"));
    assert!(markers.contains("height: 14px"));
    assert!(markers.contains("width: 14px"));
    assert!(markers.contains("margin: -11px 0 0 -7px"));
    assert!(markers.contains("borderWidth: isActive ? 3 : 2"));
    assert!(markers.contains("background-size: 4px"));
    // GradientPanel outer container `gap: 16px`.
    assert!(panel.contains("gap: 16px"));

    // Rust constants match.
    assert_eq!(t::GRAD_RESULT_H, 74.0);
    assert_eq!(t::GRAD_RESULT_RADIUS, 6.0);
    assert_eq!(t::GRAD_RESULT_FONT, 16.0);
    assert_eq!(t::GRAD_MODE_SIZE, 32.0);
    assert_eq!(t::GRAD_MODE_TOP, 20.0);
    assert_eq!(t::GRAD_MODE_LEFT, 16.0);
    assert_eq!(t::GRAD_MODE_BORDER, 2.0);
    assert_eq!(t::GRAD_MODE_RADIUS, 2.4);
    assert_eq!(t::GRAD_MODE_OPACITY, 0.25);
    assert_eq!(t::GRAD_MODE_LINE_H, 2.0);
    assert_eq!(t::GRAD_ANGLE_DOT, 5.6);
    assert_eq!(t::GRAD_ANGLE_LINE_H, 2.0);
    assert_eq!(t::GRAD_ANGLE_LINE_W, 32.0);
    assert_eq!(t::GRAD_POS_SIZE, 80.0);
    assert_eq!(t::GRAD_POS_CELL, 15.0);
    assert_eq!(t::GRAD_POS_CELL_BORDER, 2.0);
    assert_eq!(t::GRAD_POS_DOT, 5.0);
    assert_eq!(t::GRAD_PANEL_GAP, 16.0);
    assert_eq!(t::GRAD_STOP_PREVIEW_H, 10.0);
    assert_eq!(t::GRAD_STOP_PREVIEW_RADIUS, 6.0);
    assert_eq!(t::GRAD_STOP_CHECKER, 8.0);
    assert_eq!(t::GRAD_MARKER_SIZE, 14.0);
    assert_eq!(t::GRAD_MARKER_BORDER, 2.0);
    assert_eq!(t::GRAD_MARKER_BORDER_ACTIVE, 3.0);
    assert_eq!(t::GRAD_MARKER_MARGIN_TOP, -11.0);
    assert_eq!(t::GRAD_MARKER_MARGIN_LEFT, -7.0);
    assert_eq!(t::GRAD_MARKER_CHECKER, 4.0);

    // Slint file contains the same literals.
    let slint = read(&["video-editor-native", "ui", "color-picker.slint"]);
    for literal in [
        "74px", "6px", "32px", "20px", "16px", "2px", "2.4px", "5.6px", "80px", "15px", "10px",
        "14px",
    ] {
        assert!(
            slint.contains(literal),
            "color-picker.slint missing gradient literal {literal}"
        );
    }
}
