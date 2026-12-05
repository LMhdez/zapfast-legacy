#ifndef ZFL_LIFECYCLE_H
#define ZFL_LIFECYCLE_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
// Notification eligibility is independent of transport recovery. No history replay.
#define ZFL_NOTIFICATION_LIMIT 1024u
static inline bool zfl_notification_accept(bool authenticated,bool incoming,bool fresh,bool duplicate,size_t seen){
    return authenticated&&incoming&&fresh&&!duplicate&&seen<ZFL_NOTIFICATION_LIMIT;
}
static inline bool zfl_notification_fresh(double timestamp,double now){
    return timestamp>0&&now>0&&timestamp>=now-120.0&&timestamp<=now+5.0;
}
static inline bool zfl_notification_unread(bool foreground,bool visible){return !foreground||!visible;}
static inline bool zfl_notification_alert(bool foreground,bool allowed){return !foreground&&allowed;}

// Host-testable policies used at the live backend's asynchronous boundaries.
struct zfl_personal_archive;
typedef int32_t (*ZFLArchiveMutationFn)(struct zfl_personal_archive *, const uint8_t *, uint32_t, const uint8_t *);
typedef bool (*ZFLArchiveNonceFn)(uint8_t *, size_t);
static inline void zfl_archive_persist_prepared_mutation(
    struct zfl_personal_archive *archive, const uint8_t *body, size_t length,
    uint8_t nonce[12], ZFLArchiveNonceFn random, ZFLArchiveMutationFn persist
) {
    if (length > 0 && length <= 32768 && random(nonce, 12)) persist(archive, body, (uint32_t)length, nonce);
}

static inline double zfl_voice_record_duration_seconds(void) { return 300.0; }
static inline bool zfl_voice_record_current(
    size_t archive_generation, size_t capture_generation, size_t expected_archive,
    size_t expected_capture, bool cancelled
) {
    return archive_generation == expected_archive && capture_generation == expected_capture && !cancelled;
}

static inline bool zfl_presence_expired(double now, double observed) {
    double age = now - observed;
    return age < 0 || age > 120.0;
}
static inline bool zfl_presence_evict_candidate(bool visible, bool have_oldest, double observed, double oldest) {
    return !visible && (!have_oldest || observed < oldest);
}

typedef int32_t (*ZFLBatchStateFn)(uint32_t, uint32_t, const uint8_t *, uint32_t, uint8_t *, uint32_t, uint32_t *);
static inline void zfl_cancel_batch_job(uint32_t job, ZFLBatchStateFn update) {
    uint8_t reply[1024];
    uint32_t length = 0;
    update(2, job, NULL, 0, reply, sizeof(reply), &length);
}

static inline bool zfl_media_menu_owner(const void *controller, const void *current) {
    return controller == current;
}

