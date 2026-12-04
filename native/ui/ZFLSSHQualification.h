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
#define ZFL_SSH_REQUEST_LIMIT 4096
#define ZFL_SSH_MAX_AGE 60.0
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
#endif
#endif
