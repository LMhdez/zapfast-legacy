#ifndef ZFL_CORE_H
#define ZFL_CORE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uint32_t zfl_core_abi_version(void);

int32_t zfl_core_build_identity_json(uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_sanitize_link_preview_url(
    const uint8_t *url_ptr, uint32_t url_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_sanitize_external_url(
    const uint8_t *url_ptr, uint32_t url_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_safe_filename(
    const uint8_t *name_ptr, uint32_t name_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_can_open_attachment(const uint8_t *path_ptr, uint32_t path_len);

int32_t zfl_core_parse_geo(
    const uint8_t *text_ptr, uint32_t text_len, double *out_lat, double *out_lon);

int32_t zfl_core_parse_deep_link(
    const uint8_t *uri_ptr, uint32_t uri_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_parse_markup_json(
    const uint8_t *text_ptr, uint32_t text_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_message_is_rtl(const uint8_t *text_ptr, uint32_t text_len);

int32_t zfl_core_ogg_reserve_bytes(
    uint64_t compressed_bytes, double duration_secs, uint8_t channels, uint64_t *out_bytes);

int32_t zfl_core_migrate_account_dir(
    const uint8_t *root_ptr, uint32_t root_len, const uint8_t *account_ptr, uint32_t account_len);

/* Exactly 1 denotes a matching production verifier. Invalid input returns 0. */
int32_t zfl_core_app_lock_verify(
    const uint8_t *verifier_ptr, uint32_t verifier_len, const uint8_t *pass_ptr, uint32_t pass_len);

int32_t zfl_core_app_lock_create(
    const uint8_t *pass_ptr, uint32_t pass_len, uint8_t *out, uint32_t cap, uint32_t *written);

uint32_t zfl_core_app_lock_wait_seconds(uint32_t failures);
int32_t zfl_core_giphy_page(const uint8_t *raw, uint32_t len, uint32_t offset,
                           uint8_t *out, uint32_t cap, uint32_t *written);
int32_t zfl_core_giphy_media_allowed(const uint8_t *raw, uint32_t len);

int32_t zfl_core_wsola_speed_up_f32(
    const float *in_ptr, uint32_t in_len, float factor, float *out_ptr, uint32_t out_cap, uint32_t *written);

int32_t zfl_core_validate_proxy_redacted(
    const uint8_t *proxy_ptr, uint32_t proxy_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_quarantine_session_atomic(
    const uint8_t *path_ptr, uint32_t path_len, uint64_t stamp, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_parse_vcard_json(
    const uint8_t *vcard_ptr, uint32_t vcard_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_redact_log(
    const uint8_t *log_ptr, uint32_t log_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_evaluate_cold_start_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_reconcile_accounts_json(
    const uint8_t *roster_ptr, uint32_t roster_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_filter_chats_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_label_catalog_op_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_pin_banner_op_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_build_calendar_index_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_format_transcript_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_mentions_rewrite_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_poll_creation_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_layout_album_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_crop_image_state_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_sticker_search_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_video_rate_step_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_memory_budget_check_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_privacy_snapshot_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_settings_migration_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

int32_t zfl_core_resolve_target_json(
    const uint8_t *input_ptr, uint32_t input_len, uint8_t *out, uint32_t cap, uint32_t *written);

#ifdef __cplusplus
}
#endif

#endif
