#ifndef ZFL_LIFECYCLE_H
#define ZFL_LIFECYCLE_H
#include <stdbool.h>
// Main-thread policy only. The caller owns the engine and authorization.
typedef struct {
    bool active, running, stopping, authenticated, permitted, pending, clean, direct;
} ZFLLifecycle;
static inline bool zfl_lifecycle_start(ZFLLifecycle *s,bool permitted,bool direct){
    if(!s->active||s->running)return false;
    s->running=true;s->stopping=false;s->authenticated=false;
    s->permitted=permitted;s->direct=direct;s->pending=false;s->clean=false;return true;
}
static inline void zfl_lifecycle_connected(ZFLLifecycle *s){if(s->running&&!s->stopping)s->authenticated=true;}
static inline void zfl_lifecycle_disarm(ZFLLifecycle *s){s->pending=false;s->permitted=false;}
static inline bool zfl_lifecycle_background(ZFLLifecycle *s,bool session,bool uncertain){
    s->active=false;
    (void)session;(void)uncertain;
    // RED: legacy behavior stops the engine but does not remember resume intent.
    if(!s->running||s->stopping)return false;
    s->stopping=true;return true;
}
static inline void zfl_lifecycle_foreground(ZFLLifecycle *s){s->active=true;}
static inline void zfl_lifecycle_stop(ZFLLifecycle *s){zfl_lifecycle_disarm(s);if(s->running)s->stopping=true;}
static inline void zfl_lifecycle_terminal(ZFLLifecycle *s,bool clean){s->clean=clean;if(!clean)zfl_lifecycle_disarm(s);}
static inline void zfl_lifecycle_destroyed(ZFLLifecycle *s,bool joined){s->running=false;s->stopping=false;s->authenticated=false;if(!joined||!s->clean)zfl_lifecycle_disarm(s);}
static inline bool zfl_lifecycle_take_resume(ZFLLifecycle *s,bool session){
    (void)s;(void)session;return false;
}
#endif
