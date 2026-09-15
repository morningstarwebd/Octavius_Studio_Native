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

fn quoted_values(src: &str, key: &str, quote: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0usize;
    while let Some(found) = src[start..].find(key) {
        let after = start + found + key.len();
        let Some(open) = src[after..].find(quote) else {
            break;
        };
        let value_start = after + open + quote.len_utf8();
        let Some(close) = src[value_start..].find(quote) else {
            break;
        };
        let value_end = value_start + close;
        out.push(src[value_start..value_end].to_string());
        start = value_end + quote.len_utf8();
    }
    out
}

fn ordered_contains(src: &str, needles: &[&str]) {
    let mut pos = 0usize;
    for needle in needles {
        let found = src[pos..]
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle:?} after position {pos}"));
        pos += found + needle.len();
    }
}

fn quoted_values_between(
    src: &str,
    start_marker: &str,
    end_marker: &str,
    key: &str,
    quote: char,
) -> Vec<String> {
    let start = src.find(start_marker).expect("start marker") + start_marker.len();
    let end = if end_marker.is_empty() {
        src.len()
    } else {
        start + src[start..].find(end_marker).expect("end marker")
    };
    quoted_values(&src[start..end], key, quote)
}

fn rounded_rect(x: i32, y: i32, w: i32, h: i32, r: i32) -> String {
    let right = x + w;
    let bottom = y + h;
    format!(
        "M {} {y} H {} A {r} {r} 0 0 1 {right} {} V {} A {r} {r} 0 0 1 {} {bottom} H {} A {r} {r} 0 0 1 {x} {} V {} A {r} {r} 0 0 1 {} {y} Z",
        x + r,
        right - r,
        y + r,
        bottom - r,
        right - r,
        x + r,
                bottom - r,
        y + r,
        x + r
    )
}

fn circle(cx: i32, cy: i32, r: i32) -> String {
    format!(
        "M {} {cy} A {r} {r} 0 1 0 {} 0 A {r} {r} 0 1 0 -{} 0",
        cx - r,
        r * 2,
        r * 2
    )
}

#[test]
fn editing_tool_icons_match_ts_order_and_lucide_data() {
    let ts = read(&[
        "video-editor",
        "src",
        "features",
        "editor",
        "editing-toolbar.tsx",
    ]);
    ordered_contains(
        &ts,
        &[
            "id: \"select\", icon: <MousePointer2",
            "id: \"trackSelect\", icon: <List",
            "id: \"rippleEdit\", icon: <ArrowRightLeft",
            "id: \"razor\", icon: <Scissors",
            "id: \"pen\", icon: <Pen",
            "id: \"rectangle\", icon: <Square",
            "id: \"hand\", icon: <Hand",
            "id: \"text\", icon: <Type",
        ],
    );

    let slint = read(&["video-editor-native", "ui", "icons.slint"]);
    let lucide_dir = "video-editor/node_modules/lucide-react/dist/esm/icons";
    for (file, needle) in [
        ("mouse-pointer-2.js", "select"),
        ("list.js", "trackSelect"),
        ("arrow-right-left.js", "rippleEdit"),
        ("scissors.js", "razor"),
        ("pen.js", "pen"),
        ("type.js", "text"),
    ] {
        let src = read(&[lucide_dir, file]);
        for d in quoted_values(&src, "d: ", '"') {
            assert!(slint.contains(&d), "Lucide {needle} path not ported: {d}");
        }
    }

    assert!(slint.contains(&rounded_rect(3, 3, 18, 18, 2)));
    assert!(slint.contains(&circle(6, 6, 3)));
    assert!(slint.contains(&circle(6, 18, 3)));
}

