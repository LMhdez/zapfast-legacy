/* Synthetic tour driver (IMP-009): reads "<domain>\t<expect_rc>\t<input>" rows from stdin,
 * executes the REAL zfl_core C ABI per row and prints "RAN <domain> <rc> <ok>" lines. */
#include "zfl_core.h"
#include <stdio.h>
#include <string.h>

int main(void) {
    char line[4096];
    int executed = 0, failed = 0;
    while (fgets(line, sizeof line, stdin)) {
        size_t n = strlen(line);
        while (n && (line[n - 1] == 10 || line[n - 1] == 13)) line[--n] = 0;
        char *dom = line, *t1 = strchr(line, 9);
        if (!t1) continue;
        *t1++ = 0;
        char *t2 = strchr(t1, 9);
        if (!t2) continue;
        *t2++ = 0;
        int expect = 0, sign = 1;
        const char *e = t1;
        if (*e == 45) { sign = -1; e++; }
        for (; *e; e++) expect = expect * 10 + (*e - 48);
        expect *= sign;
        /* Rows are single-line; the two-character sequence backslash-n encodes a newline (vCard). */
        for (char *r = t2, *w2 = t2; ; r++) {
            if (r[0] == 92 && r[1] == 110) { *w2++ = 10; r++; continue; }
            *w2++ = *r;
            if (!*r) break;
        }
        const uint8_t *in = (const uint8_t *)t2;
        uint32_t len = (uint32_t)strlen(t2);
        uint8_t out[4096];
        uint32_t w = 0;
        double a = 0, b = 0;
        int rc = -99;
        if (!strcmp(dom, "rtl")) rc = zfl_core_message_is_rtl(in, len);
        else if (!strcmp(dom, "markup")) rc = zfl_core_parse_markup_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "geo")) rc = zfl_core_parse_geo(in, len, &a, &b);
        else if (!strcmp(dom, "vcard")) rc = zfl_core_parse_vcard_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "proxy")) rc = zfl_core_validate_proxy_redacted(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "ssrf")) rc = zfl_core_sanitize_link_preview_url(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "external")) rc = zfl_core_sanitize_external_url(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "filename")) rc = zfl_core_safe_filename(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "attach")) rc = zfl_core_can_open_attachment(in, len);
        else if (!strcmp(dom, "redact")) rc = zfl_core_redact_log(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "deeplink")) rc = zfl_core_parse_deep_link(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "filter_chats")) rc = zfl_core_filter_chats_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "label_catalog")) rc = zfl_core_label_catalog_op_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "pin_banner")) rc = zfl_core_pin_banner_op_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "calendar_index")) rc = zfl_core_build_calendar_index_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "transcript")) rc = zfl_core_format_transcript_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "mentions")) rc = zfl_core_mentions_rewrite_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "poll_create")) rc = zfl_core_poll_creation_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "album_layout")) rc = zfl_core_layout_album_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "crop_image")) rc = zfl_core_crop_image_state_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "sticker_search")) rc = zfl_core_sticker_search_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "video_rate")) rc = zfl_core_video_rate_step_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "memory_budget")) rc = zfl_core_memory_budget_check_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "privacy_snap")) rc = zfl_core_privacy_snapshot_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "settings_migr")) rc = zfl_core_settings_migration_json(in, len, out, sizeof out, &w);
        else if (!strcmp(dom, "resolve_target")) rc = zfl_core_resolve_target_json(in, len, out, sizeof out, &w);
        executed++;
        int ok = rc == expect;
        if (!ok) failed++;
        printf("RAN %s rc=%d expect=%d %s\n", dom, rc, expect, ok ? "ok" : "FAIL");
    }
    printf("TOUR executed=%d failed=%d\n", executed, failed);
    return failed ? 1 : 0;
}
