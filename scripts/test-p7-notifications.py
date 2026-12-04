#!/usr/bin/env python3
"""Exercise shared bounded notification policy without UIKit, network or device."""
from pathlib import Path
import subprocess
import tempfile
root=Path(__file__).resolve().parents[1]
source=r'''
#include "ZFLLifecycle.h"
#include <assert.h>
#include <math.h>
int main(void){
    assert(zfl_notification_accept(true,true,true,false,0));
    for(unsigned mask=0;mask<16;mask++){
        bool auth=mask&1,incoming=mask&2,fresh=mask&4,dup=mask&8;
        assert(zfl_notification_accept(auth,incoming,fresh,dup,0)==(auth&&incoming&&fresh&&!dup));
    }
    assert(zfl_notification_accept(true,true,true,false,ZFL_NOTIFICATION_LIMIT-1));
    assert(!zfl_notification_accept(true,true,true,false,ZFL_NOTIFICATION_LIMIT));
    assert(zfl_notification_fresh(880,1000)&&zfl_notification_fresh(1005,1000));
    assert(!zfl_notification_fresh(879,1000)&&!zfl_notification_fresh(1006,1000));
    assert(!zfl_notification_fresh(0,1000)&&!zfl_notification_fresh(NAN,1000));
    assert(!zfl_notification_unread(true,true));
    assert(zfl_notification_unread(true,false)&&zfl_notification_unread(false,true));
    assert(!zfl_notification_alert(true,true)&&!zfl_notification_alert(false,false));
    assert(zfl_notification_alert(false,true));
    return 0;
}
'''
with tempfile.TemporaryDirectory(prefix="zfl-notification-") as directory:
    work=Path(directory)
    (work/"test.c").write_text(source)
    subprocess.run(["cc","-std=c99","-Wall","-Wextra","-Werror","-I",str(root/"native/ui"),
                    str(work/"test.c"),"-o",str(work/"test")],check=True)
    subprocess.run([str(work/"test")],check=True)
print("PASS: bounded notification policy")
