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
#include <stdio.h>
int main(int argc,char **argv){
    assert(argc==2);
    char out[1024],tmp[1024],claim[1024],buf[16]={0};
    assert(snprintf(out,sizeof(out),"%s/response",argv[1])>0);
    assert(snprintf(tmp,sizeof(tmp),"%s/temp-XXXXXX",argv[1])>0);
    assert(snprintf(claim,sizeof(claim),"%s/claim",argv[1])>0);
    assert(!zfl_ssh_claim(claim,64));
    assert(zfl_ssh_claim(claim,0));
    assert(!zfl_ssh_claim(claim,1));
    struct stat st;
    assert(zfl_ssh_private_mode(0100600,0600));
    assert(!zfl_ssh_private_mode(0104600,0600));
    assert(!zfl_ssh_private_mode(0102600,0600));
    assert(!zfl_ssh_private_mode(0101600,0600));
    assert(!zfl_ssh_private_mode(0100644,0600));
    assert(zfl_ssh_private_mode(0040700,0700));
    assert(!zfl_ssh_private_mode(0041700,0700));
    struct stat fixture={0};
    fixture.st_mode=0100600;fixture.st_uid=getuid();fixture.st_nlink=1;fixture.st_size=1;
    assert(zfl_ssh_request_file(&fixture,getuid()));
    assert(!zfl_ssh_request_file(&fixture,getuid()+1));
    fixture.st_nlink=2;assert(!zfl_ssh_request_file(&fixture,getuid()));fixture.st_nlink=1;
    fixture.st_size=4096;assert(zfl_ssh_request_file(&fixture,getuid()));
    fixture.st_size=4097;assert(!zfl_ssh_request_file(&fixture,getuid()));
    fixture.st_size=0;assert(!zfl_ssh_request_file(&fixture,getuid()));
    fixture.st_size=1;fixture.st_mode=0104600;assert(!zfl_ssh_request_file(&fixture,getuid()));
    fixture.st_mode=0120600;assert(!zfl_ssh_request_file(&fixture,getuid()));
    assert(lstat(claim,&st)==0&&(st.st_mode&0777)==0600&&st.st_size==0);
    assert(zfl_ssh_publish(out,tmp,"first",5));
    assert(lstat(tmp,&st)!=0&&errno==ENOENT);
    assert(lstat(out,&st)==0&&(st.st_mode&0777)==0600&&st.st_size==5&&st.st_nlink==1);
    assert(snprintf(tmp,sizeof(tmp),"%s/temp-XXXXXX",argv[1])>0);
    assert(!zfl_ssh_publish(out,tmp,"other",5));
    int fd=open(out,O_RDONLY);
    assert(fd>=0&&read(fd,buf,sizeof(buf))==5&&close(fd)==0&&!memcmp(buf,"first",5));
    assert(unlink(out)==0&&symlink(claim,out)==0);
    assert(snprintf(tmp,sizeof(tmp),"%s/temp-XXXXXX",argv[1])>0);
    assert(!zfl_ssh_publish(out,tmp,"other",5));
    assert(lstat(out,&st)==0&&S_ISLNK(st.st_mode));
    assert(unlink(out)==0&&unlink(claim)==0);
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
        cmd=["cc","-std=c99","-D_POSIX_C_SOURCE=200809L","-Wall","-Wextra","-Werror","-I",str(HEADER),*flags,str(p),"-o",str(p.with_suffix(""))]
        r=subprocess.run(cmd,capture_output=True)
        if mode==2:
            assert r.returncode!=0,"invalid flag accepted"
        else:
            assert r.returncode==0,r.stderr.decode()
            subprocess.run([str(p.with_suffix("")),d],check=True)
print("PASS: flag separation, status request policy, replay claim and atomic no-overwrite publication")
