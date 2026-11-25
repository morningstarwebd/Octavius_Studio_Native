    use super::*;

    #[test]
    fn text_edit_kinds_are_distinct() {
        assert_ne!(TextEdit::Format(0, 0), TextEdit::Format(2, 0));
        assert_ne!(TextEdit::Preset("Title"), TextEdit::Preset("Body"));
        assert_eq!(CASE_LABEL, "As Typed");
    }

    #[test]
    fn style_glyphs_map_to_four_distinct_format_edits() {
        use serde_json::json;
        let ids = vec!["c1".to_string()];
        let mut details = std::collections::HashMap::new();
        details.insert("c1".to_string(), json!({}));
        for (index, key, expected) in [
            (0, "fontWeight", json!("700")),
            (1, "fontStyle", json!("italic")),
            (2, "textDecoration", json!("underline")),
            (3, "textDecoration", json!("line-through")),
        ] {
            let commands = commands_for_edit(style_glyph_edit(index), &ids, &details);
            assert_eq!(commands.len(), 1, "glyph {index}");
            let wire = serde_json::to_value(&commands[0]).unwrap();
            assert_eq!(wire["payload"]["details"][key], expected, "glyph {index}");
        }
        // The 4th align glyph is intentionally inert.
        assert!(commands_for_edit(TextEdit::Format(2, 3), &ids, &details).is_empty());
        assert!(commands_for_edit(TextEdit::Toggle("Fill", false), &ids, &details).is_empty());
    }
