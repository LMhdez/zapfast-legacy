//! Stable C99 FFI boundary exposing zfl_core pure-Rust functionality to Objective-C UIKit.

use std::path::Path;
use std::slice;
use std::sync::atomic::AtomicBool;

use crate::{app_lock, bidi_core, dir_migration, dto, geo, markup_parser, memory_budget, safety, target, timestretch};

pub const ZFL_CORE_ABI_VERSION: u32 = 1;

unsafe fn read_utf8<'a>(ptr: *const u8, len: u32) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    let bytes = unsafe { slice::from_raw_parts(ptr, len as usize) };
    std::str::from_utf8(bytes).ok()
}

unsafe fn write_out(text: &str, out: *mut u8, cap: u32, written: *mut u32) -> i32 {
    if written.is_null() {
        return -1;
    }
    let bytes = text.as_bytes();
    unsafe { *written = bytes.len() as u32; }
    if out.is_null() || (cap as usize) < bytes.len() {
        return 2; // buffer too small
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
    }
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn zfl_core_abi_version() -> u32 {
    ZFL_CORE_ABI_VERSION
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_build_identity_json(out: *mut u8, cap: u32, written: *mut u32) -> i32 {
    let Ok(json) = serde_json::to_string(&dto::BuildIdentityDto::default()) else {
        return -3;
    };
    unsafe { write_out(&json, out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_sanitize_link_preview_url(
    url_ptr: *const u8,
    url_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    let Some(raw) = (unsafe { read_utf8(url_ptr, url_len) }) else {
        return -1;
    };
    let Some(clean) = safety::link_preview_url(raw) else {
        return 1; // rejected unsafe/SSRF/non-https
    };
    unsafe { write_out(&clean, out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_sanitize_external_url(
    url_ptr: *const u8,
    url_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    let Some(raw) = (unsafe { read_utf8(url_ptr, url_len) }) else {
        return -1;
    };
    let Some(clean) = safety::external_url(raw) else {
        return 1;
    };
    unsafe { write_out(&clean, out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_safe_filename(
    name_ptr: *const u8,
    name_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    let Some(raw) = (unsafe { read_utf8(name_ptr, name_len) }) else {
        return -1;
    };
    let clean = safety::safe_download_file_name(raw, "attachment.bin");
    unsafe { write_out(&clean, out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_can_open_attachment(path_ptr: *const u8, path_len: u32) -> i32 {
    let Some(raw) = (unsafe { read_utf8(path_ptr, path_len) }) else {
        return 0;
    };
    i32::from(safety::can_open_attachment(Path::new(raw)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_parse_geo(
    text_ptr: *const u8,
    text_len: u32,
    out_lat: *mut f64,
    out_lon: *mut f64,
) -> i32 {
    if out_lat.is_null() || out_lon.is_null() {
        return -1;
    }
    let Some(raw) = (unsafe { read_utf8(text_ptr, text_len) }) else {
        return -1;
    };
    let Some(spot) = geo::spot(raw) else {
        return 1;
    };
    unsafe {
        *out_lat = spot.latitude;
        *out_lon = spot.longitude;
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_parse_deep_link(
    uri_ptr: *const u8,
    uri_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    let Some(raw) = (unsafe { read_utf8(uri_ptr, uri_len) }) else {
        return -1;
    };
    let Some(req) = target::parse(raw) else {
        return 1;
    };
    let json = serde_json::json!({
        "chat": req.chat,
        "text": req.text,
    })
    .to_string();
    unsafe { write_out(&json, out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_parse_markup_json(
    text_ptr: *const u8,
    text_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    let Some(raw) = (unsafe { read_utf8(text_ptr, text_len) }) else {
        return -1;
    };
    let spans = markup_parser::parse(raw, &[]);
    let Ok(json) = serde_json::to_string(&spans) else {
        return -3;
    };
    unsafe { write_out(&json, out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_message_is_rtl(text_ptr: *const u8, text_len: u32) -> i32 {
    let Some(raw) = (unsafe { read_utf8(text_ptr, text_len) }) else {
        return 0;
    };
    i32::from(bidi_core::message_rtl(raw))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_ogg_reserve_bytes(
    compressed_bytes: u64,
    duration_secs: f64,
    channels: u8,
    out_bytes: *mut u64,
) -> i32 {
    if out_bytes.is_null() {
        return -1;
    }
    let dur = (duration_secs >= 0.0 && duration_secs.is_finite()).then_some(duration_secs);
    let Some(bytes) = memory_budget::ogg_decoded_reserve_bytes(compressed_bytes, dur, channels) else {
        return 1;
    };
    unsafe { *out_bytes = bytes; }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_migrate_account_dir(
    root_ptr: *const u8,
    root_len: u32,
    account_ptr: *const u8,
    account_len: u32,
) -> i32 {
    let (Some(root), Some(acct)) = (unsafe { read_utf8(root_ptr, root_len) }, unsafe { read_utf8(account_ptr, account_len) }) else {
        return -1;
    };
    match dir_migration::migrate_legacy_account_dir(Path::new(root), acct) {
        Ok(dir_migration::MigrationOutcome::AlreadyScoped) => 0,
        Ok(dir_migration::MigrationOutcome::MigratedFiles(_)) => 1,
        Ok(dir_migration::MigrationOutcome::DestinationNotEmptyPreserved) => 2,
        Err(dir_migration::DirError::SymlinkDetected(_)) => -2,
        Err(_) => -3,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_app_lock_verify(
    verifier_ptr: *const u8,
    verifier_len: u32,
    pass_ptr: *const u8,
    pass_len: u32,
) -> i32 {
    if verifier_len > 128 || pass_len as usize > app_lock::MAX_PASSWORD_BYTES {
        return 0;
    }
    let (Some(stored), Some(pass)) = (unsafe { read_utf8(verifier_ptr, verifier_len) }, unsafe { read_utf8(pass_ptr, pass_len) }) else {
        return 0;
    };
    i32::from(app_lock::verifies_local(stored, pass))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_app_lock_create(
    pass_ptr: *const u8, pass_len: u32, out: *mut u8, cap: u32, written: *mut u32,
) -> i32 {
    if written.is_null() || pass_len as usize > app_lock::MAX_PASSWORD_BYTES {
        return -1;
    }
    unsafe { *written = 0 };
    let Some(password) = (unsafe { read_utf8(pass_ptr, pass_len) }) else { return -1; };
    let Some(verifier) = app_lock::create_local_verifier(password) else { return -1; };
    unsafe { write_out(&verifier, out, cap, written) }
}

#[unsafe(no_mangle)]
pub extern "C" fn zfl_core_app_lock_wait_seconds(failures: u32) -> u32 {
    app_lock::wait_after(failures).as_secs() as u32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_giphy_page(
    raw: *const u8, len: u32, offset: u32, out: *mut u8, cap: u32, written: *mut u32,
) -> i32 {
    if raw.is_null() || len > 262_144 { return -1; }
    let bytes = unsafe { slice::from_raw_parts(raw, len as usize) };
    let Some(page) = crate::giphy::page(bytes, offset as usize) else { return -1; };
    unsafe { write_out(&page.to_string(), out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_giphy_media_allowed(raw: *const u8, len: u32) -> i32 {
    if len > 2048 { return 0; }
    let Some(raw) = (unsafe { read_utf8(raw, len) }) else { return 0; };
    i32::from(crate::giphy::media_url(raw).is_some())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_wsola_speed_up_f32(
    in_ptr: *const f32,
    in_len: u32,
    factor: f32,
    out_ptr: *mut f32,
    out_cap: u32,
    written: *mut u32,
) -> i32 {
    if in_ptr.is_null() || written.is_null() {
        return -1;
    }
    let samples = unsafe { slice::from_raw_parts(in_ptr, in_len as usize) };
    let Some(res) = timestretch::speed_up_unless(samples, factor, &AtomicBool::new(false)) else {
        return -3;
    };
    unsafe { *written = res.len() as u32; }
    if out_ptr.is_null() || (out_cap as usize) < res.len() {
        return 2;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(res.as_ptr(), out_ptr, res.len());
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_validate_proxy_redacted(
    proxy_ptr: *const u8,
    proxy_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    let Some(raw) = (unsafe { read_utf8(proxy_ptr, proxy_len) }) else {
        return -1;
    };
    let Ok(cfg) = crate::proxy_transport::ProxyConfig::parse(raw) else {
        return 1;
    };
    unsafe { write_out(&cfg.redacted(), out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_quarantine_session_atomic(
    path_ptr: *const u8,
    path_len: u32,
    stamp: u64,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    if written.is_null() || path_len==0 || path_len>1024 {
        return -1;
    }
    let Some(raw) = (unsafe { read_utf8(path_ptr, path_len) }) else {
        return -1;
    };
    if raw.contains('\0') { return -1; }
    let path=Path::new(raw);
    let Ok(destination)=crate::session_lifecycle::quarantine_destination(path,stamp) else {return 1;};
    let Some(destination)=destination.to_str() else {return 1;};
    unsafe { *written=destination.len() as u32; }
    if out.is_null() || (cap as usize)<destination.len() {return 2;}
    let Ok(qdir) = crate::session_lifecycle::quarantine_session_atomic(path, stamp) else {
        unsafe {*written=0;}
        return 1;
    };
    unsafe { write_out(&qdir.to_string_lossy(), out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_parse_vcard_json(
    vcard_ptr: *const u8,
    vcard_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    let Some(raw) = (unsafe { read_utf8(vcard_ptr, vcard_len) }) else {
        return -1;
    };
    let Some(parsed) = crate::media_cards::parse_vcard(raw) else {
        return 1;
    };
    let Ok(json) = serde_json::to_string(&parsed) else {
        return -3;
    };
    unsafe { write_out(&json, out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_redact_log(
    log_ptr: *const u8,
    log_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    let Some(raw) = (unsafe { read_utf8(log_ptr, log_len) }) else {
        return -1;
    };
    let clean = crate::settings_export::redact_diagnostic_log(raw);
    unsafe { write_out(&clean, out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_evaluate_cold_start_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    if input_len > 16_384 {
        return -1;
    }
    let Some(raw) = (unsafe { read_utf8(input_ptr, input_len) }) else {
        return -1;
    };
    let Ok(input) = serde_json::from_str::<crate::session_lifecycle::ColdStartInput>(raw) else {
        return 1;
    };
    let decision = crate::session_lifecycle::evaluate_cold_start(&input);
    let Ok(json) = serde_json::to_string(&decision) else {
        return -3;
    };
    unsafe { write_out(&json, out, cap, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_reconcile_accounts_json(
    roster_ptr: *const u8,
    roster_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    if roster_len > 65_536 {
        return -1;
    }
    let Some(raw) = (unsafe { read_utf8(roster_ptr, roster_len) }) else {
        return -1;
    };
    let Ok(slots) = serde_json::from_str::<Vec<crate::multi_account::AccountRosterSlot>>(raw) else {
        return 1;
    };
    let result = crate::multi_account::reconcile_account_roster(&slots);
    let Ok(json) = serde_json::to_string(&result) else {
        return -3;
    };
    unsafe { write_out(&json, out, cap, written) }
}

unsafe fn run_json_bridge(
    input_ptr: *const u8,
    input_len: u32,
    max_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
    f: fn(&str) -> Result<String, i32>,
) -> i32 {
    if input_len > max_len {
        return -1;
    }
    let Some(raw) = (unsafe { read_utf8(input_ptr, input_len) }) else {
        return -1;
    };
    match f(raw) {
        Ok(json) => unsafe { write_out(&json, out, cap, written) },
        Err(code) => code,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_filter_chats_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 262_144, out, cap, written, crate::ffi_parity::filter_chats_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_label_catalog_op_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 65_536, out, cap, written, crate::ffi_parity::label_catalog_op_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_pin_banner_op_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 16_384, out, cap, written, crate::ffi_parity::pin_banner_op_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_build_calendar_index_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 262_144, out, cap, written, crate::ffi_parity::build_calendar_index_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_format_transcript_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 262_144, out, cap, written, crate::ffi_parity::format_transcript_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_mentions_rewrite_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 65_536, out, cap, written, crate::ffi_parity::mentions_rewrite_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_poll_creation_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 32_768, out, cap, written, crate::ffi_parity::poll_creation_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_layout_album_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 8_192, out, cap, written, crate::ffi_parity::layout_album_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_crop_image_state_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 8_192, out, cap, written, crate::ffi_parity::crop_image_state_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_sticker_search_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 262_144, out, cap, written, crate::ffi_parity::sticker_search_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_video_rate_step_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 8_192, out, cap, written, crate::ffi_parity::video_rate_step_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_memory_budget_check_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 131_072, out, cap, written, crate::ffi_parity::memory_budget_check_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_privacy_snapshot_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 32_768, out, cap, written, crate::ffi_parity::privacy_snapshot_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_settings_migration_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 131_072, out, cap, written, crate::ffi_parity::settings_migration_json) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_core_resolve_target_json(
    input_ptr: *const u8,
    input_len: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    unsafe { run_json_bridge(input_ptr, input_len, 16_384, out, cap, written, crate::ffi_parity::resolve_target_json) }
}


