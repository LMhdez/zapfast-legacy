#import <Foundation/Foundation.h>
#include "zfl_abi.h"
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

_Static_assert(sizeof(void *) == 4, "ARMv7 pointer ABI");
_Static_assert(sizeof(zfl_event) == 16, "event size");
_Static_assert(offsetof(zfl_event, request_id) == 4, "request offset");
_Static_assert(offsetof(zfl_event, status) == 8, "status offset");
_Static_assert(offsetof(zfl_event, value) == 12, "value offset");

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "P31 FAIL line=%d\n", __LINE__); return 71; } } while (0)

static int wait_event(zfl_engine *e, zfl_event *event) {
    // Exercise polling on main thread; no blocking Rust wait or callback.
    // Test harness sleeps briefly, not a production UI polling schedule.
    NSTimeInterval deadline = [NSProcessInfo processInfo].systemUptime + 60.0;
    do {
        int32_t rc = zfl_poll(e, event);
        if (rc != ZFL_EMPTY) return rc;
        usleep(5000);
    } while ([NSProcessInfo processInfo].systemUptime < deadline);
    return ZFL_FAILED;
}

static int destroy_eventually(zfl_engine **slot) {
    NSTimeInterval deadline = [NSProcessInfo processInfo].systemUptime + 5.0;
    do {
        int32_t rc = zfl_destroy(slot);
        if (rc != ZFL_BUSY) return rc;
        usleep(5000);
    } while ([NSProcessInfo processInfo].systemUptime < deadline);
    return ZFL_FAILED;
}

int legacy_p31_probe(void) {
    @autoreleasepool {
        CHECK([NSThread isMainThread]);
        CHECK(zfl_abi_version() == 1);
        zfl_event ev = {77, 77, 77, 77};
        CHECK(zfl_poll(NULL, &ev) == ZFL_INVALID);
        CHECK(zfl_destroy(NULL) == ZFL_INVALID);
        zfl_engine *e = NULL;
        CHECK(zfl_destroy(&e) == ZFL_OK);
        CHECK(zfl_open_offline((const uint8_t *)"../existing", 11, &e) == ZFL_INVALID);
        CHECK(e == NULL);
        fprintf(stderr, "P31 ABI LAYOUT AND INPUT PASS\n");
        for (unsigned i = 0; i < 3; ++i) {
            char path[64];
            snprintf(path, sizeof(path), "p3-abi-%u.sqlite", i);
            CHECK(zfl_open_offline((const uint8_t *)path, (uint32_t)strlen(path), &e) == ZFL_OK);
            CHECK(e != NULL);
            CHECK(zfl_destroy(&e) == ZFL_BUSY);
            CHECK(zfl_probe(e, 1, 0) == ZFL_BUSY);
            CHECK(wait_event(e, &ev) == ZFL_OK && ev.kind == ZFL_READY && ev.status == ZFL_OK);
            CHECK(zfl_probe(e, 0, 0) == ZFL_INVALID);
            CHECK(zfl_probe(e, 1, 501) == ZFL_INVALID);
            CHECK(zfl_probe(e, 1, 0) == ZFL_OK);
            CHECK(zfl_probe(e, 2, 0) == ZFL_BUSY);
            CHECK(zfl_stop(e) == ZFL_BUSY);
            CHECK(wait_event(e, &ev) == ZFL_OK && ev.kind == ZFL_PROBE && ev.request_id == 1 && ev.status == 0 && ev.value == 0);
            CHECK(zfl_probe(e, 1, 0) == ZFL_INVALID);
            CHECK(zfl_probe(e, 2, 500) == ZFL_OK);
            CHECK(zfl_cancel(e, 99) == ZFL_STATE);
            CHECK(zfl_cancel(e, 2) == ZFL_OK);
            CHECK(wait_event(e, &ev) == ZFL_OK && ev.kind == ZFL_CANCELLED && ev.request_id == 2);
            CHECK(zfl_probe(e, 3, 0) == ZFL_OK);
            CHECK(wait_event(e, &ev) == ZFL_OK && ev.kind == ZFL_PROBE && ev.request_id == 3 && ev.value == 0);
            CHECK(zfl_stop(e) == ZFL_OK);
            CHECK(wait_event(e, &ev) == ZFL_OK && ev.kind == ZFL_STOPPED && ev.status == 0);
            CHECK(zfl_poll(e, &ev) == ZFL_EMPTY && ev.kind == ZFL_STOPPED);
            CHECK(zfl_probe(e, 4, 0) == ZFL_STATE);
            CHECK(destroy_eventually(&e) == ZFL_OK && e == NULL);
            CHECK(zfl_destroy(&e) == ZFL_OK);
            // Existing synthetic DB must not be reopened or overwritten.
            CHECK(zfl_open_offline((const uint8_t *)path, (uint32_t)strlen(path), &e) == ZFL_OK);
            CHECK(wait_event(e, &ev) == ZFL_OK && ev.kind == ZFL_ERROR && ev.status == ZFL_FAILED);
            CHECK(destroy_eventually(&e) == ZFL_OK && e == NULL);
            fprintf(stderr, "P31 LIFECYCLE PASS cycle=%u\n", i);
        }
        fprintf(stderr, "P31 BOUNDED QUEUE AND CANCELLATION PASS\n");
        fprintf(stderr, "P31 EXISTING DATABASE REFUSAL PASS\n");
        fprintf(stderr, "P31 MAIN THREAD POLLING PASS\n");
        fprintf(stderr, "P31 PASS\n");
        return 0;
    }
}