// Main-thread policy only. The caller owns the engine and authorization.
typedef struct {
    bool active, running, stopping, authenticated, permitted, pending, clean, direct;
    bool network_pending, network_used;
} ZFLLifecycle;
static inline bool zfl_lifecycle_start(ZFLLifecycle *s,bool permitted,bool direct){
    if(!s->active||s->running)return false;
    s->running=true;s->stopping=false;s->authenticated=false;
    s->permitted=permitted;s->direct=direct;s->pending=false;s->clean=false;
    s->network_pending=false;s->network_used=false;return true;
}
static inline void zfl_lifecycle_connected(ZFLLifecycle *s){if(s->running&&!s->stopping)s->authenticated=true;}
static inline void zfl_lifecycle_disarm(ZFLLifecycle *s){s->pending=false;s->permitted=false;s->network_pending=false;}
static inline bool zfl_lifecycle_background(ZFLLifecycle *s,bool session,bool uncertain){
    s->active=false;
    if(s->network_pending)zfl_lifecycle_disarm(s);
    if(!s->running||s->stopping)return false;
    s->pending=s->permitted&&s->authenticated&&session&&!uncertain;
    if(uncertain)zfl_lifecycle_disarm(s);
    s->stopping=true;return true;
}
static inline void zfl_lifecycle_foreground(ZFLLifecycle *s){s->active=true;}
static inline void zfl_lifecycle_stop(ZFLLifecycle *s){zfl_lifecycle_disarm(s);if(s->running)s->stopping=true;}
static inline void zfl_lifecycle_terminal(ZFLLifecycle *s,bool clean){s->clean=clean;if(!clean)zfl_lifecycle_disarm(s);}
static inline void zfl_lifecycle_destroyed(ZFLLifecycle *s,bool joined){s->running=false;s->stopping=false;s->authenticated=false;if(!joined||!s->clean)zfl_lifecycle_disarm(s);}
static inline bool zfl_lifecycle_take_resume(ZFLLifecycle *s,bool session){
    if(!s->active||s->running||s->stopping||!s->pending||!s->clean)return false;
    if(!session){zfl_lifecycle_disarm(s);return false;}
    s->pending=false;s->network_pending=false;return true;
}
// Recovery is distinct from a normal foreground transition.
// Explicitly authorized recovery must never reuse the old engine's commands.
static inline bool zfl_lifecycle_network_lost(ZFLLifecycle *s,bool retryable,bool session,bool uncertain){
    if(s->stopping)return false;
    bool eligible=s->active&&s->running&&s->authenticated&&s->permitted&&
        !s->network_used&&retryable&&session&&!uncertain;
    if(!eligible){zfl_lifecycle_stop(s);return false;}
    s->network_used=true;s->network_pending=true;s->pending=true;s->stopping=true;
    return true;
}
// Same offline policy exercised by the physical presentation contract.
static inline bool zfl_lifecycle_contract(void){
    ZFLLifecycle s={0};
    zfl_lifecycle_foreground(&s);
    if(zfl_lifecycle_take_resume(&s,true)||!zfl_lifecycle_start(&s,true,true))return false;
    zfl_lifecycle_connected(&s);
    if(!zfl_lifecycle_background(&s,true,false)||zfl_lifecycle_background(&s,true,false))return false;
    zfl_lifecycle_foreground(&s);
    if(zfl_lifecycle_take_resume(&s,true))return false;
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    if(!zfl_lifecycle_take_resume(&s,true)||!s.direct||zfl_lifecycle_take_resume(&s,true))return false;
    if(!zfl_lifecycle_start(&s,true,false))return false;
    zfl_lifecycle_connected(&s);
    if(!zfl_lifecycle_background(&s,true,true))return false;
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    zfl_lifecycle_foreground(&s);return !zfl_lifecycle_take_resume(&s,true);
}

// Canonical VoIP call states (shared across Rust FFI, Objective-C UI, and C host tests).
typedef enum {
    ZFL_VOIP_IDLE = 0,
    ZFL_VOIP_RINGING = 1,
    ZFL_VOIP_DIALING = 2,
    ZFL_VOIP_CONNECTING = 3,
    ZFL_VOIP_ACTIVE = 4
} ZFLVoipState;

static inline bool zfl_voip_transition_valid(uint32_t from_state, uint32_t to_state) {
    if (to_state == ZFL_VOIP_IDLE) return true;
    if (from_state == to_state) return true;
    switch (from_state) {
        case ZFL_VOIP_IDLE:
            return to_state == ZFL_VOIP_RINGING || to_state == ZFL_VOIP_DIALING || to_state == ZFL_VOIP_CONNECTING;
        case ZFL_VOIP_RINGING:
            return to_state == ZFL_VOIP_CONNECTING;
        case ZFL_VOIP_DIALING:
            return to_state == ZFL_VOIP_RINGING || to_state == ZFL_VOIP_CONNECTING;
        case ZFL_VOIP_CONNECTING:
            return to_state == ZFL_VOIP_ACTIVE;
        case ZFL_VOIP_ACTIVE:
            return false;
        default:
            return false;
    }
}

static inline const char *zfl_voip_state_label_c(uint32_t state, bool is_incoming) {
    switch (state) {
        case ZFL_VOIP_RINGING: return is_incoming ? "Incoming call..." : "Ringing...";
        case ZFL_VOIP_DIALING: return "Dialing...";
        case ZFL_VOIP_CONNECTING: return "Connecting...";
        case ZFL_VOIP_ACTIVE: return "Connected";
        case ZFL_VOIP_IDLE: return "Ended";
        default: return "Ended";
    }
}

#define ZFL_VOIP_MAX_DECODER_STREAMS 4u
#define ZFL_VOIP_MAX_AUDIO_STREAMS 4u
#define ZFL_OPUS_MAX_FRAME_SAMPLES 1920u

typedef struct {
    bool in_use;
    uint32_t pid;
    uint64_t stream_key;
    uint64_t generation;
    uint64_t slot_epoch;
    uint64_t last_used_seq;
    uint8_t sps[256];
    size_t sps_len;
    uint8_t pps[256];
    size_t pps_len;
    bool waiting_for_idr;
    void *vt_dec;
    void *fmt_desc;
} ZFLVoipDecoderSlot;

