/* Temporary diagnostic launcher for only the two installed offline test apps.
 * No lock-screen manipulation, background daemon, injection, system changes
 * or arbitrary app identifier accepted.
 */
#import <Foundation/Foundation.h>
#include <dlfcn.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    @autoreleasepool {
        if(argc!=2) return 64;
        NSString *identifier=nil;
        if(!strcmp(argv[1],"lab")) identifier=@"com.lmhdez.zapfast-legacy.lab";
        else if(!strcmp(argv[1],"preview")) identifier=@"com.lmhdez.zapfast-legacy.preview";
        else return 64;
        void *framework=dlopen("/System/Library/PrivateFrameworks/SpringBoardServices.framework/SpringBoardServices",RTLD_NOW|RTLD_LOCAL);
        if(!framework){ puts("ZFL LAUNCH FRAMEWORK UNAVAILABLE"); return 65; }
        int (*launch)(CFStringRef,Boolean)=dlsym(framework,"SBSLaunchApplicationWithIdentifier");
        if(!launch){ puts("ZFL LAUNCH SYMBOL UNAVAILABLE"); dlclose(framework); return 66; }
        // Ordinary foreground application launch request. No unlock call.
        int result=launch((__bridge CFStringRef)identifier,false);
        printf("ZFL LAUNCH REQUEST %s RESULT %d\n",argv[1],result);
        dlclose(framework);
        return result==0?0:67;
    }
}
