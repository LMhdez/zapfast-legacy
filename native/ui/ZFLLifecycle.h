#ifndef ZFL_LIFECYCLE_H
#define ZFL_LIFECYCLE_H
#include <stdbool.h>
#include <stddef.h>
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
#endif