typedef void (*ZFLVoipDecoderSlotDisposeFn)(ZFLVoipDecoderSlot *slot, void *ctx);

typedef struct {
    uint64_t active_generation;
    uint64_t use_seq;
    uint64_t next_slot_epoch;
    ZFLVoipDecoderSlot slots[ZFL_VOIP_MAX_DECODER_STREAMS];
} ZFLVoipDecoderPool;

typedef struct {
    uint64_t generation;
    uint64_t slot_epoch;
    uint32_t orientation;
} ZFLVoipDecodeFrameTag;

typedef struct {
    bool in_use;
    uint64_t stream_key;
    uint64_t generation;
    uint64_t last_used_seq;
    bool has_rx_audio;
    uint32_t plc_streak;
    void *opus_dec;
} ZFLVoipAudioDecoderSlot;

typedef void (*ZFLVoipAudioSlotDisposeFn)(ZFLVoipAudioDecoderSlot *slot, void *ctx);

typedef struct {
    uint64_t active_generation;
    uint64_t use_seq;
    ZFLVoipAudioDecoderSlot slots[ZFL_VOIP_MAX_AUDIO_STREAMS];
} ZFLVoipAudioDecoderPool;

static inline void zfl_voip_slot_clear(ZFLVoipDecoderSlot *slot, ZFLVoipDecoderSlotDisposeFn dispose_fn, void *ctx) {
    if (!slot) return;
    if (dispose_fn && (slot->vt_dec || slot->fmt_desc)) {
        dispose_fn(slot, ctx);
    }
    memset(slot, 0, sizeof(*slot));
    slot->waiting_for_idr = true;
}

static inline void zfl_voip_decoder_pool_reset(ZFLVoipDecoderPool *pool, ZFLVoipDecoderSlotDisposeFn dispose_fn, void *ctx) {
    if (!pool) return;
    for (size_t i = 0; i < ZFL_VOIP_MAX_DECODER_STREAMS; i++) {
        zfl_voip_slot_clear(&pool->slots[i], dispose_fn, ctx);
    }
    pool->active_generation = 0;
}

static inline ZFLVoipDecoderSlot *zfl_voip_decoder_pool_lookup_epoch(
    ZFLVoipDecoderPool *pool,
    uint64_t generation,
    uint64_t slot_epoch
) {
    if (!pool || generation == 0 || slot_epoch == 0 || pool->active_generation != generation) return NULL;
    for (size_t i = 0; i < ZFL_VOIP_MAX_DECODER_STREAMS; i++) {
        ZFLVoipDecoderSlot *s = &pool->slots[i];
        if (s->in_use && s->generation == generation && s->slot_epoch == slot_epoch) {
            return s;
        }
    }
    return NULL;
}

static inline ZFLVoipDecoderSlot *zfl_voip_decoder_pool_select_key(
    ZFLVoipDecoderPool *pool,
    uint64_t generation,
    uint64_t stream_key,
    uint32_t pid,
    ZFLVoipDecoderSlotDisposeFn dispose_fn,
    void *ctx
) {
    if (!pool || generation == 0 || stream_key == 0) return NULL;
    if (pool->active_generation != generation) {
        zfl_voip_decoder_pool_reset(pool, dispose_fn, ctx);
        pool->active_generation = generation;
    }
    size_t empty_idx = ZFL_VOIP_MAX_DECODER_STREAMS;
    size_t lru_idx = 0;
    uint64_t min_seq = UINT64_MAX;
    for (size_t i = 0; i < ZFL_VOIP_MAX_DECODER_STREAMS; i++) {
        ZFLVoipDecoderSlot *s = &pool->slots[i];
        if (s->in_use) {
            if (s->stream_key == stream_key && s->generation == generation) {
                s->pid = pid;
                s->last_used_seq = ++pool->use_seq;
                return s;
            }
            if (s->last_used_seq < min_seq) {
                min_seq = s->last_used_seq;
                lru_idx = i;
            }
        } else if (empty_idx == ZFL_VOIP_MAX_DECODER_STREAMS) {
            empty_idx = i;
        }
    }
    size_t chosen = (empty_idx < ZFL_VOIP_MAX_DECODER_STREAMS) ? empty_idx : lru_idx;
    ZFLVoipDecoderSlot *target = &pool->slots[chosen];
    zfl_voip_slot_clear(target, dispose_fn, ctx);
    target->in_use = true;
    target->pid = pid;
    target->stream_key = stream_key;
    target->generation = generation;
    target->slot_epoch = ++pool->next_slot_epoch;
    target->last_used_seq = ++pool->use_seq;
    target->waiting_for_idr = true;
    return target;
}

