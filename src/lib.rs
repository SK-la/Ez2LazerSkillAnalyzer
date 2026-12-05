pub mod analysis_ffi;
pub mod attributes;
pub mod beatmap;
pub mod calculator;
pub mod chart_system;
pub mod catch;
pub mod catch_converter;
pub mod catch_performance;
pub mod chart_metrics;
pub mod chart_tags;
pub mod conversion_ffi;
pub mod cross_matrix;
pub mod csi_features;
pub mod csi_motion;
pub mod csi_patterns;
pub mod dan_chart;
pub mod dan_filing;
pub mod dan_lookup;
mod dan_tables;
pub mod ffi;
pub mod jack_demand;
pub mod key_patterns;
pub mod leoblack;
pub mod mania;
pub mod mania_converter;
pub mod mania_legacy_converter;
pub mod mania_performance;
pub mod math;
pub mod mina;
pub mod mods;
pub mod normalization;
pub mod note;
pub mod osu;
pub mod osu_converter;
pub mod osu_performance;
pub mod parser;
pub mod ppp_mania;
pub mod ppp_osu;
pub mod ppp_performance;
pub mod ppp_taiko_catch;
pub mod score;
pub mod skills;
pub mod slider_events;
pub mod slider_path;
pub mod sr;
pub mod sr_patterns;
pub mod taiko;
pub mod taiko_converter;
pub mod taiko_performance;

#[cfg(test)]
mod ffi_tests;

#[cfg(debug_assertions)]
#[macro_export]
macro_rules! debug_log {
    ($($arg:tt)*) => (println!($($arg)*));
}

#[cfg(not(debug_assertions))]
#[macro_export]
macro_rules! debug_log {
    ($($arg:tt)*) => {};
}

use crate::parser::OsuParser;
use crate::sr::SRCalculator;
use std::os::raw::c_char;

pub struct SRAPI;

impl SRAPI {
    pub fn calculate_sr(file_path: &str) -> Result<f64, String> {
        let mut parser = OsuParser::new(file_path);
        parser.process().map_err(|e| e.to_string())?;
        let data = parser.get_parsed_data();
        // debug_log!("Parsed data: k={}, od={}, notes={}", data.column_count, data.od, data.columns.len());
        SRCalculator::calculate_sr_from_parsed_data(&data)
    }
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn ez_calculate_sr_for_file(path_ptr: *const c_char, len: usize) -> f64 {
    // Convert the C string to Rust string
    let path_bytes = unsafe { std::slice::from_raw_parts(path_ptr as *const u8, len) };
    let path_str = match std::str::from_utf8(path_bytes) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[SR][ERROR] 路径字符串无效: {:?}, 错误: {}", path_bytes, e);
            return -2.0;
        }
    };

    debug_log!("Rust: Received path: {}", path_str);

    // Presence check only: the parser opens the file itself, so the handle here is not used further.
    let _file = match std::fs::File::open(path_str) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("[SR][ERROR] 文件打开失败: {}, 错误: {}", path_str, e);
            return -3.0;
        }
    };

    let mut parser = OsuParser::new(path_str);
    if let Err(e) = parser.process() {
        eprintln!("[SR][ERROR] 解析失败: {}, 错误: {}", path_str, e);
        return -4.0;
    }

    let data = parser.get_parsed_data();
    if data.column_count < 1 || data.od < 0.0 {
        eprintln!(
            "[SR][ERROR] 数据非法: {}, column_count: {}, od: {}",
            path_str, data.column_count, data.od
        );
        return -5.0;
    }

    if data.columns.is_empty() {
        eprintln!("[SR][ERROR] 没有notes: {}", path_str);
        return 0.0;
    }

    debug_log!("Rust: Calculating SR for {}", path_str);
    match std::panic::catch_unwind(|| SRCalculator::calculate_sr_from_parsed_data(&data)) {
        Ok(Ok(sr)) => {
            debug_log!("Rust: Calculated SR: {}", sr);
            sr
        }
        Ok(Err(e)) => {
            eprintln!("[SR][ERROR] SR计算失败: {}, 错误: {}", path_str, e);
            -6.0
        }
        Err(_) => {
            eprintln!("[SR][ERROR] SR计算panic: {}", path_str);
            -7.0
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(not(target_os = "wasi"))]
    use super::*;

    #[test]
    #[cfg(not(target_os = "wasi"))]
    fn test_sr_calculation() {
        let file_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("mania-diffcalc-test.osu");
        assert!(
            file_path.is_file(),
            "fixture not found: {}",
            file_path.display()
        );

        let file_path_string = file_path.to_string_lossy();
        let sr = SRAPI::calculate_sr(&file_path_string).expect("fixture SR calculation failed");
        assert!(
            sr.is_finite() && sr > 0.0,
            "expected a finite positive SR, got {sr}"
        );
    }
}
