#!/usr/bin/env python3
"""Compile the exact portable native recovery preflight on the CI host.
This tests filesystem and name policy, not iOS Security.framework or UIKit.
"""
import os
import pathlib
import subprocess
import tempfile

ROOT=pathlib.Path(__file__).resolve().parents[1]
src=(ROOT/"native/ui/ZFLLiveBackend.m").read_text()
assert src.count("// BEGIN PORTABLE RECOVERY PREFLIGHT")==1
assert src.count("// END PORTABLE RECOVERY PREFLIGHT")==1
policy=src.split("// BEGIN PORTABLE RECOVERY PREFLIGHT\n",1)[1].split("// END PORTABLE RECOVERY PREFLIGHT",1)[0]
prefix=r"""
#define _POSIX_C_SOURCE 200809L
#include <sys/types.h>
#include <sys/stat.h>
#include <unistd.h>
#include <fcntl.h>
#include <stdint.h>
#include <string.h>
#include <assert.h>
#include <stdio.h>
"""
tests=r"""
static void write_file(const char *p, size_t count){
    int fd=open(p,O_WRONLY|O_CREAT|O_EXCL,0600);
    assert(fd>=0);
    unsigned char b[64];
    memset(b,0x71,sizeof b);
    assert(count<=sizeof b);
    assert(write(fd,b,count)==(ssize_t)count);
    assert(close(fd)==0);
}
int main(void){
    struct stat s;
    off_t min,max;
    uid_t owner=getuid();
    uint8_t out[32];
    assert(ZFLRecoveryEntryBounds("archive-id",&min,&max)&&min==32&&max==32);
    assert(ZFLRecoveryEntryBounds("fixture.sqlite",&min,&max)&&min==0&&max==2097152);
    assert(ZFLRecoveryEntryBounds("fixture.sqlite-journal",&min,&max)&&min==0&&max==2097152);
    const char *bad[]={"","..","../archive-id","archive-id.bak","fixture.sqlite-wal","fixture.sqlite-shm","unknown","/archive-id","ARCHIVE-ID",NULL};
    for(size_t i=0;bad[i];i++)assert(!ZFLRecoveryEntryBounds(bad[i],&min,&max));
    assert(!ZFLRecoveryEntryBounds(NULL,&min,&max));
    assert(!ZFLRecoveryEntryBounds("archive-id",NULL,&max));
    assert(mkdir("fixture",0700)==0);
    assert(lstat("fixture",&s)==0&&ZFLRecoveryDirectoryMetadataValid(&s,owner));
    assert(!ZFLRecoveryDirectoryMetadataValid(&s,owner+1));
    assert(chmod("fixture",0755)==0&&lstat("fixture",&s)==0&&!ZFLRecoveryDirectoryMetadataValid(&s,owner));
    assert(chmod("fixture",0700)==0);
    assert(symlink("fixture","dirlink")==0&&lstat("dirlink",&s)==0&&!ZFLRecoveryDirectoryMetadataValid(&s,owner));
    write_file("fixture/archive-id",32);
    assert(ZFLRecoveryReadIdentity("fixture/archive-id",owner,out));
    for(size_t i=0;i<32;i++)assert(out[i]==0x71);
    assert(!ZFLRecoveryReadIdentity("fixture/archive-id",owner+1,out));
    assert(!ZFLRecoveryReadIdentity("missing",owner,out));
    assert(!ZFLRecoveryReadIdentity("fixture",owner,out));
    assert(chmod("fixture/archive-id",0644)==0&&!ZFLRecoveryReadIdentity("fixture/archive-id",owner,out));
    assert(chmod("fixture/archive-id",04600)==0&&!ZFLRecoveryReadIdentity("fixture/archive-id",owner,out));
    assert(chmod("fixture/archive-id",0600)==0);
    assert(link("fixture/archive-id","hardlink")==0&&!ZFLRecoveryReadIdentity("fixture/archive-id",owner,out));
    assert(unlink("hardlink")==0);
    assert(symlink("fixture/archive-id","link")==0&&!ZFLRecoveryReadIdentity("link",owner,out));
    assert(mkfifo("fifo",0600)==0&&!ZFLRecoveryReadIdentity("fifo",owner,out));
    assert(truncate("fixture/archive-id",31)==0&&!ZFLRecoveryReadIdentity("fixture/archive-id",owner,out));
    assert(truncate("fixture/archive-id",33)==0&&!ZFLRecoveryReadIdentity("fixture/archive-id",owner,out));
    assert(truncate("fixture/archive-id",32)==0&&ZFLRecoveryReadIdentity("fixture/archive-id",owner,out));
    write_file("fixture/fixture.sqlite",0);
    assert(lstat("fixture/fixture.sqlite",&s)==0&&ZFLRecoveryFileMetadataValid(&s,owner,0,2097152));
    assert(truncate("fixture/fixture.sqlite",2097153)==0);
    assert(lstat("fixture/fixture.sqlite",&s)==0&&!ZFLRecoveryFileMetadataValid(&s,owner,0,2097152));
    assert(chmod("fixture/fixture.sqlite",0644)==0&&lstat("fixture/fixture.sqlite",&s)==0&&!ZFLRecoveryFileMetadataValid(&s,owner,0,2097152));
    puts("PASS: native recovery allowlist, ownership, permissions, file type, links, sizes and identity read");
    return 0;
}
"""
with tempfile.TemporaryDirectory(prefix="zfl-recovery-policy-") as work:
    work=pathlib.Path(work)
    code=work/"policy.c"
    code.write_text(prefix+policy+tests)
    subprocess.run([os.environ.get("CC","cc"),"-std=c11","-Wall","-Wextra","-Werror",str(code),"-o",str(work/"policy")],check=True)
    subprocess.run([str(work/"policy")],cwd=work,check=True)