static inline ZFLVoipDecoderSlot *zfl_voip_decoder_pool_select(
    ZFLVoipDecoderPool *pool,
    uint64_t generation,
    uint32_t pid,
    ZFLVoipDecoderSlotDisposeFn dispose_fn,
    void *ctx
) {
    return zfl_voip_decoder_pool_select_key(pool, generation, ((uint64_t)pid) + 1u, pid, dispose_fn, ctx);
}

static inline void zfl_voip_audio_slot_clear(ZFLVoipAudioDecoderSlot *slot, ZFLVoipAudioSlotDisposeFn dispose_fn, void *ctx) {
    if (!slot) return;
    if (dispose_fn && slot->opus_dec) {
        dispose_fn(slot, ctx);
    }
    memset(slot, 0, sizeof(*slot));
}

static inline void zfl_voip_audio_pool_reset(ZFLVoipAudioDecoderPool *pool, ZFLVoipAudioSlotDisposeFn dispose_fn, void *ctx) {
    if (!pool) return;
    for (size_t i = 0; i < ZFL_VOIP_MAX_AUDIO_STREAMS; i++) {
        zfl_voip_audio_slot_clear(&pool->slots[i], dispose_fn, ctx);
    }
    pool->active_generation = 0;
}

static inline ZFLVoipAudioDecoderSlot *zfl_voip_audio_pool_select(
    ZFLVoipAudioDecoderPool *pool,
    uint64_t generation,
    uint64_t stream_key,
    ZFLVoipAudioSlotDisposeFn dispose_fn,
    void *ctx
) {
    if (!pool || generation == 0 || stream_key == 0) return NULL;
    if (pool->active_generation != generation) {
        zfl_voip_audio_pool_reset(pool, dispose_fn, ctx);
        pool->active_generation = generation;
    }
    size_t empty_idx = ZFL_VOIP_MAX_AUDIO_STREAMS;
    size_t lru_idx = 0;
    uint64_t min_seq = UINT64_MAX;
    for (size_t i = 0; i < ZFL_VOIP_MAX_AUDIO_STREAMS; i++) {
        ZFLVoipAudioDecoderSlot *s = &pool->slots[i];
        if (s->in_use) {
            if (s->stream_key == stream_key && s->generation == generation) {
                s->last_used_seq = ++pool->use_seq;
                return s;
            }
            if (s->last_used_seq < min_seq) {
                min_seq = s->last_used_seq;
                lru_idx = i;
            }
        } else if (empty_idx == ZFL_VOIP_MAX_AUDIO_STREAMS) {
            empty_idx = i;
        }
    }
    size_t chosen = (empty_idx < ZFL_VOIP_MAX_AUDIO_STREAMS) ? empty_idx : lru_idx;
    ZFLVoipAudioDecoderSlot *target = &pool->slots[chosen];
    zfl_voip_audio_slot_clear(target, dispose_fn, ctx);
    target->in_use = true;
    target->stream_key = stream_key;
    target->generation = generation;
    target->last_used_seq = ++pool->use_seq;
    return target;
}

static inline bool zfl_voip_decoder_slot_update_params(
    ZFLVoipDecoderSlot *slot,
    const uint8_t *sps,
    size_t sps_len,
    const uint8_t *pps,
    size_t pps_len,
    bool *out_changed
) {
    if (out_changed) *out_changed = false;
    if (!slot || !sps || !pps || sps_len == 0 || pps_len == 0 || sps_len > sizeof(slot->sps) || pps_len > sizeof(slot->pps)) {
        return false;
    }
    bool changed = (sps_len != slot->sps_len || pps_len != slot->pps_len ||
                    memcmp(sps, slot->sps, sps_len) != 0 || memcmp(pps, slot->pps, pps_len) != 0);
    if (changed) {
        memcpy(slot->sps, sps, sps_len);
        slot->sps_len = sps_len;
        memcpy(slot->pps, pps, pps_len);
        slot->pps_len = pps_len;
    }
    if (out_changed) *out_changed = changed;
    return true;
}

#ifndef ZFL_ENABLE_SYNTHETIC_BG_TEST
#define ZFL_ENABLE_SYNTHETIC_BG_TEST 0
#endif

static inline bool zfl_synthetic_bg_alert_eligible(bool authenticated, bool foreground, bool redacted) {
#if ZFL_ENABLE_SYNTHETIC_BG_TEST
    (void)redacted;
    return authenticated && !foreground;
#else
    (void)authenticated;
    (void)foreground;
    (void)redacted;
    return false;
#endif
}
#endif
