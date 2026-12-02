#ifndef ZFL_ABI_H
#define ZFL_ABI_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

/* ABI v1, P3.1 offline qualification only.
 * One serialized owner thread per handle; use the UIKit main thread if desired.
 * No callbacks, shared borrowed buffers, or concurrent calls on one handle.
 * All non-null pointers must be valid, aligned, and non-aliasing for the call.
 * The caller owns a private cwd; offline open creates only a new synthetic
 * basename matching p3-abi-*.sqlite, never an existing account database.
 * out/slot must be initialized; ownership must never be copied.
 * Poll copies an event into caller-owned storage. EMPTY leaves out unchanged.
 * One pending operation/event; monotonically increasing nonzero request IDs.
 * Cancel is cooperative; a completed operation may win the race.
 * Stop requires idle (cancel/poll any pending operation first).
 * Destroy only after STOPPED or ERROR is consumed and the worker exits;
 * BUSY means retry later. Successful destruction clears the owning slot.
 * Do not use stale aliases. Rust panic=abort; no unwinding across this ABI.
 */
typedef struct zfl_engine zfl_engine;
typedef struct {
    uint32_t kind;
    uint32_t request_id;
    int32_t status;
    uint32_t value;
} zfl_event;

enum { ZFL_OK=0, ZFL_EMPTY=1, ZFL_BUSY=2, ZFL_INVALID=-1, ZFL_STATE=-2, ZFL_FAILED=-3 };
enum { ZFL_READY=1, ZFL_PROBE=2, ZFL_CANCELLED=3, ZFL_STOPPED=4, ZFL_ERROR=5 };

uint32_t zfl_abi_version(void);
int32_t zfl_open_offline(const uint8_t *path, uint32_t len, zfl_engine **out);
int32_t zfl_poll(zfl_engine *engine, zfl_event *out);
int32_t zfl_probe(zfl_engine *engine, uint32_t id, uint32_t delay_ms);
int32_t zfl_cancel(zfl_engine *engine, uint32_t id);
int32_t zfl_stop(zfl_engine *engine);
int32_t zfl_destroy(zfl_engine **slot);

#ifdef __cplusplus
}
#endif
#endif