#[test]
fn media_toolbar_icons_match_ts_order_and_lucide_data() {
    let ts = read(&[
        "video-editor",
        "src",
        "features",
        "editor",
        "media-toolbar.tsx",
    ]);
    ordered_contains(
        &ts,
        &[
            "icon={<Upload className=\"w-3.5 h-3.5\" />}",
            "icon={<Type className=\"w-3.5 h-3.5\" />}",
            "icon={<VideoIcon className=\"w-3.5 h-3.5\" />}",
            "icon={<CaptionsIcon className=\"w-3.5 h-3.5\" />}",
            "icon={<ImageIcon className=\"w-3.5 h-3.5\" />}",
            "icon={<Music className=\"w-3.5 h-3.5\" />}",
            "icon={<Camera className=\"w-3.5 h-3.5\" />}",
            "icon={\n                  currentVolume === 0",
        ],
    );

    let slint = read(&["video-editor-native", "ui", "icons.slint"]);
    let lucide_dir = "video-editor/node_modules/lucide-react/dist/esm/icons";
    for file in [
        "upload.js",
        "type.js",
        "video.js",
        "captions.js",
        "image.js",
        "music.js",
        "camera.js",
        "volume-2.js",
        "volume-1.js",
        "volume-x.js",
        "audio-waveform.js",
    ] {
        let src = read(&[lucide_dir, file]);
        for d in quoted_values(&src, "d: ", '"') {
            assert!(slint.contains(&d), "Lucide {file} path not ported: {d}");
        }
    }

    assert!(slint.contains(&rounded_rect(3, 5, 18, 14, 2)));
    assert!(slint.contains(&rounded_rect(2, 6, 14, 12, 2)));
    assert!(slint.contains(&circle(12, 13, 3)));
    assert!(slint.contains(&circle(6, 18, 3)));
    assert!(slint.contains(&circle(18, 16, 3)));
}

#[test]
fn navbar_and_logo_icons_match_ts_vector_data() {
    let icons = read(&["video-editor", "src", "components", "shared", "icons.tsx"]);
    let slint = read(&["video-editor-native", "ui", "icons.slint"]);
    let redo = quoted_values_between(&icons, "redo: (", "shapes: ", "d=", '"');
    let undo = quoted_values_between(&icons, "undo: (", "warning: ", "d=", '"');
    assert_eq!(redo.len(), 1);
    assert_eq!(undo.len(), 1);
    assert!(
        slint.contains(&redo[0]),
        "redo path not ported\nlen {}\nfirst100 {}\nlast100 {}",
        redo[0].len(),
        &redo[0][0..100],
        &redo[0][redo[0].len() - 100..]
    );
    assert!(slint.contains(&undo[0]), "undo path not ported");

    let logos = read(&["video-editor", "src", "components", "shared", "logos.tsx"]);
    let logo_paths = quoted_values_between(&logos, "editor: (", "user: User", "d=", '"');
    assert_eq!(logo_paths.len(), 1);
    assert!(slint.contains(&logo_paths[0]));
    assert!(slint.contains(&rounded_rect(3, 3, 18, 18, 3)));
    assert!(slint.contains(&circle(17, 15, 3)));
}

#[test]
fn icon_registry_has_no_stub_paths() {
    let slint = read(&["video-editor-native", "ui", "icons.slint"]);
    assert!(!slint.contains("TODO"));
    assert!(!slint.contains("placeholder"));
    for name in [
        "\"select\"",
        "\"trackSelect\"",
        "\"rippleEdit\"",
        "\"razor\"",
        "\"pen\"",
        "\"rectangle\"",
        "\"hand\"",
        "\"text\"",
        "\"upload\"",
        "\"video\"",
        "\"captions\"",
        "\"image\"",
        "\"music\"",
        "\"camera\"",
        "\"volume-2\"",
        "\"volume-1\"",
        "\"volume-x\"",
        "\"audio-waveform\"",
        "\"pencil\"",
    ] {
        assert!(slint.contains(name), "missing icon key {name}");
    }
}

#[test]
fn vector_icons_replace_text_glyph_placeholders_in_current_shell() {
    let navbar = read(&["video-editor-native", "ui", "navbar.slint"]);
    let toolbars = read(&["video-editor-native", "ui", "toolbars.slint"]);
    assert!(navbar.contains("icons.slint"));
    assert!(toolbars.contains("icons.slint"));
    assert!(navbar.contains("EditorLogo {"));
    assert!(navbar.contains("IconUndo {"));
    assert!(navbar.contains("IconRedo {"));
    assert!(navbar.contains("AppIcon {"));
    assert!(toolbars.contains("AppIcon {"));
    for glyph in ["\"↩\"", "\"↪\"", "\"✎\"", "\"▾\""] {
        assert!(!navbar.contains(glyph), "text glyph remains: {glyph}");
    }
}
