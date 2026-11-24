//! Transitions panel implementation matching React's AdoptedTransitionBrowser.
//! Grouped plain list in exact order: DISSOLVE, WIPE, LIGHTS, GRUNGE, TRANSFORMERS, IMMERSIVE.

use gpui::*;
use crate::bridge::BridgeEntity;
use crate::design_tokens;

pub struct TransitionItem {
    pub name: &'static str,
    pub group: &'static str,
    pub badge: Option<&'static str>,
    pub id: &'static str,
}

pub const TRANSITIONS: &[TransitionItem] = &[
    // DISSOLVE (17)
    TransitionItem { name: "Cross Dissolve", group: "DISSOLVE", badge: None, id: "cross_dissolve" },
    TransitionItem { name: "Dip to Black", group: "DISSOLVE", badge: None, id: "dip_to_black" },
    TransitionItem { name: "Non-Additive Dissolve", group: "DISSOLVE", badge: None, id: "non_additive_dissolve" },
    TransitionItem { name: "Burn Alpha", group: "DISSOLVE", badge: None, id: "burn_alpha" },
    TransitionItem { name: "Dip to Color", group: "DISSOLVE", badge: None, id: "dip_to_color" },
    TransitionItem { name: "Luma Fade", group: "DISSOLVE", badge: None, id: "luma_fade" },
    TransitionItem { name: "Film Dissolve", group: "DISSOLVE", badge: None, id: "film_dissolve" },
    TransitionItem { name: "Dip to White", group: "DISSOLVE", badge: None, id: "dip_to_white" },
    TransitionItem { name: "Additive Dissolve (Legacy)", group: "DISSOLVE", badge: None, id: "additive_dissolve_legacy" },
    TransitionItem { name: "Cross Dissolve (Legacy)", group: "DISSOLVE", badge: None, id: "cross_dissolve_legacy" },
    TransitionItem { name: "Dip to Black (Legacy)", group: "DISSOLVE", badge: None, id: "dip_to_black_legacy" },
    TransitionItem { name: "Dip to White (Legacy)", group: "DISSOLVE", badge: None, id: "dip_to_white_legacy" },
    TransitionItem { name: "Film Dissolve (Legacy)", group: "DISSOLVE", badge: None, id: "film_dissolve_legacy" },
    TransitionItem { name: "Additive Dissolve", group: "DISSOLVE", badge: None, id: "additive_dissolve" },
    TransitionItem { name: "Blur Dissolve", group: "DISSOLVE", badge: None, id: "blur_dissolve" },
    TransitionItem { name: "Morph Cut", group: "DISSOLVE", badge: Some("Soon"), id: "morph_cut" },
    TransitionItem { name: "Mosaic", group: "DISSOLVE", badge: None, id: "mosaic_transition" },

    // WIPE (16)
    TransitionItem { name: "Linear Wipe", group: "WIPE", badge: None, id: "linear_wipe" },
    TransitionItem { name: "Clock Wipe", group: "WIPE", badge: None, id: "clock_wipe" },
    TransitionItem { name: "Iris Round", group: "WIPE", badge: None, id: "iris_round" },
    TransitionItem { name: "Star Wipe", group: "WIPE", badge: None, id: "star_wipe" },
    TransitionItem { name: "Radial Wipe", group: "WIPE", badge: None, id: "radial_wipe" },
    TransitionItem { name: "Iris Box", group: "WIPE", badge: None, id: "iris_box" },
    TransitionItem { name: "Iris Diamond", group: "WIPE", badge: None, id: "iris_diamond" },
    TransitionItem { name: "Iris Cross", group: "WIPE", badge: None, id: "iris_cross" },
    TransitionItem { name: "Inset", group: "WIPE", badge: None, id: "inset" },
    TransitionItem { name: "VR Iris Wipe", group: "WIPE", badge: None, id: "vr_iris_wipe" },
    TransitionItem { name: "Neon Wipe", group: "WIPE", badge: None, id: "neon_wipe" },
    TransitionItem { name: "Panel Wipe", group: "WIPE", badge: None, id: "panel_wipe" },
    TransitionItem { name: "Plateau Wipe", group: "WIPE", badge: None, id: "plateau_wipe" },
    TransitionItem { name: "Soft Wipe", group: "WIPE", badge: None, id: "soft_wipe" },
    TransitionItem { name: "Stretch Wipe", group: "WIPE", badge: None, id: "stretch_wipe" },
    TransitionItem { name: "Barn Doors", group: "WIPE", badge: None, id: "barn_doors" },

    // LIGHTS (16)
    TransitionItem { name: "Cross Zoom", group: "LIGHTS", badge: None, id: "cross_zoom" },
    TransitionItem { name: "Burn Chroma", group: "LIGHTS", badge: None, id: "burn_chroma" },
    TransitionItem { name: "Chroma Leak", group: "LIGHTS", badge: None, id: "chroma_leak" },
    TransitionItem { name: "Directional Blur", group: "LIGHTS", badge: None, id: "directional_blur_transition" },
    TransitionItem { name: "Flare", group: "LIGHTS", badge: None, id: "flare" },
    TransitionItem { name: "Flash", group: "LIGHTS", badge: None, id: "flash" },
    TransitionItem { name: "Glow", group: "LIGHTS", badge: None, id: "glow" },
    TransitionItem { name: "Lens Blur", group: "LIGHTS", badge: None, id: "lens_blur" },
    TransitionItem { name: "Light Leak", group: "LIGHTS", badge: None, id: "light_leak" },
    TransitionItem { name: "Light Sweep", group: "LIGHTS", badge: None, id: "light_sweep" },
    TransitionItem { name: "Phosphor", group: "LIGHTS", badge: None, id: "phosphor" },
    TransitionItem { name: "Radial Blur", group: "LIGHTS", badge: None, id: "radial_blur" },
    TransitionItem { name: "Ray", group: "LIGHTS", badge: None, id: "ray" },
    TransitionItem { name: "Solarize", group: "LIGHTS", badge: None, id: "solarize" },
    TransitionItem { name: "Stripe", group: "LIGHTS", badge: None, id: "stripe" },
    TransitionItem { name: "Zoom Blur", group: "LIGHTS", badge: None, id: "zoom_blur" },

    // GRUNGE (10)
    TransitionItem { name: "Chaos", group: "GRUNGE", badge: None, id: "chaos" },
    TransitionItem { name: "Earthquake", group: "GRUNGE", badge: None, id: "earthquake" },
    TransitionItem { name: "Flicker", group: "GRUNGE", badge: None, id: "flicker" },
    TransitionItem { name: "Glass", group: "GRUNGE", badge: None, id: "glass" },
    TransitionItem { name: "Glitch", group: "GRUNGE", badge: None, id: "glitch" },
    TransitionItem { name: "Grunge", group: "GRUNGE", badge: None, id: "grunge" },
    TransitionItem { name: "Kaleidoscope", group: "GRUNGE", badge: None, id: "kaleidoscope" },
    TransitionItem { name: "Liquid Distortion", group: "GRUNGE", badge: None, id: "liquid_distortion" },
    TransitionItem { name: "TV Power", group: "GRUNGE", badge: None, id: "tv_power" },
    TransitionItem { name: "VHS Damage", group: "GRUNGE", badge: None, id: "vhs_damage" },

    // TRANSFORMERS (42)
    TransitionItem { name: "Push", group: "TRANSFORMERS", badge: None, id: "push" },
    TransitionItem { name: "Slide", group: "TRANSFORMERS", badge: None, id: "slide" },
    TransitionItem { name: "Whip", group: "TRANSFORMERS", badge: None, id: "whip" },
    TransitionItem { name: "Page Peel", group: "TRANSFORMERS", badge: None, id: "page_peel" },
    TransitionItem { name: "Clock Wipe (Legacy)", group: "TRANSFORMERS", badge: None, id: "clock_wipe_legacy" },
    TransitionItem { name: "Cross Zoom (Legacy)", group: "TRANSFORMERS", badge: None, id: "cross_zoom_legacy" },
    TransitionItem { name: "Push (Legacy)", group: "TRANSFORMERS", badge: None, id: "push_legacy" },
    TransitionItem { name: "Radial Wipe (Legacy)", group: "TRANSFORMERS", badge: None, id: "radial_wipe_legacy" },
    TransitionItem { name: "Slide (Legacy)", group: "TRANSFORMERS", badge: None, id: "slide_legacy" },
    TransitionItem { name: "Whip (Legacy)", group: "TRANSFORMERS", badge: None, id: "whip_legacy" },
    TransitionItem { name: "Center Split", group: "TRANSFORMERS", badge: None, id: "center_split" },
    TransitionItem { name: "Split (Legacy)", group: "TRANSFORMERS", badge: None, id: "split_legacy" },
    TransitionItem { name: "Wipe", group: "TRANSFORMERS", badge: None, id: "wipe" },
    TransitionItem { name: "Band Slide", group: "TRANSFORMERS", badge: None, id: "band_slide" },
    TransitionItem { name: "Checker Wipe", group: "TRANSFORMERS", badge: None, id: "checker_wipe" },
    TransitionItem { name: "Cube Spin", group: "TRANSFORMERS", badge: None, id: "cube_spin" },
    TransitionItem { name: "Flip Over", group: "TRANSFORMERS", badge: None, id: "flip_over" },
    TransitionItem { name: "Gradient Wipe", group: "TRANSFORMERS", badge: None, id: "gradient_wipe" },
    TransitionItem { name: "Page Turn", group: "TRANSFORMERS", badge: None, id: "page_turn" },
    TransitionItem { name: "Venetian Blinds", group: "TRANSFORMERS", badge: None, id: "venetian_blinds" },
    TransitionItem { name: "Film Roll", group: "TRANSFORMERS", badge: None, id: "film_roll" },
    TransitionItem { name: "Roll", group: "TRANSFORMERS", badge: None, id: "roll" },
    TransitionItem { name: "3D Roll", group: "TRANSFORMERS", badge: None, id: "roll_3d" },
    TransitionItem { name: "Split", group: "TRANSFORMERS", badge: None, id: "split" },
    TransitionItem { name: "Stretch", group: "TRANSFORMERS", badge: None, id: "stretch" },
    TransitionItem { name: "Block Motion", group: "TRANSFORMERS", badge: None, id: "block_motion" },
    TransitionItem { name: "Flip Motion", group: "TRANSFORMERS", badge: None, id: "flip_motion" },
    TransitionItem { name: "Fold Motion", group: "TRANSFORMERS", badge: None, id: "fold_motion" },
    TransitionItem { name: "Pop Motion", group: "TRANSFORMERS", badge: None, id: "pop_motion" },
    TransitionItem { name: "Pull Motion", group: "TRANSFORMERS", badge: None, id: "pull_motion" },
    TransitionItem { name: "Spin Motion", group: "TRANSFORMERS", badge: None, id: "spin_motion" },
    TransitionItem { name: "Spring Motion", group: "TRANSFORMERS", badge: None, id: "spring_motion" },
    TransitionItem { name: "Travel Motion", group: "TRANSFORMERS", badge: None, id: "travel_motion" },
    TransitionItem { name: "Frame", group: "TRANSFORMERS", badge: None, id: "frame" },
    TransitionItem { name: "Louver", group: "TRANSFORMERS", badge: None, id: "louver" },
    TransitionItem { name: "Mirror", group: "TRANSFORMERS", badge: None, id: "mirror_transition" },
    TransitionItem { name: "Slice", group: "TRANSFORMERS", badge: None, id: "slice" },
    TransitionItem { name: "3D Spin", group: "TRANSFORMERS", badge: None, id: "spin_3d" },
    TransitionItem { name: "3D Spinback", group: "TRANSFORMERS", badge: None, id: "spinback_3d" },
    TransitionItem { name: "Wave", group: "TRANSFORMERS", badge: None, id: "wave" },
    TransitionItem { name: "Motion Camera", group: "TRANSFORMERS", badge: None, id: "motion_camera" },
    TransitionItem { name: "Motion Tween", group: "TRANSFORMERS", badge: None, id: "motion_tween" },

    // IMMERSIVE (11)
    TransitionItem { name: "VR Chroma Leaks", group: "IMMERSIVE", badge: None, id: "vr_chroma_leaks" },
    TransitionItem { name: "VR Gradient Wipe", group: "IMMERSIVE", badge: None, id: "vr_gradient_wipe" },
    TransitionItem { name: "VR Random Blocks", group: "IMMERSIVE", badge: None, id: "vr_random_blocks" },
    TransitionItem { name: "VR Spherical Blur", group: "IMMERSIVE", badge: None, id: "vr_spherical_blur" },
    TransitionItem { name: "Text Animator", group: "IMMERSIVE", badge: None, id: "text_animator" },
    TransitionItem { name: "Typewriter", group: "IMMERSIVE", badge: None, id: "typewriter" },
    TransitionItem { name: "Shape Dissolve", group: "IMMERSIVE", badge: None, id: "shape_dissolve" },
    TransitionItem { name: "Shape Flow", group: "IMMERSIVE", badge: None, id: "shape_flow" },
    TransitionItem { name: "VR Light Leaks", group: "IMMERSIVE", badge: None, id: "vr_light_leaks" },
    TransitionItem { name: "VR Light Rays", group: "IMMERSIVE", badge: None, id: "vr_light_rays" },
    TransitionItem { name: "VR Mobius Zoom", group: "IMMERSIVE", badge: None, id: "vr_mobius_zoom" },
];

