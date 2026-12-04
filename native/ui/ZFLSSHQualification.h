#ifndef ZFL_SSH_QUALIFICATION_H
#define ZFL_SSH_QUALIFICATION_H
#ifndef ZFL_SSH_QUALIFICATION
#define ZFL_SSH_QUALIFICATION 0
#endif
#if ZFL_SSH_QUALIFICATION != 0 && ZFL_SSH_QUALIFICATION != 1
#error Invalid qualification flag
#endif
#if ZFL_SSH_QUALIFICATION
#include <math.h>
#include <stddef.h>
#include <string.h>
#include <stdlib.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <errno.h>
#include <dirent.h>
#define ZFL_SSH_LEDGER_LIMIT 64
#define ZFL_SSH_REQUEST_LIMIT 4096
#define ZFL_SSH_MAX_AGE 60.0
static inline int zfl_ssh_private_mode(mode_t mode,mode_t expected){
    return (mode&07777)==expected;
}
static inline int zfl_ssh_private_regular(const struct stat *st,uid_t owner){
    return st&&S_ISREG(st->st_mode)&&st->st_uid==owner&&
        zfl_ssh_private_mode(st->st_mode,0600)&&st->st_nlink==1;
}
static inline int zfl_ssh_request_file(const struct stat *st,uid_t owner){
    return zfl_ssh_private_regular(st,owner)&&st->st_size>0&&st->st_size<=ZFL_SSH_REQUEST_LIMIT;
}
static inline int zfl_ssh_request_valid(const char *mode,const char *nonce,double age){
    if(!mode||strcmp(mode,"status")||!nonce||strlen(nonce)!=32||
       !isfinite(age)||age<0||age>ZFL_SSH_MAX_AGE)return 0;
    for(size_t i=0;i<32;i++)
        if(!((nonce[i]>='0'&&nonce[i]<='9')||(nonce[i]>='a'&&nonce[i]<='f')))return 0;
    return 1;
}
static inline int zfl_ssh_can_observe(int foreground,int engine,int session,int consumed){
    return foreground&&!engine&&!session&&!consumed;
}
// Publish complete bytes with a same-directory hard link, never replace an
// existing response (including a symlink). Caller provides a mutable mkstemp
// template in its private directory. No reader can see a partially written response.
static inline int zfl_ssh_publish(const char *out,char *temp,const void *bytes,size_t size){
    if(!out||!temp||!bytes||!size||size>ZFL_SSH_REQUEST_LIMIT)return 0;
    int fd=mkstemp(temp);
    if(fd<0)return 0;
    int ok=fchmod(fd,0600)==0;
    size_t done=0;
    while(ok&&done<size){
        ssize_t n=write(fd,(const char*)bytes+done,size-done);
        if(n<0&&errno==EINTR)continue;
        if(n<=0){ok=0;break;}
        done+=(size_t)n;
    }
    if(ok)ok=fsync(fd)==0;
    if(close(fd)!=0)ok=0;
    if(ok)ok=link(temp,out)==0;
    if(unlink(temp)!=0)ok=0;
    return ok;
}
// Exclusive marker is the replay claim. Never overwrite, even after response
// collection. Bounded ledger management is performed by the application.
static inline int zfl_ssh_claim(const char *path,size_t count){
    if(!path||count>=ZFL_SSH_LEDGER_LIMIT)return 0;
    int fd=open(path,O_WRONLY|O_CREAT|O_EXCL|O_NOFOLLOW,0600);
    if(fd<0)return 0;
    int ok=fchmod(fd,0600)==0&&fsync(fd)==0;
    if(close(fd)!=0)ok=0;
    // Leave even failed claims in place: fail closed on retry.
    return ok;
}
#endif
#endif
