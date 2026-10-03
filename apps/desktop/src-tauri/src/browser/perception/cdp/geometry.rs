//! Where an element currently is.
//!
//! The rule this module exists to enforce:
//!
//! ```text
//! semantics decide WHAT to act on
//! geometry says WHERE it is, right now
//! ```
//!
//! `PageModel` deliberately carries `bounds: None`. A rectangle recorded during
//! perception goes stale the moment the page scrolls or navigates, and a stale
//! rectangle is a click on whatever happens to be underneath. So geometry is
//! resolved from a **fresh** `DOM.getBoxModel` immediately before actuation,
//! and [`GeometryResolver`] makes staleness detectable rather than silent.

use crate::browser::perception::model::Bounds;

use super::correlation::Correlation;

/// Viewport state, from `Runtime.evaluate`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Viewport {
    /// `window.scrollY`, document pixels.
    pub scroll_y: f64,
    /// `document.documentElement.scrollHeight`.
    pub scroll_height: f64,
    /// `window.innerHeight`, the visible height in CSS pixels.
    pub inner_height: f64,
    /// `window.innerWidth`, the visible width in CSS pixels.
    pub inner_width: f64,
}

impl Viewport {
    pub fn at_bottom(&self) -> bool {
        // One pixel of slack: fractional layout heights routinely leave the
        // last scroll a fraction short of `scrollHeight`.
        self.scroll_y + self.inner_height >= self.scroll_height - 1.0
    }

    /// Is a viewport-relative point anywhere clickable?
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= 0.0 && y >= 0.0 && x <= self.inner_width && y <= self.inner_height
    }
}

/// A rectangle in viewport CSS pixels, which is what
/// `Input.dispatchMouseEvent` expects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The border and content boxes from `DOM.getBoxModel`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxModel {
    pub border: Rect,
    pub content: Rect,
}

/// A rectangle plus the action it was measured against.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedGeometry {
    pub bounds: Bounds,
    /// The action counter at measurement time.
    pub action_seq: u64,
}

/// Tracks which action each measurement belongs to.
///
/// After every consequential action the counter moves, which makes every
/// previously resolved rectangle stale by construction. That is the mechanism
/// behind "never assume a click worked": the next observation is mandatory,
/// because the geometry that justified the last one no longer applies.
#[derive(Debug, Clone, Default)]
pub struct GeometryResolver {
    actions: u64,
}

