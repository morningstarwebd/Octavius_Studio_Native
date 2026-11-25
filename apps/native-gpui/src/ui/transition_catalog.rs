//! Donor id -> React `hostKind` mapping.
//!
//! Ground truth: `apps/editor-ui/src/features/editor/data/adopted-transitions/
//! catalog-{base,extended,legacy}.ts` `ready()`/`partial()` calls. The GPUI
//! browser labels rows with donor ids; React dispatches `hostKind`, so
//! applying the donor id verbatim silently degrades every underscore row.
//! 111 of 112 rows are available; `morph_cut` is pending-kernel and never applied.

pub const HOST_KINDS: &[(&str, &str)] = &[
    ("cross_dissolve", "cross-dissolve"),
    ("dip_to_black", "dip-to-black"),
    ("non_additive_dissolve", "non-additive-dissolve"),
    ("burn_alpha", "burn-alpha"),
    ("dip_to_color", "dip-to-color"),
    ("luma_fade", "luma-fade"),
    ("film_dissolve", "film-dissolve"),
    ("dip_to_white", "dip-to-white"),
    ("additive_dissolve_legacy", "additive-dissolve-legacy"),
    ("cross_dissolve_legacy", "cross-dissolve-legacy"),
    ("dip_to_black_legacy", "dip-to-black-legacy"),
    ("dip_to_white_legacy", "dip-to-white-legacy"),
    ("film_dissolve_legacy", "film-dissolve-legacy"),
    ("additive_dissolve", "additive-dissolve"),
    ("blur_dissolve", "blur-dissolve"),
    ("mosaic_transition", "mosaic-transition"),
    ("linear_wipe", "linear-wipe"),
    ("clock_wipe", "clockWipe"),
    ("iris_round", "circle"),
    ("star_wipe", "star-wipe"),
    ("radial_wipe", "radial-wipe"),
    ("iris_box", "iris-box"),
    ("iris_diamond", "iris-diamond"),
    ("iris_cross", "iris-cross"),
    ("inset", "inset"),
    ("vr_iris_wipe", "vr-iris-wipe"),
    ("neon_wipe", "neon-wipe"),
    ("panel_wipe", "panel-wipe"),
    ("plateau_wipe", "plateau-wipe"),
    ("soft_wipe", "soft-wipe"),
    ("stretch_wipe", "stretch-wipe"),
    ("barn_doors", "barn-doors"),
    ("cross_zoom", "cross-zoom"),
    ("burn_chroma", "burn-chroma"),
    ("chroma_leak", "chroma-leak"),
    ("directional_blur_transition", "directional-blur-transition"),
    ("flare", "flare"),
    ("flash", "flash"),
    ("glow", "glow"),
    ("lens_blur", "lens-blur"),
    ("light_leak", "light-leak"),
    ("light_sweep", "light-sweep"),
    ("phosphor", "phosphor"),
    ("radial_blur", "radial-blur"),
    ("ray", "ray"),
    ("solarize", "solarize"),
    ("stripe", "stripe"),
    ("zoom_blur", "zoom-blur"),
    ("chaos", "chaos"),
    ("earthquake", "earthquake"),
    ("flicker", "flicker"),
    ("glass", "glass"),
    ("glitch", "glitch"),
    ("grunge", "grunge"),
    ("kaleidoscope", "kaleidoscope"),
    ("liquid_distortion", "liquid-distortion"),
    ("tv_power", "tv-power"),
    ("vhs_damage", "vhs-damage"),
    ("push", "push"),
    ("slide", "slide"),
    ("whip", "whip"),
    ("page_peel", "page-peel"),
    ("clock_wipe_legacy", "clock-wipe-legacy"),
    ("cross_zoom_legacy", "cross-zoom-legacy"),
    ("push_legacy", "push-legacy"),
    ("radial_wipe_legacy", "radial-wipe-legacy"),
    ("slide_legacy", "slide-legacy"),
    ("whip_legacy", "whip-legacy"),
    ("center_split", "center-split"),
    ("split_legacy", "split-legacy"),
    ("wipe", "wipe"),
    ("band_slide", "band-slide"),
    ("checker_wipe", "checker-wipe"),
    ("cube_spin", "cube-spin"),
    ("flip_over", "flip-over"),
    ("gradient_wipe", "gradient-wipe"),
    ("page_turn", "page-turn"),
    ("venetian_blinds", "venetian-blinds"),
    ("film_roll", "film-roll"),
    ("roll", "roll"),
    ("roll_3d", "roll-3d"),
    ("split", "split"),
    ("stretch", "stretch"),
    ("block_motion", "block-motion"),
    ("flip_motion", "flip-motion"),
    ("fold_motion", "fold-motion"),
    ("pop_motion", "pop-motion"),
    ("pull_motion", "pull-motion"),
    ("spin_motion", "spin-motion"),
    ("spring_motion", "spring-motion"),
    ("travel_motion", "travel-motion"),
    ("frame", "frame"),
    ("louver", "louver"),
    ("mirror_transition", "mirror-transition"),
    ("slice", "slice"),
    ("spin_3d", "spin-3d"),
    ("spinback_3d", "spinback-3d"),
    ("wave", "wave"),
    ("motion_camera", "motion-camera"),
    ("motion_tween", "motion-tween"),
    ("vr_chroma_leaks", "vr-chroma-leaks"),
    ("vr_gradient_wipe", "vr-gradient-wipe"),
    ("vr_random_blocks", "vr-random-blocks"),
    ("vr_spherical_blur", "vr-spherical-blur"),
    ("text_animator", "text-animator"),
    ("typewriter", "typewriter"),
    ("shape_dissolve", "shape-dissolve"),
    ("shape_flow", "shape-flow"),
    ("vr_light_leaks", "vr-light-leaks"),
    ("vr_light_rays", "vr-light-rays"),
    ("vr_mobius_zoom", "vr-mobius-zoom"),
];

pub fn host_kind_for(donor_id: &str) -> Option<&'static str> {
    HOST_KINDS.iter().find(|(donor, _)| *donor == donor_id).map(|(_, kind)| *kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_available_catalogue_row_has_a_host_kind() {
        assert_eq!(HOST_KINDS.len(), 111);
        assert_eq!(host_kind_for("cross_dissolve"), Some("cross-dissolve"));
        assert_eq!(host_kind_for("iris_round"), Some("circle"));
        assert_eq!(host_kind_for("clock_wipe"), Some("clockWipe"));
        assert_eq!(host_kind_for("roll_3d"), Some("roll-3d"));
        assert_eq!(host_kind_for("morph_cut"), None);
        assert!(HOST_KINDS.iter().all(|(donor, kind)| !donor.is_empty() && !kind.is_empty()));
    }
}
