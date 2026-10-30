//! Declarative macros for effect control definitions.

#[allow(unused_macros)]
macro_rules! rng {
    ($key:expr, $label:expr, $def:expr, $min:expr, $max:expr, $step:expr, $unit:expr, $anim:expr) => {
        $crate::effects::EffectControl {
            key: $key,
            label: $label,
            kind: $crate::effects::EffectControlType::Range,
            default: $crate::effects::EffectDefault::Num($def),
            min: Some($min),
            max: Some($max),
            step: Some($step),
            unit: $unit,
            options: &[],
            animatable: $anim,
        }
    };
}

#[allow(unused_macros)]
macro_rules! easing_ctl {
    () => {
        $crate::effects::EffectControl {
            key: "easing",
            label: "Easing",
            kind: $crate::effects::EffectControlType::Select,
            default: $crate::effects::EffectDefault::Str("linear"),
            min: None,
            max: None,
            step: None,
            unit: None,
            options: &[
                ("Linear", "linear"),
                ("Ease In", "ease-in"),
                ("Ease Out", "ease-out"),
                ("Ease In and Out", "ease-in-out"),
            ],
            animatable: false,
        }
    };
}

pub(crate) use easing_ctl;
pub(crate) use rng;