impl GeometryResolver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record that an action was dispatched.
    pub fn note_action(&mut self) -> u64 {
        self.actions += 1;
        self.actions
    }

    pub fn action_seq(&self) -> u64 {
        self.actions
    }

    /// Is this measurement still valid?
    pub fn is_stale(&self, resolved: &ResolvedGeometry) -> bool {
        resolved.action_seq != self.actions
    }

    /// Resolve a ref to fresh geometry.
    ///
    /// Returns `None` when the ref was never perceived, when CDP gave no box, or
    /// when the element lies outside the viewport. A click is never dispatched
    /// against a rectangle we could not justify.
    pub fn resolve(
        &self,
        r#ref: &str,
        correlation: &Correlation,
        box_model_json: &str,
        viewport: &Viewport,
    ) -> Option<ResolvedGeometry> {
        let correlated = correlation.resolve(r#ref)?;
        // Correlation is what proves the ref was perceived. Without it there is
        // nothing to resolve, however well-formed the payload is.
        debug_assert_eq!(&correlated.r#ref, r#ref);

        let model = parse_box_model(box_model_json)?;
        let bounds = bounds_for(model.border, viewport)?;
        Some(ResolvedGeometry {
            bounds,
            action_seq: self.actions,
        })
    }

    /// Resolve several refs from one `DOM.getBoxModel` batch keyed by ref.
    pub fn resolve_all(
        &self,
        refs: &[String],
        correlation: &Correlation,
        box_models: &std::collections::HashMap<String, String>,
        viewport: &Viewport,
    ) -> Vec<(String, ResolvedGeometry)> {
        refs.iter()
            .filter_map(|r#ref| {
                let json = box_models.get(r#ref)?;
                let resolved = self.resolve(r#ref, correlation, json, viewport)?;
                Some((r#ref.clone(), resolved))
            })
            .collect()
    }
}

/// Turn a rectangle into model bounds, or `None` if it is not clickable.
pub fn bounds_for(rect: Rect, viewport: &Viewport) -> Option<Bounds> {
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width <= 0.0
        || rect.height <= 0.0
    {
        return None;
    }
    // Off-screen geometry is not an error, it is a scroll instruction. Returning
    // a centre outside the viewport would produce a click on the wrong element.
    if viewport.inner_height > 0.0
        && (rect.y + rect.height < 0.0 || rect.y > viewport.inner_height)
    {
        return None;
    }
    if rect.x < 0.0 {
        return None;
    }

    Some(super::ax::bounds_from_rect(
        rect.x,
        rect.y,
        rect.width,
        rect.height,
    )?)
}

/// Parse a `DOM.getBoxModel` response.
///
/// Quads arrive as eight numbers, four corners. The box is recovered from
/// their extent rather than by assuming corner order, because the order has
/// changed across CDP versions and a wrong assumption silently shifts the
/// click by the box's own dimensions.
pub fn parse_box_model(json: &str) -> Option<BoxModel> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let model = value.get("model").unwrap_or(&value);
    let border = quad_to_rect(model.get("border"))?;
    let content = quad_to_rect(model.get("content")).unwrap_or(border);
    Some(BoxModel { border, content })
}

fn quad_to_rect(raw: Option<&serde_json::Value>) -> Option<Rect> {
    let numbers = raw?.as_array()?;
    if numbers.len() < 4 {
        return None;
    }
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for point in numbers.chunks(2) {
        if point.len() < 2 {
            return None;
        }
        xs.push(point[0].as_f64()?);
        ys.push(point[1].as_f64()?);
    }
    let min_x = xs.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    Some(Rect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}

/// The click point for a resolved rectangle: its centre, asserted to be inside.
pub fn click_point(resolved: &ResolvedGeometry) -> Option<(i64, i64)> {
    if !resolved.bounds.centre_is_inside() {
        return None;
    }
    Some((
        resolved.bounds.center_x.round() as i64,
        resolved.bounds.center_y.round() as i64,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::cdp::ax::{translate, TranslateOptions};
    use crate::browser::perception::cdp::ax_extract::parse_ax_tree;
    use crate::browser::perception::cdp::correlation::correlate;
    use crate::browser::perception::cdp::dom::parse_document;

    fn viewport() -> Viewport {
        Viewport {
            scroll_y: 0.0,
            scroll_height: 4000.0,
            inner_height: 800.0,
            inner_width: 1200.0,
        }
    }

    fn correlation_for(ax_json: &str, dom_json: &str) -> Correlation {
        let ax = parse_ax_tree(ax_json).unwrap();
        let dom = parse_document(dom_json).unwrap();
        let translation = translate(
            &ax,
            &TranslateOptions {
                dom_hints: dom.hints(),
                ..Default::default()
            },
        );
        correlate(
            &translation.interactive,
            &translation.candidates,
            &ax,
            &dom,
        )
    }

    fn quad(x: f64, y: f64, w: f64, h: f64) -> String {
        let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        let mut out = String::from("[");
        for (index, point) in corners.iter().enumerate() {
            if index > 0 {
                out.push_str(",");
            }
            out.push_str(&point.0.to_string());
            out.push_str(",");
            out.push_str(&point.1.to_string());
        }
        out.push_str("]");
        out
    }

    fn box_json(x: f64, y: f64, w: f64, h: f64) -> String {
        let border = quad(x, y, w, h);
        let content = quad(x, y, w, h);
        format!("{{\"model\":{{\"border\":{border},\"content\":{content},\"width\":{w},\"height\":{h}}}}}")
    }

    #[test]
    fn parses_a_border_quad_into_a_rect() {
        let model = parse_box_model(&box_json(100.0, 200.0, 92.0, 34.0)).unwrap();
        assert_eq!(model.border.x, 100.0);
        assert_eq!(model.border.y, 200.0);
        assert_eq!(model.border.width, 92.0);
        assert_eq!(model.border.height, 34.0);
    }

    /// Quad corner order has varied across CDP versions. Recovering the extent
    /// makes a rotated or reordered quad give the same rectangle.
    #[test]
    fn quad_extent_is_order_independent() {
        let reordered = r##"{"model":{"border":[200,300,292,300,292,334,200,334],"width":92,"height":34}}"##;
        let model = parse_box_model(reordered).unwrap();
        assert_eq!(model.border.x, 200.0);
        assert_eq!(model.border.y, 300.0);
        assert_eq!(model.border.width, 92.0);
        assert_eq!(model.border.height, 34.0);
    }

    #[test]
    fn content_falls_back_to_the_border_box() {
        let json = r##"{"model":{"border":[0,0,10,0,10,10,0,10]}}"##;
        let model = parse_box_model(json).unwrap();
        assert_eq!(model.content, model.border);
    }

    #[test]
    fn rejects_malformed_boxes() {
        assert!(parse_box_model("nope").is_none());
        assert!(parse_box_model(r##"{"model":{}}"##).is_none());
        assert!(parse_box_model(r##"{"model":{"border":[1,2]}}"##).is_none());
        assert!(parse_box_model(r##"{"model":{"border":["a","b","c","d"]}}"##).is_none());
    }

    #[test]
    fn resolves_a_fresh_box_for_a_perceived_ref() {
        let correlation = correlation_for(
            r##"{"nodes":[{"nodeId":"1","role":"button","name":"Download","backendDOMNodeId":20}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":20,"backendNodeId":20,"nodeType":1,"nodeName":"BUTTON"}]}}"##,
        );
        let resolver = GeometryResolver::new();
        let resolved = resolver
            .resolve("e1", &correlation, &box_json(742.0, 481.0, 92.0, 34.0), &viewport())
            .expect("resolved");
        assert_eq!(resolved.bounds.x, 742.0);
        assert_eq!(resolved.bounds.center_x, 788.0);
        assert_eq!(resolved.bounds.center_y, 498.0);
        assert!(resolved.bounds.centre_is_inside());
        assert_eq!(click_point(&resolved), Some((788, 498)));
    }

    /// An unperceived ref gets no geometry, however valid the payload.
    #[test]
    fn an_invented_ref_gets_no_geometry() {
        let correlation = correlation_for(
            r##"{"nodes":[{"nodeId":"1","role":"button","name":"Go","backendDOMNodeId":20}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":20,"backendNodeId":20,"nodeType":1,"nodeName":"BUTTON"}]}}"##,
        );
        let resolver = GeometryResolver::new();
        assert!(resolver
            .resolve("e7", &correlation, &box_json(0.0, 0.0, 50.0, 20.0), &viewport())
            .is_none());
    }

    #[test]
    fn off_screen_elements_get_no_click_point() {
        let correlation = correlation_for(
            r##"{"nodes":[{"nodeId":"1","role":"button","name":"Far below","backendDOMNodeId":20}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":20,"backendNodeId":20,"nodeType":1,"nodeName":"BUTTON"}]}}"##,
        );
        let resolver = GeometryResolver::new();
        assert!(
            resolver
                .resolve("e1", &correlation, &box_json(0.0, 3000.0, 100.0, 40.0), &viewport())
                .is_none(),
            "a rect below the fold must not be clicked"
        );
    }

    #[test]
    fn zero_sized_boxes_are_rejected() {
        assert!(bounds_for(Rect { x: 0.0, y: 0.0, width: 0.0, height: 10.0 }, &viewport()).is_none());
        assert!(bounds_for(Rect { x: 0.0, y: 0.0, width: 10.0, height: 0.0 }, &viewport()).is_none());
        assert!(bounds_for(Rect { x: f64::NAN, y: 0.0, width: 10.0, height: 10.0 }, &viewport()).is_none());
    }

    /// The staleness contract. Rectangles are valid only for the action they
    /// were measured against.
    #[test]
    fn any_action_makes_earlier_geometry_stale() {
        let correlation = correlation_for(
            r##"{"nodes":[{"nodeId":"1","role":"button","name":"Go","backendDOMNodeId":20}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":20,"backendNodeId":20,"nodeType":1,"nodeName":"BUTTON"}]}}"##,
        );
        let mut resolver = GeometryResolver::new();
        let resolved = resolver
            .resolve("e1", &correlation, &box_json(10.0, 20.0, 50.0, 20.0), &viewport())
            .unwrap();
        assert!(!resolver.is_stale(&resolved));

        resolver.note_action();
        assert!(
            resolver.is_stale(&resolved),
            "a click invalidates the rectangle that justified it"
        );
    }

    #[test]
    fn action_counter_advances_monotonically() {
        let mut resolver = GeometryResolver::new();
        assert_eq!(resolver.action_seq(), 0);
        assert_eq!(resolver.note_action(), 1);
        assert_eq!(resolver.note_action(), 2);
    }

    #[test]
    fn batches_resolve_only_perceived_and_present_refs() {
        let correlation = correlation_for(
            r##"{"nodes":[
                 {"nodeId":"1","role":"button","name":"A","backendDOMNodeId":10},
                 {"nodeId":"2","role":"button","name":"B","backendDOMNodeId":11}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":10,"backendNodeId":10,"nodeType":1,"nodeName":"BUTTON"},
                 {"nodeId":11,"backendNodeId":11,"nodeType":1,"nodeName":"BUTTON"}]}}"##,
        );
        let mut boxes = std::collections::HashMap::new();
        boxes.insert("e1".to_string(), box_json(0.0, 0.0, 50.0, 20.0));
        // e2 is perceived but has no box in this batch.
        let resolver = GeometryResolver::new();
        let resolved = resolver.resolve_all(
            &["e1".to_string(), "e2".to_string()],
            &correlation,
            &boxes,
            &viewport(),
        );
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].0, "e1");
    }

    #[test]
    fn viewport_reports_the_bottom_of_the_document() {
        let mut v = Viewport { scroll_y: 0.0, scroll_height: 1000.0, inner_height: 800.0, inner_width: 1200.0 };
        assert!(!v.at_bottom());
        v.scroll_y = 200.0;
        assert!(v.at_bottom());
    }

    #[test]
    fn a_fractional_last_scroll_still_counts_as_the_bottom() {
        let v = Viewport { scroll_y: 199.5, scroll_height: 1000.0, inner_height: 800.0, inner_width: 1200.0 };
        assert!(v.at_bottom(), "fractional layout heights must not read as mid-page");
    }
}
