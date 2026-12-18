use serde::Serialize;
use spec_core::{classify_token_band, estimate_tokens, parse_prd, TokenBand};
use std::alloc::{alloc, dealloc, Layout};
use std::slice;

#[derive(Serialize)]
struct LiveAnalysis {
    tokens: usize,
    band_key: &'static str,
    band_label: &'static str,
    progress_pct: usize,
    title: String,
    review_count: usize,
    pending_count: usize,
    done_count: usize,
    sections: Vec<String>,
}

static mut LAST_OUT_PTR: *mut u8 = std::ptr::null_mut();
static mut LAST_OUT_LEN: usize = 0;
static mut LAST_OUT_CAP: usize = 0;

#[no_mangle]
pub extern "C" fn wasm_alloc(size: usize) -> *mut u8 {
    if size == 0 {
        return std::ptr::null_mut();
    }
    let Ok(layout) = Layout::from_size_align(size, 1) else {
        return std::ptr::null_mut();
    };
    unsafe { alloc(layout) }
}

#[no_mangle]
pub extern "C" fn wasm_free(ptr: *mut u8, size: usize) {
    if ptr.is_null() || size == 0 {
        return;
    }
    if let Ok(layout) = Layout::from_size_align(size, 1) {
        unsafe { dealloc(ptr, layout) };
    }
}

#[no_mangle]
pub extern "C" fn wasm_out_ptr() -> *const u8 {
    unsafe { LAST_OUT_PTR }
}

#[no_mangle]
pub extern "C" fn wasm_out_len() -> usize {
    unsafe { LAST_OUT_LEN }
}

/// 브라우저·모바일 화면에서 타이핑할 때마다 서버 왕복 없이 순정 Rust WASM이
/// 실시간 토큰 밀도(4,000~10,000 구간)와 검토/미결 항목 수를 즉시 분석합니다.
#[no_mangle]
pub extern "C" fn wasm_analyze_markdown(ptr: *const u8, len: usize) -> usize {
    let input = if ptr.is_null() || len == 0 {
        ""
    } else {
        let bytes = unsafe { slice::from_raw_parts(ptr, len) };
        std::str::from_utf8(bytes).unwrap_or("")
    };

    let parsed = parse_prd(input, "초안");
    let tokens = estimate_tokens(input);
    let band = classify_token_band(tokens);
    let band_key = match band {
        TokenBand::Under4k => "under",
        TokenBand::Optimal4kTo10k => "optimal",
        TokenBand::Over10k => "over",
    };
    let progress_pct = ((tokens as f64 / 10_000.0) * 100.0).round().clamp(0.0, 100.0) as usize;

    let report = LiveAnalysis {
        tokens,
        band_key,
        band_label: band.label(),
        progress_pct,
        title: parsed.title,
        review_count: parsed.review_count,
        pending_count: parsed.pending_count,
        done_count: parsed.done_count,
        sections: parsed.sections,
    };

    let json = serde_json::to_vec(&report).unwrap_or_else(|_| b"{}".to_vec());
    unsafe {
        if !LAST_OUT_PTR.is_null() && LAST_OUT_CAP > 0 {
            if let Ok(old_layout) = Layout::from_size_align(LAST_OUT_CAP, 1) {
                dealloc(LAST_OUT_PTR, old_layout);
            }
        }
        let len = json.len();
        let mut boxed = json.into_boxed_slice();
        LAST_OUT_PTR = boxed.as_mut_ptr();
        LAST_OUT_LEN = len;
        LAST_OUT_CAP = len;
        std::mem::forget(boxed);
        len
    }
}
