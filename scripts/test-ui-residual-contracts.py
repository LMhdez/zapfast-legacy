#!/usr/bin/env python3
"""A10-001 host behavior and active call sites for the five audited boundaries."""
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
C_TEST = r"""
#include "ZFLLifecycle.h"
#include <assert.h>

struct zfl_personal_archive { uint8_t mutation; };
static bool random_ready;
static unsigned random_requests;
static unsigned persisted;
static uint32_t cancelled_job = UINT32_MAX;

static bool nonce(uint8_t *buffer, size_t length) {
    assert(length == 12);
    random_requests++;
    memset(buffer, 17, length);
    return random_ready;
}

static int32_t persist(struct zfl_personal_archive *archive, const uint8_t *body,
                       uint32_t length, const uint8_t *nonce) {
    assert(length == 1 && nonce[11] == 17);
    archive->mutation = body[0];
    persisted++;
    return 0;
}

static int32_t update(uint32_t op, uint32_t job, const uint8_t *body, uint32_t length,
                      uint8_t *reply, uint32_t capacity, uint32_t *written) {
    assert(op == 2 && !body && length == 0 && reply && capacity == 1024 && *written == 0);
    cancelled_job = job;
    return 0;
}

int main(void) {
    struct zfl_personal_archive archive = {0};
    uint8_t body = 42, scratch[12] = {0};
    zfl_archive_persist_prepared_mutation(&archive, &body, 32769, scratch, nonce, persist);
    assert(random_requests == 0);
    zfl_archive_persist_prepared_mutation(&archive, &body, 1, scratch, nonce, persist);
    assert(persisted == 0 && random_requests == 1);
    random_ready = true;
    zfl_archive_persist_prepared_mutation(&archive, &body, 1, scratch, nonce, persist);
    assert(persisted == 1 && archive.mutation == 42);

    assert(zfl_voice_record_duration_seconds() == 300.0);
    assert(zfl_voice_record_current(3, 5, 3, 5, false));
    assert(!zfl_voice_record_current(4, 5, 3, 5, false));
    assert(!zfl_voice_record_current(3, 6, 3, 5, false));
    assert(!zfl_voice_record_current(3, 5, 3, 5, true));

    assert(zfl_presence_expired(121, 0));
    assert(!zfl_presence_expired(120, 0));
    assert(zfl_presence_expired(3, 4));
    assert(!zfl_presence_evict_candidate(true, false, 1, 0));
    assert(zfl_presence_evict_candidate(false, false, 100, 0));
    assert(zfl_presence_evict_candidate(false, true, 1, 2));
    assert(!zfl_presence_evict_candidate(false, true, 3, 2));

    zfl_cancel_batch_job(7, update);
    assert(cancelled_job == 7);
    int current, retired, releases = 0;
    if (zfl_media_menu_owner(&retired, &current)) releases++;
    assert(releases == 0);
    if (zfl_media_menu_owner(&current, &current)) releases++;
    assert(releases == 1);
}
"""

# Check active Objective-C handoffs separately from C policy behavior. UIKit and
# AVFoundation callbacks still require target qualification.
SITES = {
    "archive": (
        "- (void)persistArchiveMutation:", "- (void)start:",
        "zfl_archive_persist_prepared_mutation(self->_archive,body.bytes,body.length,nonce,",
    ),
    "recorder": (
        "- (void)toggleVoiceRecordingForDialog:(NSString*)dialog presenter:(UIViewController*)presenter {",
        "- (void)cancelVoiceRecordingForDialog:",
        "if(!rec||![rec recordForDuration:zfl_voice_record_duration_seconds()])",
    ),
    "presence": (
        '}else if([kind isEqual:@"chat_presence"]', '}else if([kind isEqual:@"local_notice"]',
        'if(zfl_presence_expired(nowUptime,[_presenceByDialog[k][@"at"] doubleValue]))',
    ),
    "batch": (
        "- (void)close {\n    _cancelled=YES;", "- (void)addFile",
        "zfl_cancel_batch_job((uint32_t)k,zfl_live_batch_state_op);",
    ),
    "menu": (
        "- (void)documentInteractionControllerDidDismissOpenInMenu:", "- (void)documentInteractionController:",
        "if(zfl_media_menu_owner((__bridge const void *)controller,(__bridge const void *)_mediaPreview))[self clearMedia];",
    ),
}

COMMENTS_OR_STRINGS = re.compile(r'/\*.*?\*/|//[^\n]*|"(?:\\.|[^"\\])*"', re.S)


class LiveUIBoundaryContracts(unittest.TestCase):
    def assert_active_handoff(self, source, site):
        start, end, expected = SITES[site]
        source = COMMENTS_OR_STRINGS.sub(lambda m: m[0] if m[0].startswith('"') else "", source)
        block = source.split(start, 1)[1].split(end, 1)[0]
        self.assertIn(expected, block, site)

    def test_active_calls_and_control_flow(self):
        source = (ROOT / "native/ui/ZFLLiveBackend.m").read_text()
        for site, (_, _, expected) in SITES.items():
            with self.subTest(site=site):
                self.assert_active_handoff(source, site)
                replacement = "if(NO&&zfl_presence_expired" + expected.split("zfl_presence_expired", 1)[1] if site == "presence" else ""
                mutated = source.replace(expected, "/* " + expected + " */ " + replacement, 1)
                self.assertNotEqual(mutated, source)
                with self.assertRaises(AssertionError):
                    self.assert_active_handoff(mutated, site)

    def run_policy(self, header):
        with tempfile.TemporaryDirectory(prefix="zfl-ui-contract-") as directory:
            directory = Path(directory)
            (directory / "ZFLLifecycle.h").write_text(header)
            (directory / "test.c").write_text(C_TEST)
            subprocess.run(["cc", "-std=c99", "-Wall", "-Wextra", "-Werror", "test.c", "-o", "test"],
                           cwd=directory, check=True)
            return subprocess.run(["./test"], cwd=directory, capture_output=True, text=True)

    def test_compiled_policy_and_behavior_mutations(self):
        header = (ROOT / "native/ui/ZFLLifecycle.h").read_text()
        result = self.run_policy(header)
        self.assertEqual(result.returncode, 0, result.stderr)
        for old, new, assertion in (
            ("persist(archive, body, (uint32_t)length, nonce);",
             "{ (void)archive; (void)body; (void)persist; }", "persisted == 1"),
            ("return 300.0;", "return 301.0;", "duration_seconds() == 300.0"),
            ("return age < 0 || age > 120.0;", "return age < 0;", "zfl_presence_expired(121, 0)"),
            ("update(2, job, NULL, 0, reply, sizeof(reply), &length);",
             "(void)job; (void)update; (void)reply; (void)length;", "cancelled_job == 7"),
            ("return controller == current;", "return controller != current;", "releases == 0"),
        ):
            with self.subTest(assertion=assertion):
                self.assertEqual(header.count(old), 1)
                result = self.run_policy(header.replace(old, new))
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(assertion, result.stderr)


if __name__ == "__main__":
    unittest.main()
