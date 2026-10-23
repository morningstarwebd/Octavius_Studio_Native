//! Combined font rows table (991 entries) with semantic family ranges.

pub mod row_01_aguafina_script_to_arima_madurai;
pub mod row_02_arima_madurai_to_cabin;
pub mod row_03_cabin_to_barlow;
pub mod row_04_barlow_to_asap_condensed;
pub mod row_05_asap_condensed_to_exo_2;
pub mod row_06_exo_2_to_cairo;
pub mod row_07_cairo_to_bitter;
pub mod row_08_bitter_to_anton;
pub mod row_09_archivo_narrow_to_jua;
pub mod row_10_julius_sans_one_to_hind_siliguri;
pub mod row_11_hind_siliguri_to_mada;
pub mod row_12_mada_to_istok_web;
pub mod row_13_kreon_to_merriweather_sans;
pub mod row_14_merriweather_sans_to_lato;
pub mod row_15_lato_to_overpass;
pub mod row_16_overpass_to_josefin_sans;
pub mod row_17_kanit_to_mukta_mahee;
pub mod row_18_mukta_mahee_to_palanquin;
pub mod row_19_palanquin_to_vollkorn;
pub mod row_20_vollkorn_to_zilla_slab;
pub mod row_21_zilla_slab_to_roboto;
pub mod row_22_roboto_to_raleway;
pub mod row_23_raleway_to_work_sans;
pub mod row_24_work_sans_to_source_sans_pro;
pub mod row_25_source_sans_pro_to_waiting_for_the_sunrise;

use crate::fonts_registry::helpers::combine_rows;
use crate::fonts_registry::types::FontDefEntry;

pub const FONT_ROWS: [FontDefEntry; 991] = combine_rows(&[
    row_01_aguafina_script_to_arima_madurai::ROWS_01,
    row_02_arima_madurai_to_cabin::ROWS_02,
    row_03_cabin_to_barlow::ROWS_03,
    row_04_barlow_to_asap_condensed::ROWS_04,
    row_05_asap_condensed_to_exo_2::ROWS_05,
    row_06_exo_2_to_cairo::ROWS_06,
    row_07_cairo_to_bitter::ROWS_07,
    row_08_bitter_to_anton::ROWS_08,
    row_09_archivo_narrow_to_jua::ROWS_09,
    row_10_julius_sans_one_to_hind_siliguri::ROWS_10,
    row_11_hind_siliguri_to_mada::ROWS_11,
    row_12_mada_to_istok_web::ROWS_12,
    row_13_kreon_to_merriweather_sans::ROWS_13,
    row_14_merriweather_sans_to_lato::ROWS_14,
    row_15_lato_to_overpass::ROWS_15,
    row_16_overpass_to_josefin_sans::ROWS_16,
    row_17_kanit_to_mukta_mahee::ROWS_17,
    row_18_mukta_mahee_to_palanquin::ROWS_18,
    row_19_palanquin_to_vollkorn::ROWS_19,
    row_20_vollkorn_to_zilla_slab::ROWS_20,
    row_21_zilla_slab_to_roboto::ROWS_21,
    row_22_roboto_to_raleway::ROWS_22,
    row_23_raleway_to_work_sans::ROWS_23,
    row_24_work_sans_to_source_sans_pro::ROWS_24,
    row_25_source_sans_pro_to_waiting_for_the_sunrise::ROWS_25,
]);
