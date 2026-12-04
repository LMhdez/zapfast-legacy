#!/usr/bin/env python3
"""Host contract and build separation; not device or live acceptance."""
import subprocess,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
HEADER=ROOT/"native/ui"
src=r'''
#include "ZFLSSHQualification.h"
#if ZFL_SSH_QUALIFICATION
#include <assert.h>
int main(void){
    const char *n="0123456789abcdef0123456789abcdef";
    assert(zfl_ssh_request_valid("status",n,0));
    assert(zfl_ssh_request_valid("status",n,60));
    assert(!zfl_ssh_request_valid("link",n,1));
    assert(!zfl_ssh_request_valid("resume",n,1));
    assert(!zfl_ssh_request_valid("disconnect",n,1));
    assert(!zfl_ssh_request_valid("status",n,60.01));
    assert(!zfl_ssh_request_valid("status",n,-1));
    assert(!zfl_ssh_request_valid("status",n,NAN));
    assert(!zfl_ssh_request_valid("status",n,INFINITY));
    assert(!zfl_ssh_request_valid("status","bad",1));
    assert(!zfl_ssh_request_valid("status","0123456789abcdef0123456789abcdeG",1));
    assert(!zfl_ssh_request_valid(0,n,1));
    assert(!zfl_ssh_request_valid("status",0,1));
    for(int f=0;f<2;f++)for(int e=0;e<2;e++)for(int s=0;s<2;s++)for(int c=0;c<2;c++)
        assert(zfl_ssh_can_observe(f,e,s,c)==(f&&!e&&!s&&!c));
    return 0;
}
#else
int main(void){return 0;}
#endif
'''
with tempfile.TemporaryDirectory() as d:
    p=Path(d)/"test.c";p.write_text(src)
    for mode in (None,0,1,2):
        flags=[] if mode is None else ["-DZFL_SSH_QUALIFICATION="+str(mode)]
        cmd=["cc","-std=c99","-Wall","-Wextra","-Werror","-I",str(HEADER),*flags,str(p),"-o",str(p.with_suffix(""))]
        r=subprocess.run(cmd,capture_output=True)
        if mode==2:
            assert r.returncode!=0,"invalid flag accepted"
        else:
            assert r.returncode==0,r.stderr.decode()
            subprocess.run([str(p.with_suffix(""))],check=True)
print("PASS: flag default/off/on/invalid and bounded status request policy")
