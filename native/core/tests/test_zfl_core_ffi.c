#include "zfl_core.h"

#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    assert(zfl_core_abi_version() == 1);

    uint8_t buf[2048];
    uint32_t written = 0;

    /* 1. Build identity must not expose Ninegram or 0.1.0 */
    assert(zfl_core_build_identity_json(buf, sizeof(buf), &written) == 0);
    assert(written > 0 && written < sizeof(buf));
    buf[written] = '\0';
    assert(strstr((const char *)buf, "ZapFast") != NULL);
    assert(strstr((const char *)buf, "0.1.0") == NULL);
    assert(strstr((const char *)buf, "Ninegram") == NULL);

    /* 2. SSRF & scheme blocking */
    const char *good_url = "https://example.org/docs?v=1";
    assert(zfl_core_sanitize_link_preview_url((const uint8_t *)good_url, (uint32_t)strlen(good_url), buf, sizeof(buf), &written) == 0);
    const char *ssrf = "https://127.0.0.1/secret";
    assert(zfl_core_sanitize_link_preview_url((const uint8_t *)ssrf, (uint32_t)strlen(ssrf), buf, sizeof(buf), &written) == 1);
    const char *js = "javascript:alert(1)";
    assert(zfl_core_sanitize_external_url((const uint8_t *)js, (uint32_t)strlen(js), buf, sizeof(buf), &written) == 1);

    /* 3. Filename sanitization + traversal defense */
    const char *bad_name = "../../evil\xE2\x80\xAE" "fdp.exe";
    assert(zfl_core_safe_filename((const uint8_t *)bad_name, (uint32_t)strlen(bad_name), buf, sizeof(buf), &written) == 0);
    buf[written] = '\0';
    assert(strcmp((const char *)buf, "evil_fdp.exe") == 0);
    const char *exe_path = "/tmp/invoice.pdf.exe";
    assert(zfl_core_can_open_attachment((const uint8_t *)exe_path, (uint32_t)strlen(exe_path)) == 0);
    const char *pdf_path = "/tmp/invoice.pdf";
    assert(zfl_core_can_open_attachment((const uint8_t *)pdf_path, (uint32_t)strlen(pdf_path)) == 1);

    /* 4. Geo parsing */
    double lat = 0.0, lon = 0.0;
    const char *coord = "37.7749, -122.4194";
    assert(zfl_core_parse_geo((const uint8_t *)coord, (uint32_t)strlen(coord), &lat, &lon) == 0);
    assert(fabs(lat - 37.7749) < 1e-6 && fabs(lon + 122.4194) < 1e-6);

    /* 5. BiDi & Markup */
    const char *rtl = "\xD9\x85\xD8\xB1\xD8\xAD\xD8\xA8\xD8\xA7";
    assert(zfl_core_message_is_rtl((const uint8_t *)rtl, (uint32_t)strlen(rtl)) == 1);
    const char *ltr = "Hello *world*";
    assert(zfl_core_message_is_rtl((const uint8_t *)ltr, (uint32_t)strlen(ltr)) == 0);
    assert(zfl_core_parse_markup_json((const uint8_t *)ltr, (uint32_t)strlen(ltr), buf, sizeof(buf), &written) == 0);
    buf[written] = '\0';
    assert(strstr((const char *)buf, "\"bold\":true") != NULL);

    /* 6. Ogg decoded duration reserve */
    uint64_t reserve = 0;
    assert(zfl_core_ogg_reserve_bytes(10240, 30.0, 1, &reserve) == 0);
    assert(reserve == 2880000ULL);
    assert(zfl_core_ogg_reserve_bytes(10240, 500.0, 2, &reserve) == 1);

    /* 7. App lock verifier rejection */
    const char *bad_ver = "pbkdf2-sha256$99999999$00$00";
    assert(zfl_core_app_lock_verify((const uint8_t *)bad_ver, (uint32_t)strlen(bad_ver), (const uint8_t *)"pw", 2) == 0);
    const uint8_t password[] = "fixture-secret";
    const uint8_t wrong[] = "fixture-wrong";
    uint8_t first[128], second[128];
    uint32_t first_len = 0, second_len = 0;
    assert(zfl_core_app_lock_create(password, sizeof(password) - 1, first, sizeof(first), &first_len) == 0);
    assert(zfl_core_app_lock_create(password, sizeof(password) - 1, second, sizeof(second), &second_len) == 0);
    assert(first_len == second_len && memcmp(first, second, first_len) != 0);
    assert(zfl_core_app_lock_verify(first, first_len, password, sizeof(password) - 1) == 1);
    assert(zfl_core_app_lock_verify(first, first_len, wrong, sizeof(wrong) - 1) == 0);
    assert(zfl_core_app_lock_verify(first, first_len - 1, password, sizeof(password) - 1) == 0);
    assert(zfl_core_app_lock_verify(NULL, first_len, password, sizeof(password) - 1) == 0);
    assert(zfl_core_app_lock_create(wrong, 5, second, sizeof(second), &second_len) == -1 && second_len == 0);
    assert(zfl_core_app_lock_wait_seconds(2) == 0);
    assert(zfl_core_app_lock_wait_seconds(3) == 1);
    assert(zfl_core_app_lock_wait_seconds(4) == 2);
    assert(zfl_core_app_lock_wait_seconds(UINT32_MAX) == 30);

    /* 8. Proxy redaction & invalid scheme rejection */
    const char *proxy = "socks5h://u:topsecret@127.0.0.1:1080";
    assert(zfl_core_validate_proxy_redacted((const uint8_t *)proxy, (uint32_t)strlen(proxy), buf, sizeof(buf), &written) == 0);
    buf[written] = '\0';
    assert(strstr((const char *)buf, "topsecret") == NULL);
    assert(strstr((const char *)buf, "u:***@127.0.0.1:1080") != NULL);
    const char *bad_proxy = "ftp://127.0.0.1:21";
    assert(zfl_core_validate_proxy_redacted((const uint8_t *)bad_proxy, (uint32_t)strlen(bad_proxy), buf, sizeof(buf), &written) == 1);

    /* 9. vCard parsing */
    const char *vc = "BEGIN:VCARD\nVERSION:3.0\nFN:Ada Lovelace\nTEL:+15550001111\nEND:VCARD";
    assert(zfl_core_parse_vcard_json((const uint8_t *)vc, (uint32_t)strlen(vc), buf, sizeof(buf), &written) == 0);
    buf[written] = '\0';
    assert(strstr((const char *)buf, "Ada Lovelace") != NULL);

    /* 10. Diagnostic log redaction */
    const char *raw_log = "peer=15550001111@s.whatsapp.net proxy=socks5://u:pw@1.2.3.4:1080 ok";
    assert(zfl_core_redact_log((const uint8_t *)raw_log, (uint32_t)strlen(raw_log), buf, sizeof(buf), &written) == 0);
    buf[written] = '\0';
    assert(strstr((const char *)buf, "15550001111") == NULL);
    assert(strstr((const char *)buf, "[REDACTED]") != NULL);

    /* 11. Cold-start state machine & account roster reconciliation (A14-003/004) */
    const char *cs_in = "{\"app_locked\":false,\"session_status\":1,\"auto_connect_authorized\":true,\"direct_consent\":false}";
    assert(zfl_core_evaluate_cold_start_json((const uint8_t *)cs_in, (uint32_t)strlen(cs_in), buf, sizeof(buf), &written) == 0);
    buf[written] = '\0';
    assert(strstr((const char *)buf, "\"stored_linked\"") != NULL);
    assert(strstr((const char *)buf, "\"restore_history\":true") != NULL);
    assert(strstr((const char *)buf, "\"auto_connect\":true") != NULL);
    assert(strstr((const char *)buf, "\"allow_direct\":false") != NULL);

    const char *roster_in = "[{\"slot\":\"primary\",\"label\":\"Primary\",\"active\":false,\"session_status\":1},"
                            "{\"slot\":\"slot-02\",\"label\":\"Account 2\",\"active\":true,\"session_status\":0}]";
    assert(zfl_core_reconcile_accounts_json((const uint8_t *)roster_in, (uint32_t)strlen(roster_in), buf, sizeof(buf), &written) == 0);
    buf[written] = '\0';
    assert(strstr((const char *)buf, "\"active_slot\":\"primary\"") != NULL);
    assert(strstr((const char *)buf, "\"healed_from_empty_slot\":true") != NULL);
    assert(strstr((const char *)buf, "slot-02") != NULL);

    /* 12. 15 newly wired parity FFI exports */
    uint8_t big[8192];
    const char *chats_in =
        "{\"chip\":\"All\",\"chats\":[{\"dialog_id\":\"a\",\"is_group\":false,\"is_favorite\":false,\"is_archived\":false,\"is_locked\":false,\"pinned_rank\":null,\"unread_count\":1,\"label_ids\":[\"l1\"],\"last_timestamp\":20},"
        "{\"dialog_id\":\"locked\",\"is_group\":false,\"is_favorite\":false,\"is_archived\":false,\"is_locked\":true,\"pinned_rank\":null,\"unread_count\":3,\"label_ids\":[],\"last_timestamp\":99}]}";
    assert(zfl_core_filter_chats_json((const uint8_t *)chats_in, (uint32_t)strlen(chats_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"dialog_ids\":[\"a\"]") != NULL);

    const char *lbl_in = "{\"op\":\"add\",\"id\":\"l1\",\"name\":\"Work\",\"color_hex\":\"#00a884\",\"labels\":[]}";
    assert(zfl_core_label_catalog_op_json((const uint8_t *)lbl_in, (uint32_t)strlen(lbl_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"ok\":true") != NULL && strstr((const char *)big, "\"Work\"") != NULL);

    const char *pin_in = "{\"op\":\"pin\",\"msg_id\":\"m4\",\"pinned_ids\":[\"m3\",\"m2\",\"m1\"],\"active_index\":0}";
    assert(zfl_core_pin_banner_op_json((const uint8_t *)pin_in, (uint32_t)strlen(pin_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "[\"m4\",\"m3\",\"m2\"]") != NULL);

    const char *cal_in = "{\"messages\":[{\"id\":\"m1\",\"ts\":1700000000},{\"id\":\"m2\",\"ts\":1700000100}]}";
    assert(zfl_core_build_calendar_index_json((const uint8_t *)cal_in, (uint32_t)strlen(cal_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"first_msg_id\":\"m1\"") != NULL);

    const char *tr_in = "{\"copied\":\"hi\\nyo\",\"rows\":[{\"header\":\"[1] A: \",\"body\":\"hi\"},{\"header\":\"[2] B: \",\"body\":\"yo\"}]}";
    assert(zfl_core_format_transcript_json((const uint8_t *)tr_in, (uint32_t)strlen(tr_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "[1] A: hi") != NULL);

    const char *mnt_in = "{\"text\":\"hey @todos\",\"alias\":\"todos\",\"query\":\"tó\"}";
    assert(zfl_core_mentions_rewrite_json((const uint8_t *)mnt_in, (uint32_t)strlen(mnt_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"text\":\"hey @all\"") != NULL && strstr((const char *)big, "\"has_everyone\":true") != NULL && strstr((const char *)big, "\"query_matches\":true") != NULL);

    const char *poll_in = "{\"title\":\"Lunch?\",\"options\":[\"Tacos\",\"Sushi\"],\"selectable_count\":1}";
    assert(zfl_core_poll_creation_json((const uint8_t *)poll_in, (uint32_t)strlen(poll_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"sha256_hex\"") != NULL && strstr((const char *)big, "\"Lunch?\"") != NULL);

    const char *alb_in = "{\"count\":6,\"same_sender\":true,\"prev_ts\":100,\"next_ts\":115,\"is_media\":true,\"current_group_len\":2}";
    assert(zfl_core_layout_album_json((const uint8_t *)alb_in, (uint32_t)strlen(alb_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"overflow_count\":2") != NULL && strstr((const char *)big, "\"can_group\":true") != NULL);

    const char *crop_in = "{\"op\":\"rotate_cw\",\"state\":{\"left\":0.0,\"top\":0.0,\"right\":1.0,\"bottom\":1.0,\"quarter_turns\":1}}";
    assert(zfl_core_crop_image_state_json((const uint8_t *)crop_in, (uint32_t)strlen(crop_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"quarter_turns\":2") != NULL);

    const char *stk_in = "{\"query\":\"frog\",\"recent\":[\"/s/frog.webp\"],\"emojis\":{\"/s/frog.webp\":[\"🐸\"]}}";
    assert(zfl_core_sticker_search_json((const uint8_t *)stk_in, (uint32_t)strlen(stk_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "/s/frog.webp") != NULL);

    const char *vrate_in1 = "{\"call_id\":\"c-ffi-1\",\"event\":\"loss\",\"elapsed_ms\":1000,\"fraction_lost\":128}";
    assert(zfl_core_video_rate_step_json((const uint8_t *)vrate_in1, (uint32_t)strlen(vrate_in1), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"changed\":true") != NULL);
    const char *vrate_in2 = "{\"call_id\":\"c-ffi-1\",\"event\":\"send_drops\",\"elapsed_ms\":2000}";
    assert(zfl_core_video_rate_step_json((const uint8_t *)vrate_in2, (uint32_t)strlen(vrate_in2), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"tier_name\":\"480p\"") != NULL);

    const char *mb_in = "{\"texture_limit\":1000,\"animation_limit\":500,\"entries\":[{\"key\":\"a\",\"bytes\":600,\"animated\":false},{\"key\":\"b\",\"bytes\":600,\"animated\":false}],\"visible_keys\":[\"b\"]}";
    assert(zfl_core_memory_budget_check_json((const uint8_t *)mb_in, (uint32_t)strlen(mb_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"texture_used\":600") != NULL);

    const char *priv_in = "{\"op\":\"apply_fetch\",\"fetched\":{\"last\":\"contacts\",\"profile\":\"all\"}}";
    assert(zfl_core_privacy_snapshot_json((const uint8_t *)priv_in, (uint32_t)strlen(priv_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"editable\":true") != NULL && strstr((const char *)big, "\"value_wire\":\"contacts\"") != NULL);

    const char *set_in = "{\"op\":\"migrate\",\"settings_json\":{\"theme\":\"WhatsApp Dark\"}}";
    assert(zfl_core_settings_migration_json((const uint8_t *)set_in, (uint32_t)strlen(set_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"whatsapp_dark\"") != NULL && strstr((const char *)big, "\"schema_version\":1") != NULL);

    const char *tgt_in = "https://wa.me/15551234567?text=hello%20world";
    assert(zfl_core_resolve_target_json((const uint8_t *)tgt_in, (uint32_t)strlen(tgt_in), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "15551234567@s.whatsapp.net") != NULL && strstr((const char *)big, "hello world") != NULL);

    /* 13. A15 Objective-C <-> Rust schema enforcement (negative + positive + resize) */
    const char *bad_roster = "[{\"slot\":\"primary\",\"active\":true,\"session_status\":1}]";
    assert(zfl_core_reconcile_accounts_json((const uint8_t *)bad_roster, (uint32_t)strlen(bad_roster), buf, sizeof(buf), &written) == 1);

    const char *objc_roster =
        "[{\"slot\":\"primary\",\"label\":\"Primary Account\",\"active\":false,\"session_status\":1,"
        "\"subtitle\":\"15551230000@s.whatsapp.net\",\"direct_consent\":true,\"auto_connect_authorized\":true,\"unlinked_confirmed\":false},"
        "{\"slot\":\"slot-deadbeef\",\"label\":\"Account 2\",\"active\":true,\"session_status\":0,"
        "\"direct_consent\":false,\"auto_connect_authorized\":false,\"unlinked_confirmed\":false}]";
    uint8_t tiny[32];
    uint32_t need = 0;
    assert(zfl_core_reconcile_accounts_json((const uint8_t *)objc_roster, (uint32_t)strlen(objc_roster), tiny, sizeof(tiny), &need) == 2);
    assert(need > sizeof(tiny));
    assert(zfl_core_reconcile_accounts_json((const uint8_t *)objc_roster, (uint32_t)strlen(objc_roster), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"active_slot\":\"primary\"") != NULL);
    assert(strstr((const char *)big, "\"healed_from_empty_slot\":true") != NULL);
    assert(strstr((const char *)big, "\"selected_slot\"") == NULL);
    assert(strstr((const char *)big, "\"fallback_from_empty_slot\"") == NULL);

    const char *cs_objc =
        "{\"app_locked\":false,\"session_status\":1,\"server_unlinked\":false,"
        "\"network_unavailable\":false,\"reconnecting\":false,\"auto_connect_authorized\":true,\"direct_consent\":false}";
    assert(zfl_core_evaluate_cold_start_json((const uint8_t *)cs_objc, (uint32_t)strlen(cs_objc), big, sizeof(big), &written) == 0);
    big[written] = '\0';
    assert(strstr((const char *)big, "\"state\":\"stored_linked\"") != NULL);
    assert(strstr((const char *)big, "\"status_text\":\"") != NULL);
    assert(strstr((const char *)big, "\"status_label\"") == NULL);
    assert(strstr((const char *)big, "\"allow_direct\":false") != NULL);

    printf("PASS: zfl_core C99 FFI positive and negative assertions\n");
    return 0;
}