pub const GROUPS_ORDER: &[&str] = &[
    "DISSOLVE",
    "WIPE",
    "LIGHTS",
    "GRUNGE",
    "TRANSFORMERS",
    "IMMERSIVE",
];

pub fn render_transitions_panel<T: 'static>(
    search: &str,
    selected: Option<usize>,
    has_target_clip: bool,
    _bridge: &BridgeEntity,
    cx: &mut Context<T>,
    on_select: impl Fn(&mut T, usize, &'static str, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut list = div()
        .id("transition-list-browser")
        .flex_1()
        .w_full()
        .overflow_y_scroll()
        .px(px(4.0))
        .pb(px(8.0));

    let search_lower = search.trim().to_lowercase();

    for &group_name in GROUPS_ORDER {
        let matching: Vec<(usize, &TransitionItem)> = TRANSITIONS
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.group == group_name
                    && (search_lower.is_empty()
                        || t.name.to_lowercase().contains(&search_lower)
                        || t.id.contains(&search_lower))
            })
            .collect();

        if matching.is_empty() {
            continue;
        }

        let mut group_col = div().w_full().mb(px(4.0)).child(
            div()
                .px(px(10.0))
                .pt(px(10.0))
                .pb(px(4.0))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(design_tokens::muted_foreground())
                .border_b_1()
                .border_color(design_tokens::border())
                .child(group_name),
        );

        for (idx, item) in matching {
            let is_sel = selected == Some(idx);
            let kind = item.id;
            let mut row = div()
                .id(SharedString::from(format!("tr-row-{}", idx)))
                .w_full()
                .h(px(28.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .rounded(px(5.0))
                .bg(if is_sel {
                    gpui::rgba(0x7C5CFF26)
                } else {
                    gpui::rgba(0x00000000)
                })
                .text_size(px(10.0))
                .text_color(if is_sel {
                    design_tokens::primary()
                } else {
                    design_tokens::foreground()
                })
                .hover(|s| s.bg(gpui::rgba(0xFFFFFF0D)))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .child(item.name),
                );

            if let Some(badge) = item.badge {
                row = row.child(
                    div()
                        .px(px(4.0))
                        .py(px(1.0))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(design_tokens::border())
                        .text_size(px(8.0))
                        .text_color(design_tokens::muted_foreground())
                        .child(badge),
                );
            }

            row = row.on_click(cx.listener(move |this, _e, _w, cx| {
                on_select(this, idx, kind, cx);
            }));

            group_col = group_col.child(row);
        }

        list = list.child(group_col);
    }

    let search_bar = div()
        .w_full()
        .px(px(8.0))
        .pt(px(8.0))
        .pb(px(6.0))
        .border_b_1()
        .border_color(design_tokens::border())
        .child(
            div()
                .h(px(28.0))
                .w_full()
                .flex()
                .items_center()
                .px(px(8.0))
                .rounded(px(6.0))
                .bg(design_tokens::input())
                .border_1()
                .border_color(design_tokens::border())
                .text_size(px(11.0))
                .text_color(design_tokens::muted_foreground())
                .child("Search transitions"),
        );

    let mut body = div().size_full().flex().flex_col().child(search_bar);

    if !has_target_clip {
        body = body.child(
            div()
                .w_full()
                .px(px(10.0))
                .py(px(6.0))
                .border_b_1()
                .border_color(design_tokens::border())
                .text_size(px(9.0))
                .text_color(design_tokens::muted_foreground())
                .child("Transitions mount on video/image clips. Drag a transition directly onto a cut, or select a video clip first."),
        );
    }

    body.child(list).into_any_element()
}
