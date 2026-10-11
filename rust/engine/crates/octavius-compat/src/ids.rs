//! Versioned donor-ID -> Octavius-kind map.
//!
//! Effect IDs are persistent project data: a stored project must decode to the
//! same algorithm after an upgrade. Existing Octavius kinds always win; donor
//! IDs enter as new kinds or explicit aliases, with a map version so a future
//! donor update cannot silently reinterpret an old project.

use crate::pixels::PixelNeeds;

/// One adopted kernel's identity plus what it needs at the boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KernelMap {
    /// Octavius `EffectParams`/renderer kind (e.g. `"twirl"`).
    pub octavius_kind: &'static str,
    /// Donor effect id (e.g. `"twirl"`,
    /// `filmcraft-main/crates/project/src/effect.rs:638`).
    pub donor_id: &'static str,
    /// Increment when the parameter mapping changes.
    pub map_version: u32,
    /// Pixel representation the donor kernel consumes.
    pub pixel_needs: PixelNeeds,
    /// Whether the kernel reads `FxCtx.px_scale` for spatial params.
    pub uses_px_scale: bool,
}

/// Map v1: the Twirl proof only. Grows one entry per adopted kernel.
pub const KERNEL_MAP_V1: &[KernelMap] = &[
    KernelMap {
        octavius_kind: "twirl",
        donor_id: "twirl",
        map_version: 1,
        pixel_needs: PixelNeeds::LinearPremult,
        uses_px_scale: true,
    },
    KernelMap {
        octavius_kind: "wave-warp",
        donor_id: "wave_warp",
        map_version: 1,
        pixel_needs: PixelNeeds::LinearPremult,
        uses_px_scale: true,
    },
    KernelMap {
        octavius_kind: "lens-distortion",
        donor_id: "lens_distortion",
        map_version: 1,
        pixel_needs: PixelNeeds::LinearPremult,
        uses_px_scale: false,
    },
    KernelMap {
        octavius_kind: "magnify",
        donor_id: "magnify",
        map_version: 1,
        pixel_needs: PixelNeeds::LinearPremult,
        uses_px_scale: true,
    },
    KernelMap {
        octavius_kind: "mirror",
        donor_id: "mirror",
        map_version: 1,
        pixel_needs: PixelNeeds::LinearPremult,
        uses_px_scale: false,
    },
    KernelMap {
        octavius_kind: "offset",
        donor_id: "offset",
        map_version: 1,
        pixel_needs: PixelNeeds::LinearPremult,
        uses_px_scale: false,
    },
    KernelMap {
        octavius_kind: "spherize",
        donor_id: "spherize",
        map_version: 1,
        pixel_needs: PixelNeeds::LinearPremult,
        uses_px_scale: false,
    },
    KernelMap {
        octavius_kind: "turbulent-displace",
        donor_id: "turbulent_displace",
        map_version: 1,
        pixel_needs: PixelNeeds::LinearPremult,
        uses_px_scale: true,
    },
    KernelMap {
        octavius_kind: "corner-pin",
        donor_id: "corner_pin",
        map_version: 1,
        pixel_needs: PixelNeeds::LinearPremult,
        uses_px_scale: false,
    },
];

/// Look up the map entry for an Octavius kind.
pub fn lookup(octavius_kind: &str) -> Option<&'static KernelMap> {
    KERNEL_MAP_V1
        .iter()
        .find(|m| m.octavius_kind == octavius_kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twirl_map_pins_donor_identity() {
        let m = lookup("twirl").expect("twirl must be mapped");
        assert_eq!(m.donor_id, "twirl");
        assert_eq!(m.map_version, 1);
        assert_eq!(m.pixel_needs, PixelNeeds::LinearPremult);
    }

    #[test]
    fn unknown_kinds_have_no_mapping() {
        assert_eq!(lookup("does-not-exist"), None);
    }
}
