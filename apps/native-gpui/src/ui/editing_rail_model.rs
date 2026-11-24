//! Tests for the timeline editing rail.
//! Ground truth: `captures/react/S001_base.png` editing rail and
//! `timeline_view.rs` tool ordering.

#[cfg(test)]
mod tests {
    use crate::timeline_view::{RAIL_SEPARATOR_BEFORE, TOOL_GLYPHS, TOOL_IDS, TOOLS};
    use octavius_core::model::ActiveTool;

    #[test]
    fn rail_has_eight_tools_in_react_order() {
        assert_eq!(TOOLS.len(), 8);
        assert_eq!(TOOL_IDS.len(), 8);
        assert_eq!(TOOL_GLYPHS.len(), 8);
        assert_eq!(TOOLS[0], ActiveTool::Select);
        assert_eq!(TOOLS[3], ActiveTool::Razor);
        assert_eq!(TOOLS[7], ActiveTool::Text);
        assert_eq!(TOOL_GLYPHS[0], "↖");
        assert_eq!(TOOL_GLYPHS[7], "T");
    }

    #[test]
    fn separators_are_before_pen_and_hand() {
        assert_eq!(RAIL_SEPARATOR_BEFORE, [4, 6]);
    }
}
