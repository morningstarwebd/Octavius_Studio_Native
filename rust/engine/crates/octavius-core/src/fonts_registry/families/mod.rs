//! Combined font families table (187 entries) with semantic family ranges.

pub mod fam_01_aguafina_script_to_frijole;
pub mod fam_02_gaegu_to_domine;
pub mod fam_03_faustina_to_eater;
pub mod fam_04_amiri_to_abel;
pub mod fam_05_alegreya_sans_to_caveat_brush;
pub mod fam_06_changa_to_encode_sans_expanded;
pub mod fam_07_exo_2_to_asap;
pub mod fam_08_biryani_to_akronim;
pub mod fam_09_assistant_to_comforter;
pub mod fam_10_creepster_to_dancing_script;
pub mod fam_11_dosis_to_notable;
pub mod fam_12_nunito_sans_to_hind_siliguri;
pub mod fam_13_indie_flower_to_lexend_deca;
pub mod fam_14_mada_to_oxygen;
pub mod fam_15_pathway_gothic_one_to_gudea;
pub mod fam_16_inconsolata_to_nobile;
pub mod fam_17_ibm_plex_sans_to_maven_pro;
pub mod fam_18_noto_serif_to_old_standard_tt;
pub mod fam_19_overpass_to_gothic_a1;
pub mod fam_20_josefin_sans_to_kanit;
pub mod fam_21_libre_franklin_to_mukta_mahee;
pub mod fam_22_nunito_to_pacifico;
pub mod fam_23_palanquin_to_teko;
pub mod fam_24_vollkorn_to_shadows_into_light;
pub mod fam_25_tinos_to_poppins;
pub mod fam_26_quattrocento_sans_to_yrsa;
pub mod fam_27_raleway_to_philosopher;
pub mod fam_28_rambla_to_sigmar_one;
pub mod fam_29_spectral_to_russo_one;
pub mod fam_30_source_sans_pro_to_waiting_for_the_sunrise;

use crate::fonts_registry::helpers::combine_families;
use crate::fonts_registry::types::FontFamilyDef;

pub const FONT_FAMILIES: [FontFamilyDef; 187] = combine_families(&[
    fam_01_aguafina_script_to_frijole::FAMILIES_01,
    fam_02_gaegu_to_domine::FAMILIES_02,
    fam_03_faustina_to_eater::FAMILIES_03,
    fam_04_amiri_to_abel::FAMILIES_04,
    fam_05_alegreya_sans_to_caveat_brush::FAMILIES_05,
    fam_06_changa_to_encode_sans_expanded::FAMILIES_06,
    fam_07_exo_2_to_asap::FAMILIES_07,
    fam_08_biryani_to_akronim::FAMILIES_08,
    fam_09_assistant_to_comforter::FAMILIES_09,
    fam_10_creepster_to_dancing_script::FAMILIES_10,
    fam_11_dosis_to_notable::FAMILIES_11,
    fam_12_nunito_sans_to_hind_siliguri::FAMILIES_12,
    fam_13_indie_flower_to_lexend_deca::FAMILIES_13,
    fam_14_mada_to_oxygen::FAMILIES_14,
    fam_15_pathway_gothic_one_to_gudea::FAMILIES_15,
    fam_16_inconsolata_to_nobile::FAMILIES_16,
    fam_17_ibm_plex_sans_to_maven_pro::FAMILIES_17,
    fam_18_noto_serif_to_old_standard_tt::FAMILIES_18,
    fam_19_overpass_to_gothic_a1::FAMILIES_19,
    fam_20_josefin_sans_to_kanit::FAMILIES_20,
    fam_21_libre_franklin_to_mukta_mahee::FAMILIES_21,
    fam_22_nunito_to_pacifico::FAMILIES_22,
    fam_23_palanquin_to_teko::FAMILIES_23,
    fam_24_vollkorn_to_shadows_into_light::FAMILIES_24,
    fam_25_tinos_to_poppins::FAMILIES_25,
    fam_26_quattrocento_sans_to_yrsa::FAMILIES_26,
    fam_27_raleway_to_philosopher::FAMILIES_27,
    fam_28_rambla_to_sigmar_one::FAMILIES_28,
    fam_29_spectral_to_russo_one::FAMILIES_29,
    fam_30_source_sans_pro_to_waiting_for_the_sunrise::FAMILIES_30,
]);
