/* Read-only interpretation of the launch rejection observed on iOS 9.
 * No launch requests, device unlocks, private-data inspection or entitlements.
 */
#import <Foundation/Foundation.h>
#include <dlfcn.h>
#include <stdio.h>
int main(void) {
    @autoreleasepool {
        void *f=dlopen("/System/Library/PrivateFrameworks/SpringBoardServices.framework/SpringBoardServices",RTLD_NOW|RTLD_LOCAL);
        if(!f){puts("ZFL ERROR DECODER FRAMEWORK UNAVAILABLE");return 65;}
        CFStringRef (*describe)(int)=dlsym(f,"SBSApplicationLaunchingErrorString");
        if(!describe){puts("ZFL ERROR DECODER SYMBOL UNAVAILABLE");dlclose(f);return 66;}
        CFStringRef description=describe(3);
        char buffer[512]={0};
        if(!description || CFGetTypeID(description)!=CFStringGetTypeID() ||
           !CFStringGetCString(description,buffer,sizeof(buffer),kCFStringEncodingUTF8)){
            puts("ZFL ERROR 3 DESCRIPTION UNAVAILABLE");dlclose(f);return 67;
        }
        printf("ZFL ERROR 3 DESCRIPTION %s\n",buffer);
        dlclose(f);
        return 0;
    }
}
