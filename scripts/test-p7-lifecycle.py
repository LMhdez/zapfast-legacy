#!/usr/bin/env python3
"""Compile the same main-thread lifecycle policy used by UIKit; no network."""
from pathlib import Path
import subprocess
import tempfile

root=Path(__file__).resolve().parents[1]
source=r'''
#include "ZFLLifecycle.h"
#include <assert.h>
#include <stdio.h>
static ZFLLifecycle session(bool opt,bool direct){
    ZFLLifecycle s={0};
    zfl_lifecycle_foreground(&s);
    assert(zfl_lifecycle_start(&s,opt,direct));
    assert(!zfl_lifecycle_start(&s,opt,direct));
    zfl_lifecycle_connected(&s);return s;
}
int main(void){
    // No implicit permission from a cold start or a pairing attempt.
    ZFLLifecycle s={0};
    assert(!zfl_lifecycle_start(&s,true,false));
    zfl_lifecycle_foreground(&s);
    assert(!zfl_lifecycle_take_resume(&s,true));
    s=session(false,true);
    assert(zfl_lifecycle_background(&s,true,false));
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    zfl_lifecycle_foreground(&s);assert(!zfl_lifecycle_take_resume(&s,true));
    // Foreground before teardown: exactly one resume after clean join.
    s=session(true,true);
    assert(zfl_lifecycle_background(&s,true,false));
    assert(!zfl_lifecycle_background(&s,true,false));
    zfl_lifecycle_foreground(&s);
    assert(!zfl_lifecycle_take_resume(&s,true));
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    if(!zfl_lifecycle_take_resume(&s,true)){
        fputs("LIFECYCLE RED: authenticated opt-in not resumed after clean join\n",stderr);return 1;
    }
    assert(s.direct&&!zfl_lifecycle_take_resume(&s,true));
    // Teardown before foreground, repeated active events and background.
    s=session(true,false);assert(zfl_lifecycle_background(&s,true,false));
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    assert(!zfl_lifecycle_take_resume(&s,true));
    zfl_lifecycle_foreground(&s);zfl_lifecycle_foreground(&s);
    assert(zfl_lifecycle_take_resume(&s,true));assert(!s.direct);
    assert(!zfl_lifecycle_take_resume(&s,true));
    // Revocation, pending send, missing database, unclean/missing terminal,
    // failed join, explicit disconnect while teardown is pending.
    for(int reason=0;reason<7;reason++){
        s=session(true,true);
        assert(zfl_lifecycle_background(&s,reason!=2,reason==1));
        if(reason==0)zfl_lifecycle_stop(&s);
        if(reason==3)zfl_lifecycle_disarm(&s);
        if(reason!=4)zfl_lifecycle_terminal(&s,reason!=5);
        zfl_lifecycle_destroyed(&s,reason!=6);
        zfl_lifecycle_foreground(&s);assert(!zfl_lifecycle_take_resume(&s,true));
    }
    // Existing session file disappearing after clean stop must disarm.
    s=session(true,true);assert(zfl_lifecycle_background(&s,true,false));
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    zfl_lifecycle_foreground(&s);assert(!zfl_lifecycle_take_resume(&s,false));
    assert(!zfl_lifecycle_take_resume(&s,true));
    // A pairing or unauthenticated connection is never resumed automatically.
    s=(ZFLLifecycle){0};zfl_lifecycle_foreground(&s);
    assert(zfl_lifecycle_start(&s,true,false));assert(zfl_lifecycle_background(&s,true,false));
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    zfl_lifecycle_foreground(&s);assert(!zfl_lifecycle_take_resume(&s,true));
    // A transient transport failure is eligible only after authentication,
    // with an explicit opt-in and no unresolved operations.
    s=session(true,true);
    if(!zfl_lifecycle_network_lost(&s,true,true,false)){
        fputs("NETWORK RED: authorized transient transport recovery missing\n",stderr);return 1;
    }
    assert(!zfl_lifecycle_take_resume(&s,true));
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    assert(zfl_lifecycle_take_resume(&s,true));assert(s.direct);
    assert(!zfl_lifecycle_take_resume(&s,true));
    for(int reason=0;reason<7;reason++){
        s=session(reason!=0,true);
        if(reason==1)s.authenticated=false;
        if(reason==2)s.active=false;
        assert(!zfl_lifecycle_network_lost(&s,reason!=3,reason!=4,reason==5||reason==6));
        zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
        zfl_lifecycle_foreground(&s);assert(!zfl_lifecycle_take_resume(&s,true));
    }
    // A duplicate disconnect must not create another attempt.
    s=session(true,false);assert(zfl_lifecycle_network_lost(&s,true,true,false));
    assert(!zfl_lifecycle_network_lost(&s,true,true,false));
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    assert(zfl_lifecycle_take_resume(&s,true));assert(!zfl_lifecycle_take_resume(&s,true));
    // Background during a network recovery cancels it, even after join.
    for(int phase=0;phase<2;phase++){
        s=session(true,false);assert(zfl_lifecycle_network_lost(&s,true,true,false));
        if(phase){zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);}
        zfl_lifecycle_background(&s,true,false);
        if(!phase){zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);}
        zfl_lifecycle_foreground(&s);assert(!zfl_lifecycle_take_resume(&s,true));
    }
    s=session(true,false);assert(zfl_lifecycle_network_lost(&s,true,true,false));
    zfl_lifecycle_terminal(&s,true);zfl_lifecycle_destroyed(&s,true);
    assert(zfl_lifecycle_take_resume(&s,true));
    bool used=s.network_used;
    assert(zfl_lifecycle_start(&s,true,false));s.network_used=used;
    zfl_lifecycle_connected(&s);
    assert(!zfl_lifecycle_network_lost(&s,true,true,false));
    assert(!s.pending);
    assert(zfl_lifecycle_contract());
    puts("PASS: foreground lifecycle policy, one-shot opt-in and fail-closed teardown");
    return 0;
}
'''
with tempfile.TemporaryDirectory(prefix="zfl-lifecycle-") as directory:
    work=Path(directory)
    (work/"test.c").write_text(source)
    subprocess.run(["cc","-std=c99","-Wall","-Wextra","-Werror","-I",str(root/"native/ui"),
                    str(work/"test.c"),"-o",str(work/"test")],check=True)
    subprocess.run([str(work/"test")],check=True)
