#import <UIKit/UIKit.h>
#import <ImageIO/ImageIO.h>
#import <Photos/Photos.h>
#import <AVFoundation/AVFoundation.h>
#import <Security/Security.h>
#import "NGMessagingBackend.h"
#import "NGDialog.h"
#import "NGMessage.h"
#import "NGMessageCell.h"
#import "NGChatViewController.h"
#include <stdint.h>
#include <mach/mach.h>
#include <sys/stat.h>
#include <sys/mount.h>
#include <stdlib.h>
#include <fcntl.h>
#include <errno.h>
#include <float.h>
#include <math.h>
#include <unistd.h>
#include <string.h>
#include "ZFLLifecycle.h"
#include "ZFLSSHQualification.h"
static NSNumber *ZFLDemoRSS(void);

// Rust owns all internal state. UI owns one handle on the main queue.
typedef struct zfl_live zfl_live;
extern int32_t zfl_live_open(const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,zfl_live**);
extern int32_t zfl_live_send(zfl_live*,const uint8_t*,uint32_t);
extern int32_t zfl_live_send_to(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_send_media(zfl_live*,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_send_photo(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_send_file(zfl_live*,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t,int32_t,int32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_poll(zfl_live*,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_poll_history(zfl_live*,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_request_older(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,int64_t);
extern int32_t zfl_live_request_media(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_stop(zfl_live*);
extern int32_t zfl_live_destroy(zfl_live**);
extern int32_t zfl_history_fixture(uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_archive_page_fixture(uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_archive_demo_page(uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_archive_persistence_fixture(const uint8_t*,uint32_t,const uint8_t*,const uint8_t*,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_archive_identity_lab(const uint8_t*,uint32_t,const uint8_t*,const uint8_t*,uint32_t);

typedef struct zfl_personal_archive zfl_personal_archive;
extern int32_t zfl_personal_archive_open(const uint8_t*,uint32_t,const uint8_t*,const uint8_t*,const uint8_t*,uint32_t,uint32_t,zfl_personal_archive**);
extern int32_t zfl_personal_archive_append(zfl_personal_archive*,const uint8_t*,uint32_t,const uint8_t*);
extern int32_t zfl_personal_archive_page(zfl_personal_archive*,const uint8_t*,uint32_t,int64_t,int64_t,int64_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_personal_archive_close(zfl_personal_archive**);
extern int32_t zfl_personal_archive_dialogs(zfl_personal_archive*,int64_t,int64_t,int64_t,uint8_t*,uint32_t,uint32_t*);
static zfl_personal_archive *ZFLPersonalOpen(NSString *account);
static NSArray *ZFLPersonalRecent(zfl_personal_archive *archive,NSString *dialog);
static NSDictionary *ZFLPersonalPage(zfl_personal_archive *archive,NSString *dialog,int64_t watermark,int64_t stamp,int64_t seq);

extern int zfl_webp_first_rgba(const uint8_t*,size_t,uint8_t**,int*,int*);
extern void zfl_codec_free(void*);
extern int zfl_opus_to_wav(const char*,const char*);
static void ZFLReleaseRGBA(void *info,const void *data,size_t size){
    (void)info;(void)size;zfl_codec_free((void*)data);
}
static BOOL ZFLWebPToPNG(NSString *input,NSString *output){
    NSData *data=[NSData dataWithContentsOfFile:input options:NSDataReadingMappedIfSafe error:nil];
    uint8_t *rgba=NULL;int w=0,h=0;
    if(!data||!zfl_webp_first_rgba(data.bytes,data.length,&rgba,&w,&h))return NO;
    CGDataProviderRef provider=CGDataProviderCreateWithData(NULL,rgba,(size_t)w*h*4,ZFLReleaseRGBA);
    if(!provider){zfl_codec_free(rgba);return NO;}
    CGColorSpaceRef space=CGColorSpaceCreateDeviceRGB();
    CGImageRef image=space?CGImageCreate(w,h,8,32,(size_t)w*4,space,kCGImageAlphaLast|kCGBitmapByteOrder32Big,provider,NULL,false,kCGRenderingIntentDefault):NULL;
    CGDataProviderRelease(provider);
    if(space)CGColorSpaceRelease(space);
    if(!image)return NO;
    CGImageDestinationRef dest=CGImageDestinationCreateWithURL((__bridge CFURLRef)[NSURL fileURLWithPath:output],CFSTR("public.png"),1,NULL);
    BOOL ok=NO;
    if(dest){CGImageDestinationAddImage(dest,image,NULL);ok=CGImageDestinationFinalize(dest);CFRelease(dest);}
    CGImageRelease(image);
    if(ok)ok=chmod(output.fileSystemRepresentation,0600)==0;
    if(!ok)unlink(output.fileSystemRepresentation);
    return ok;
}
// Modal viewer, deliberately independent of the conversation cache.
// Decoder is owned by a serial queue, and only the currently visible frame
// is published. No pre-decoded array of stickers or repeating GIF timer.
extern void *zfl_webp_animation_open(const uint8_t*,size_t,int*,int*);
extern int zfl_webp_animation_next(void*,uint8_t**,int*);
extern void zfl_webp_animation_close(void*);
@interface ZFLAttachmentPlayer : UIViewController <AVAudioPlayerDelegate>
@property(nonatomic,copy) NSString *path;
@property(nonatomic,assign) BOOL animation;
@property(nonatomic,copy) dispatch_block_t onClose;
@end
@implementation ZFLAttachmentPlayer {
    dispatch_queue_t _decodeQueue;
    NSData *_compressed;
    void *_decoder;
    int _w,_h;
    UIImageView *_image;
    AVAudioPlayer *_audio;
    UISlider *_slider;
    UILabel *_time;
    UIButton *_play;
    NSTimer *_timer;
    BOOL _closed;
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor=[UIColor whiteColor];
    self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(close)];
    self.title=self.animation?@"Sticker":@"Audio";
    [[NSNotificationCenter defaultCenter]addObserver:self selector:@selector(close) name:UIApplicationDidEnterBackgroundNotification object:nil];
    if(self.animation){
        _image=[[UIImageView alloc]initWithFrame:self.view.bounds];_image.autoresizingMask=UIViewAutoresizingFlexibleWidth|UIViewAutoresizingFlexibleHeight;
        _image.contentMode=UIViewContentModeScaleAspectFit;[self.view addSubview:_image];
        _decodeQueue=dispatch_queue_create("zfl.sticker.decoder",DISPATCH_QUEUE_SERIAL);
        NSString *path=[self.path copy];
        dispatch_async(_decodeQueue,^{
            @autoreleasepool {
                self->_compressed=[NSData dataWithContentsOfFile:path options:NSDataReadingMappedIfSafe error:nil];
                self->_decoder=zfl_webp_animation_open(self->_compressed.bytes,self->_compressed.length,&self->_w,&self->_h);
                BOOL ok=self->_decoder!=NULL;
                dispatch_async(dispatch_get_main_queue(),^{if(!self->_closed){if(ok)[self nextFrame];else self.title=@"Animation unavailable";}});
            }
        });
    }else{
        _audio=[[AVAudioPlayer alloc]initWithContentsOfURL:[NSURL fileURLWithPath:self.path] error:nil];
        _audio.delegate=self;
        _slider=[[UISlider alloc]initWithFrame:CGRectMake(24,36,MAX(1,self.view.bounds.size.width-48),36)];
        _slider.autoresizingMask=UIViewAutoresizingFlexibleWidth;_slider.minimumValue=0;
        _slider.maximumValue=_audio?(float)_audio.duration:1;
        [_slider addTarget:self action:@selector(seek:) forControlEvents:UIControlEventValueChanged];[self.view addSubview:_slider];
        _time=[[UILabel alloc]initWithFrame:CGRectMake(24,76,MAX(1,self.view.bounds.size.width-48),30)];
        _time.autoresizingMask=UIViewAutoresizingFlexibleWidth;_time.textAlignment=NSTextAlignmentCenter;[self.view addSubview:_time];
        _play=[UIButton buttonWithType:UIButtonTypeSystem];_play.frame=CGRectMake(24,120,MAX(1,self.view.bounds.size.width-48),44);
        _play.autoresizingMask=UIViewAutoresizingFlexibleWidth;[_play addTarget:self action:@selector(toggle) forControlEvents:UIControlEventTouchUpInside];[self.view addSubview:_play];
        if(_audio){[_audio prepareToPlay];[_audio play];}
        _play.enabled=_audio!=nil;_slider.enabled=_audio!=nil;
        [self refresh];
        _timer=[NSTimer scheduledTimerWithTimeInterval:0.25 target:self selector:@selector(refresh) userInfo:nil repeats:YES];
    }
}
- (void)nextFrame {
    if(_closed)return;
    dispatch_async(_decodeQueue,^{
        @autoreleasepool {
            uint8_t *rgba=NULL;int delay=0;UIImage *frame=nil;
            if(zfl_webp_animation_next(self->_decoder,&rgba,&delay)){
                CGDataProviderRef provider=CGDataProviderCreateWithData(NULL,rgba,(size_t)self->_w*self->_h*4,ZFLReleaseRGBA);
                if(provider){
                    CGColorSpaceRef space=CGColorSpaceCreateDeviceRGB();
                    CGImageRef img=space?CGImageCreate(self->_w,self->_h,8,32,(size_t)self->_w*4,space,kCGImageAlphaLast|kCGBitmapByteOrder32Big,provider,NULL,false,kCGRenderingIntentDefault):NULL;
                    if(img){frame=[UIImage imageWithCGImage:img];CGImageRelease(img);}
                    if(space)CGColorSpaceRelease(space);
                    CGDataProviderRelease(provider);
                }else zfl_codec_free(rgba);
            }
            dispatch_async(dispatch_get_main_queue(),^{
                if(self->_closed)return;
                if(!frame){self.title=@"Animation unavailable";return;}
                self->_image.image=frame;
                dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(int64_t)delay*NSEC_PER_MSEC),dispatch_get_main_queue(),^{[self nextFrame];});
            });
        }
    });
}
- (void)refresh {
    if(_closed||!_audio)return;
    if(!_slider.tracking)_slider.value=(float)_audio.currentTime;
    unsigned t=(unsigned)_audio.currentTime,d=(unsigned)_audio.duration;
    _time.text=[NSString stringWithFormat:@"%u:%02u / %u:%02u",t/60,t%60,d/60,d%60];
    [_play setTitle:_audio.playing?@"Pause":@"Play" forState:UIControlStateNormal];
}
- (void)toggle {if(_audio.playing)[_audio pause];else [_audio play];[self refresh];}
- (void)seek:(UISlider*)slider {_audio.currentTime=slider.value;[self refresh];}
- (void)audioPlayerDidFinishPlaying:(AVAudioPlayer*)player successfully:(BOOL)flag {
    (void)flag;player.currentTime=0;[self refresh];
}
- (void)close {
    if(_closed)return;_closed=YES;
    [[NSNotificationCenter defaultCenter]removeObserver:self];
    [_timer invalidate];_timer=nil;[_audio stop];_audio=nil;_image.image=nil;
    dispatch_block_t done=self.onClose;self.onClose=nil;
    if(_decodeQueue){
        dispatch_async(_decodeQueue,^{
            zfl_webp_animation_close(self->_decoder);self->_decoder=NULL;self->_compressed=nil;
            dispatch_async(dispatch_get_main_queue(),^{if(done)done();});
        });
    }else if(done)done();
    [self dismissViewControllerAnimated:YES completion:nil];
}
@end
static NSString *const Changed=@"ZFLLiveMessagesChanged";
static NSString *const StatusChanged=@"ZFLLiveStatusChanged";
static NSString *const DialogID=@"self";
static const NSUInteger Limit=200;

// Archive master key policy. The archive ID is a non-secret 32-byte
// identifier from separately validated archive metadata. No automatic creation
// on resume, no update/delete, no fallback to session credentials.
typedef OSStatus (^ZFLKeyRead)(NSData *,uint8_t *);
typedef OSStatus (^ZFLKeyAdd)(NSData *,const uint8_t *);
typedef BOOL (^ZFLRandom)(uint8_t *,size_t);
static void ZFLWipe(void *p,size_t n) {
    volatile uint8_t *b=(volatile uint8_t *)p;
    while(n--) *b++=0;
}
static BOOL ZFLSystemRandom(uint8_t *out,size_t n) {
    if(!out||!n||n>32)return NO;
    if(SecRandomCopyBytes(kSecRandomDefault,n,out)==0)return YES;
    ZFLWipe(out,n);return NO;
}
// Private, exact access group for this Preview only. No wildcard or fallback.
static NSString *const ZFLKeychainGroup=@"com.lmhdez.zapfast-legacy.preview";
static NSDictionary *ZFLKeyQueryForService(NSData *archiveID,NSString *service) {
    if(![archiveID isKindOfClass:[NSData class]]||archiveID.length!=32)return nil;
    const uint8_t *bytes=archiveID.bytes;
    NSMutableString *account=[NSMutableString stringWithCapacity:64];
    for(NSUInteger i=0;i<32;i++)[account appendFormat:@"%02x",(unsigned)bytes[i]];
    return @{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
        (__bridge id)kSecAttrService:service,
        (__bridge id)kSecAttrAccessGroup:ZFLKeychainGroup,
        (__bridge id)kSecAttrAccount:account,
        (__bridge id)kSecAttrSynchronizable:@NO};
}
static NSDictionary *ZFLArchiveKeyQuery(NSData *archiveID){
    return ZFLKeyQueryForService(archiveID,@"com.lmhdez.zapfast-legacy.archive.v1");
}
static OSStatus ZFLKeyReadForService(NSData *archiveID,NSString *service,uint8_t *out) {
    NSDictionary *base=ZFLKeyQueryForService(archiveID,service);
    if(!base||!out)return errSecParam;
    ZFLWipe(out,32);
    NSMutableDictionary *q=[base mutableCopy];
    q[(__bridge id)kSecReturnAttributes]=@YES;
    q[(__bridge id)kSecReturnData]=@YES;
    q[(__bridge id)kSecMatchLimit]=(__bridge id)kSecMatchLimitOne;
    CFTypeRef result=NULL;
    OSStatus status=SecItemCopyMatching((__bridge CFDictionaryRef)q,&result);
    id item=CFBridgingRelease(result);
    if(status!=errSecSuccess)return status;
    if(![item isKindOfClass:[NSDictionary class]]||
        ![item[(__bridge id)kSecAttrAccessGroup] isEqual:ZFLKeychainGroup]||
        ![item[(__bridge id)kSecAttrAccessible] isEqual:(__bridge id)kSecAttrAccessibleWhenUnlockedThisDeviceOnly])return errSecDecode;
    NSData *value=item[(__bridge id)kSecValueData];
    if(![value isKindOfClass:[NSData class]]||value.length!=32)return errSecDecode;
    memcpy(out,value.bytes,32);return errSecSuccess;
}
static OSStatus ZFLKeyAddForService(NSData *archiveID,NSString *service,const uint8_t *key) {
    NSDictionary *base=ZFLKeyQueryForService(archiveID,service);
    if(!base||!key)return errSecParam;
    NSMutableDictionary *q=[base mutableCopy];
    q[(__bridge id)kSecAttrAccessible]=(__bridge id)kSecAttrAccessibleWhenUnlockedThisDeviceOnly;
    // Own mutable copy is scrubbed after the synchronous Security call.
    NSMutableData *value=[NSMutableData dataWithBytes:key length:32];
    q[(__bridge id)kSecValueData]=value;
    OSStatus status=SecItemAdd((__bridge CFDictionaryRef)q,NULL);
    ZFLWipe(value.mutableBytes,value.length);
    return status;
}
// createNew must be a separate explicit provisioning operation after
// validating that no archive exists. If an item already exists, reject
// provisioning. Resume must never generate a replacement for a missing key.
static OSStatus ZFLArchiveKeyAcquire(NSData *archiveID,BOOL createNew,
    ZFLKeyRead read,ZFLKeyAdd add,ZFLRandom random,uint8_t *out) {
    if(!out)return errSecParam;
    ZFLWipe(out,32);
    if(!ZFLArchiveKeyQuery(archiveID)||!read||!add||!random)return errSecParam;
    OSStatus status=read(archiveID,out);
    if(status==errSecSuccess&&!createNew)return status;
    ZFLWipe(out,32);
    if(status==errSecSuccess)return errSecDuplicateItem;
    if(status!=errSecItemNotFound||!createNew)return status;
    if(!random(out,32)){ZFLWipe(out,32);return errSecNotAvailable;}
    status=add(archiveID,out);
    if(status!=errSecSuccess)ZFLWipe(out,32);
    return status;
}
// Adapter is deliberately not called by startup or live session.
static __attribute__((unused)) OSStatus ZFLArchiveKeychainAcquire(NSData *archiveID,BOOL createNew,uint8_t *out) {
    return ZFLArchiveKeyAcquire(archiveID,createNew,
        ^OSStatus(NSData *a,uint8_t *k){return ZFLKeyReadForService(a,@"com.lmhdez.zapfast-legacy.archive.v1",k);},
        ^OSStatus(NSData *a,const uint8_t *k){return ZFLKeyAddForService(a,@"com.lmhdez.zapfast-legacy.archive.v1",k);},
        ^BOOL(uint8_t *k,size_t n){return ZFLSystemRandom(k,n);},out);
}
static BOOL ZFLArchiveKeyPolicyContract(void) {
    NSData *archiveID=[NSMutableData dataWithLength:32];
    uint8_t key[32]={0};
    __block OSStatus readStatus=errSecItemNotFound,addStatus=errSecSuccess;
    __block BOOL rngOK=YES;
    __block NSUInteger reads=0,adds=0,randoms=0;
    ZFLKeyRead read=^OSStatus(NSData *a,uint8_t *k){
        reads++;memset(k,0x33,32);return readStatus;
    };
    ZFLKeyAdd add=^OSStatus(NSData *a,const uint8_t *k){
        adds++;return k[0]==0x55?addStatus:errSecParam;
    };
    ZFLRandom random=^BOOL(uint8_t *k,size_t n){
        randoms++;memset(k,0x55,n);return rngOK;
    };
    BOOL ok=ZFLArchiveKeyAcquire(archiveID,NO,read,add,random,key)==errSecItemNotFound&&
        key[0]==0&&reads==1&&adds==0&&randoms==0;
    readStatus=errSecInteractionNotAllowed;
    ok=ok&&ZFLArchiveKeyAcquire(archiveID,YES,read,add,random,key)==errSecInteractionNotAllowed&&
        key[0]==0&&adds==0&&randoms==0;
    readStatus=errSecSuccess;
    ok=ok&&ZFLArchiveKeyAcquire(archiveID,NO,read,add,random,key)==errSecSuccess&&key[0]==0x33;
    ok=ok&&ZFLArchiveKeyAcquire(archiveID,YES,read,add,random,key)==errSecDuplicateItem&&
        key[0]==0&&adds==0&&randoms==0;
    readStatus=errSecItemNotFound;rngOK=NO;
    ok=ok&&ZFLArchiveKeyAcquire(archiveID,YES,read,add,random,key)==errSecNotAvailable&&
        key[0]==0&&adds==0&&randoms==1;
    rngOK=YES;addStatus=errSecDuplicateItem;
    ok=ok&&ZFLArchiveKeyAcquire(archiveID,YES,read,add,random,key)==errSecDuplicateItem&&
        key[0]==0&&adds==1&&randoms==2;
    addStatus=errSecSuccess;
    ok=ok&&ZFLArchiveKeyAcquire(archiveID,YES,read,add,random,key)==errSecSuccess&&
        key[0]==0x55&&adds==2&&randoms==3;
    ZFLWipe(key,sizeof(key));
    ok=ok&&ZFLArchiveKeyAcquire([NSData data],YES,read,add,random,key)==errSecParam&&key[0]==0;
    return ok;
}


// Keep conversation and message identity separate; no ambiguous concatenation.
static NSArray *MessageKey(id dialog,id identifier) {
    if(![dialog isKindOfClass:[NSString class]]||![identifier isKindOfClass:[NSString class]])return nil;
    if([dialog length]==0||[dialog length]>256||[identifier length]==0||[identifier length]>256)return nil;
    return @[[dialog copy],[identifier copy]];
}
static BOOL ZFLDigits(NSString *value) {
    return value.length>0&&value.length<=32&&[value rangeOfCharacterFromSet:
        [[NSCharacterSet characterSetWithCharactersInString:@"0123456789"] invertedSet]].location==NSNotFound;
}
static BOOL ValidGroup(id value) {
    if(![value isKindOfClass:[NSString class]]||![value hasSuffix:@"@g.us"])return NO;
    NSString *user=[value substringToIndex:[value length]-5];
    if(user.length>64)return NO;
    NSArray *parts=[user componentsSeparatedByString:@"-"];
    if(parts.count<1||parts.count>2)return NO;
    for(NSString *part in parts)if(!ZFLDigits(part))return NO;
    return YES;
}
static BOOL ValidParticipant(id value) {
    if(![value isKindOfClass:[NSString class]])return NO;
    for(NSString *suffix in @[@"@s.whatsapp.net",@"@lid"]){
        if([value hasSuffix:suffix])return ZFLDigits([value substringToIndex:[value length]-suffix.length]);
    }
    return NO;
}
static BOOL ValidDialog(id value) {
    if(![value isKindOfClass:[NSString class]])return NO;
    NSString *dialog=value;
    if([dialog isEqual:DialogID]||ValidGroup(dialog))return YES;
    NSString *suffix=@"@s.whatsapp.net";
    if(![dialog hasSuffix:suffix]||dialog.length<=suffix.length)return NO;
    NSString *digits=[dialog substringToIndex:dialog.length-suffix.length];
    return digits.length<=32&&[digits rangeOfCharacterFromSet:
        [[NSCharacterSet characterSetWithCharactersInString:@"0123456789"] invertedSet]].location==NSNotFound;
}
static NSArray *EventKey(NSDictionary *event) {
    if(!ValidDialog(event[@"dialog"]))return nil;
    NSArray *key=MessageKey(event[@"dialog"],event[@"id"]);
    if(!key)return nil;
    id participant=event[@"participant"];
    if(ValidGroup(key[0])){
        if(!ValidParticipant(participant)||[key[1] lengthOfBytesUsingEncoding:NSUTF8StringEncoding]>160)return nil;
        return @[key[0],key[1],participant];
    }
    return participant?nil:key;
}
static NSArray *SelfEventKey(NSDictionary *event) {
    if(![DialogID isEqual:event[@"dialog"]])return nil;
    return MessageKey(event[@"dialog"],event[@"id"]);
}
static BOOL RoutingContract(void) {
    NSArray *a=MessageKey(@"a",@"same"),*b=MessageKey(@"b",@"same");
    if(!a||!b||[a isEqual:b]||![a isEqual:MessageKey(@"a",@"same")])return NO;
    if([MessageKey(@"a:b",@"c") isEqual:MessageKey(@"a",@"b:c")])return NO;
    NSMutableDictionary *early=[NSMutableDictionary dictionary];
    early[a]=@"Read event";early[b]=@"Server accepted";
    return early.count==2&&[early[a] isEqual:@"Read event"]&&
        [early[b] isEqual:@"Server accepted"]&&
        SelfEventKey(@{@"dialog":@"self",@"id":@"m"})!=nil&&
        SelfEventKey(@{@"dialog":@"other",@"id":@"m"})==nil&&
        SelfEventKey(@{@"id":@"m"})==nil&&
        MessageKey(@"",@"m")==nil&&MessageKey(@"a",@1)==nil&&
        EventKey(@{@"dialog":@"15550000001@s.whatsapp.net",@"id":@"m"})!=nil&&
        EventKey(@{@"dialog":@"15550000001@lid",@"id":@"m"})==nil&&
        EventKey(@{@"dialog":@"123-456@g.us",@"id":@"m"})==nil&&
        EventKey(@{@"dialog":@"123-456@g.us",@"id":@"m",@"participant":@"123@lid"})!=nil&&
        ![EventKey(@{@"dialog":@"123-456@g.us",@"id":@"m",@"participant":@"123@lid"}) isEqual:
            EventKey(@{@"dialog":@"123-456@g.us",@"id":@"m",@"participant":@"124@lid"})]&&
        EventKey(@{@"dialog":@"123-456@g.us",@"id":@"m",@"participant":@"123@g.us"})==nil;
}

@interface ZFLLiveMessage : NGMessage
@property(nonatomic,copy) NSArray *routeKey;
@property(nonatomic,copy) NSString *participant;
@property(nonatomic,copy) NSString *senderName;
@property(nonatomic,assign) BOOL localSubmitted;
@property(nonatomic,copy) NSString *delivery;
@property(nonatomic,strong) NSData *thumbnail;
@property(nonatomic,strong) NSData *waveform;
@property(nonatomic,copy) NSDictionary *mediaReference;
@property(nonatomic,copy) NSString *mediaKind;
@property(nonatomic,assign) BOOL mediaAnimated;
@end
@implementation ZFLLiveMessage
@end

// Offline page materialization into the actual donor model. Reverse newest
// first page before prepending; never partially mutate the existing window.
static NSArray *ZFLArchivePrependFixture(NSArray *current,id page,NSString *dialog) {
    if((![dialog isEqual:DialogID]&&![dialog isEqual:@"archive-demo"])||![page isKindOfClass:[NSArray class]]||
        [page count]>32||current.count+[page count]>Limit)return nil;
    NSMutableSet *seen=[NSMutableSet set];
    for(NGMessage *m in current)[seen addObject:m.identifier];
    NSMutableArray *older=[NSMutableArray array];
    NSTimeInterval previous=DBL_MAX;
    for(id row in page){
        if(![row isKindOfClass:[NSDictionary class]]||[row count]!=4)return nil;
        NSString *identifier=row[@"id"],*text=row[@"text"];
        NSNumber *timestamp=row[@"timestamp"],*outgoing=row[@"outgoing"];
        if(![identifier isKindOfClass:[NSString class]]||!identifier.length||identifier.length>256||
            [seen containsObject:identifier]||![text isKindOfClass:[NSString class]]||
            [text lengthOfBytesUsingEncoding:NSUTF8StringEncoding]>4096||
            ![timestamp isKindOfClass:[NSNumber class]]||
            CFGetTypeID((__bridge CFTypeRef)timestamp)==CFBooleanGetTypeID()||
            ![outgoing isKindOfClass:[NSNumber class]]||
            CFGetTypeID((__bridge CFTypeRef)outgoing)!=CFBooleanGetTypeID())return nil;
        double t=timestamp.doubleValue;
        if(!isfinite(t)||t<1||t>4102444800||floor(t)!=t||t>previous)return nil;
        previous=t;
        NSDate *date=[NSDate dateWithTimeIntervalSince1970:t];
        ZFLLiveMessage *m=[[ZFLLiveMessage alloc]initWithIdentifier:identifier dialogIdentifier:dialog
            text:text date:date outgoing:outgoing.boolValue];
        m.routeKey=MessageKey(dialog,identifier);
        [seen addObject:identifier];[older addObject:m];
    }
    if(older.count&&current.count&&
        [[(NGMessage*)older.firstObject date] compare:[(NGMessage*)current.firstObject date]]==NSOrderedDescending)return nil;
    NSMutableArray *next=[NSMutableArray arrayWithArray:[[older reverseObjectEnumerator] allObjects]];
    [next addObjectsFromArray:current];return [next copy];
}
static BOOL ZFLArchivePageUIContract(void) {
    uint8_t sentinel=0x5a;uint32_t n=0,written=0;
    if(zfl_archive_page_fixture(&sentinel,1,&n)!=2||sentinel!=0x5a||n<=1||n>32768)return NO;
    NSMutableData *data=[NSMutableData dataWithLength:n];
    if(zfl_archive_page_fixture(data.mutableBytes,n,&written)!=0||written!=n)return NO;
    id e=[NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
    if(![e isKindOfClass:[NSDictionary class]]||[e count]!=4||
        ![e[@"kind"] isEqual:@"archive_fixture"]||![e[@"schema"] isEqual:@1]||
        ![e[@"dialog"] isEqual:DialogID])return NO;
    NSArray *pages=e[@"pages"];
    if(![pages isKindOfClass:[NSArray class]]||pages.count!=2)return NO;
    NSArray *first=ZFLArchivePrependFixture(@[],pages[0],DialogID);
    if(first.count!=3||![[first.firstObject identifier] isEqual:@"archive-3"])return NO;
    NSArray *all=ZFLArchivePrependFixture(first,pages[1],DialogID);
    if(all.count!=5||![[all.firstObject identifier] isEqual:@"archive-1"]||
        ![[all.lastObject identifier] isEqual:@"archive-5"]||all[2]!=first[0])return NO;
    return ZFLArchivePrependFixture(all,pages[1],DialogID)==nil&&
        ZFLArchivePrependFixture(first,pages[1],@"other")==nil;
}

// No full attachment fetch or persistent decoded cache. Bound compressed
// bytes, decoded dimensions, cached bytes and displayed waveform samples.
static NSCache *PreviewCache(void) {
    static NSCache *cache; static dispatch_once_t once;
    dispatch_once(&once,^{cache=[[NSCache alloc]init];cache.countLimit=32;cache.totalCostLimit=4*1024*1024;
        [[NSNotificationCenter defaultCenter]addObserverForName:UIApplicationDidReceiveMemoryWarningNotification
            object:nil queue:[NSOperationQueue mainQueue] usingBlock:^(NSNotification *note){[cache removeAllObjects];}];
    });
    return cache;
}
static NSData *DecodeBounded(id value,NSUInteger cap) {
    if(![value isKindOfClass:[NSString class]]||[value length]>4*((cap+2)/3))return nil;
    NSData *d=[[NSData alloc]initWithBase64EncodedString:value options:0];
    return d.length>0&&d.length<=cap?d:nil;
}
static UIImage *DecodePreview(NSData *data) {
    if(data.length<3||data.length>12*1024)return nil;
    const unsigned char *p=data.bytes;
    if(!(p[0]==0xff&&p[1]==0xd8&&p[2]==0xff) &&
       !(data.length>=8&&!memcmp(p,"\x89PNG\r\n\x1a\n",8)))return nil;
    CGImageSourceRef src=CGImageSourceCreateWithData((__bridge CFDataRef)data,
        (__bridge CFDictionaryRef)@{(__bridge NSString*)kCGImageSourceShouldCache:@NO});
    if(!src)return nil;
    UIImage *result=nil;
    if(CGImageSourceGetCount(src)==1) {
        NSDictionary *props=CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(src,0,NULL));
        double w=[props[(__bridge NSString*)kCGImagePropertyPixelWidth] doubleValue];
        double h=[props[(__bridge NSString*)kCGImagePropertyPixelHeight] doubleValue];
        if(w>=1&&h>=1&&w<=2048&&h<=2048&&w*h<=4194304) {
            NSDictionary *opt=@{(__bridge NSString*)kCGImageSourceCreateThumbnailFromImageAlways:@YES,
                (__bridge NSString*)kCGImageSourceCreateThumbnailWithTransform:@YES,
                (__bridge NSString*)kCGImageSourceThumbnailMaxPixelSize:@192,
                (__bridge NSString*)kCGImageSourceShouldCache:@NO};
            CGImageRef image=CGImageSourceCreateThumbnailAtIndex(src,0,(__bridge CFDictionaryRef)opt);
            if(image){result=[UIImage imageWithCGImage:image];CGImageRelease(image);}
        }
    }
    CFRelease(src);return result;
}
static UIImage *DrawWaveform(NSData *data) {
    if(!data.length||data.length>256)return nil;
    const uint8_t *p=data.bytes;
    NSUInteger bars=MIN(data.length,48u);
    UIGraphicsBeginImageContextWithOptions(CGSizeMake(120,28),NO,1.0);
    CGContextRef ctx=UIGraphicsGetCurrentContext();
    if(ctx){
        CGContextSetRGBStrokeColor(ctx,0.07,0.48,0.42,1);
        CGContextSetLineWidth(ctx,1.5);
        for(NSUInteger i=0;i<bars;i++){
            // Sample genuine source values. Never synthesize missing amplitudes.
            NSUInteger idx=i*data.length/bars;
            CGFloat x=(i+0.5)*120.0/bars, h=MIN(100u,(unsigned)p[idx])*0.12;
            CGContextMoveToPoint(ctx,x,14-h);CGContextAddLineToPoint(ctx,x,14+h);
        }
        CGContextStrokePath(ctx);
    }
    UIImage *image=UIGraphicsGetImageFromCurrentImageContext();UIGraphicsEndImageContext();
    return image;
}
UIImage *ZFLInlineImage(NGMessage *message) {
    if(![message isKindOfClass:[ZFLLiveMessage class]])return nil;
    ZFLLiveMessage *m=(ZFLLiveMessage*)message;
    NSData *data=m.thumbnail?:m.waveform;
    if(!data.length)return nil;
    NSArray *key=@[m.thumbnail?@"image":@"wave",data];
    UIImage *image=[PreviewCache() objectForKey:key];
    if(!image){
        image=m.thumbnail?DecodePreview(data):DrawWaveform(data);
        if(image.CGImage)[PreviewCache() setObject:image forKey:key
            cost:CGImageGetBytesPerRow(image.CGImage)*CGImageGetHeight(image.CGImage)+data.length];
    }
    return image;
}
CGFloat ZFLInlineHeight(NGMessage *message) {
    UIImage *image=ZFLInlineImage(message);
    if(!image)return 0;
    return ((ZFLLiveMessage*)message).thumbnail?96.0:28.0;
}
// Monotonic evidence ordering: a late acknowledgement must not erase a
// previously observed delivery/read event. Server rejection is stronger than
// submission/acceptance but not stronger than an observed receipt. These are
// event labels, not a claim of third-party delivery in self-chat.
static NSUInteger DeliveryRank(NSString *s) {
    if([s isEqual:@"Played event"]||[s isEqual:@"Own played event"])return 6;
    if([s isEqual:@"Read event"]||[s isEqual:@"Own read event"])return 5;
    if([s isEqual:@"Delivered"]||[s isEqual:@"Own delivery event"])return 4;
    if([s isEqual:@"Server rejected"])return 3;
    if([s isEqual:@"Server accepted"])return 2;
    if([s isEqual:@"Submitted — awaiting server"])return 1;
    return 0;
}
static NSString *MergeDelivery(NSString *old,NSString *next) {
    if(!next.length)return old;
    if(!old.length)return next;
    return DeliveryRank(next)>DeliveryRank(old)?next:old;
}
static BOOL DeliveryContract(void) {
    NSString *submitted=@"Submitted — awaiting server", *ack=@"Server accepted";
    NSString *nack=@"Server rejected", *delivered=@"Delivered", *read=@"Read event";
    return [MergeDelivery(nil,ack) isEqual:ack] &&
        [MergeDelivery(submitted,ack) isEqual:ack] &&
        [MergeDelivery(ack,nack) isEqual:nack] &&
        [MergeDelivery(nack,ack) isEqual:nack] &&
        [MergeDelivery(nack,delivered) isEqual:delivered] &&
        [MergeDelivery(delivered,nack) isEqual:delivered] &&
        [MergeDelivery(read,delivered) isEqual:read] &&
        [MergeDelivery(read,nack) isEqual:read] &&
        [MergeDelivery(ack,ack) isEqual:ack];
}
// ImageIO subsampling: bounded output, no application-owned full-size
// UIImage. The OS decoder's actual peak RSS still requires measurement.
static NSDictionary *ZFLPhotoPreview(NSData *data){
    if(data.length<5||data.length>4*1024*1024)return nil;
    const uint8_t *b=data.bytes;NSUInteger n=data.length;
    if(b[0]!=0xff||b[1]!=0xd8||b[2]!=0xff||b[n-2]!=0xff||b[n-1]!=0xd9)return nil;
    NSDictionary *noCache=@{(__bridge NSString*)kCGImageSourceShouldCache:@NO};
    CGImageSourceRef src=CGImageSourceCreateWithData((__bridge CFDataRef)data,(__bridge CFDictionaryRef)noCache);
    if(!src)return nil;
    NSDictionary *props=CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(src,0,(__bridge CFDictionaryRef)noCache));
    uint64_t w=[props[(__bridge NSString*)kCGImagePropertyPixelWidth] unsignedLongLongValue];
    uint64_t h=[props[(__bridge NSString*)kCGImagePropertyPixelHeight] unsignedLongLongValue];
    if(CGImageSourceGetCount(src)!=1||!w||!h||w>8192||h>8192||w*h>12000000){CFRelease(src);return nil;}
    NSMutableDictionary *opts=[noCache mutableCopy];
    opts[(__bridge NSString*)kCGImageSourceCreateThumbnailFromImageAlways]=@YES;
    opts[(__bridge NSString*)kCGImageSourceCreateThumbnailWithTransform]=@YES;
    opts[(__bridge NSString*)kCGImageSourceThumbnailMaxPixelSize]=@160;
    CGImageRef image=CGImageSourceCreateThumbnailAtIndex(src,0,(__bridge CFDictionaryRef)opts);
    CFRelease(src);
    if(!image)return nil;
    NSData *jpeg=nil;
    if(CGImageGetWidth(image)<=160&&CGImageGetHeight(image)<=160){
        for(NSNumber *quality in @[@0.65,@0.4,@0.2]){
            NSMutableData *encoded=[NSMutableData data];
            CGImageDestinationRef dst=CGImageDestinationCreateWithData((__bridge CFMutableDataRef)encoded,CFSTR("public.jpeg"),1,NULL);
            if(!dst)break;
            CGImageDestinationAddImage(dst,image,(__bridge CFDictionaryRef)@{(__bridge NSString*)kCGImageDestinationLossyCompressionQuality:quality});
            BOOL ok=CGImageDestinationFinalize(dst);CFRelease(dst);
            if(ok&&encoded.length>=5&&encoded.length<=12*1024){jpeg=encoded;break;}
        }
    }
    CGImageRelease(image);
    return jpeg?@{@"width":@(w),@"height":@(h),@"jpeg":jpeg}:nil;
}
// File ownership is explicit. Private staged files are immediately unlinked;
// the provider-selected original is never modified or deleted.
@interface ZFLAttachmentFile : NSObject
@property(nonatomic,readonly) int fd;
@property(nonatomic,readonly) uint64_t length;
+ (instancetype)openURL:(NSURL*)url;
+ (instancetype)scratch;
- (BOOL)append:(NSData*)data;
@end
@implementation ZFLAttachmentFile
- (instancetype)initWithFD:(int)fd {
    if((self=[super init]))_fd=fd;else close(fd);
    return self;
}
- (void)dealloc{if(_fd>=0)close(_fd);}
- (uint64_t)length{
    struct stat st;return fstat(_fd,&st)==0&&S_ISREG(st.st_mode)&&st.st_size>0?(uint64_t)st.st_size:0;
}
+ (instancetype)openURL:(NSURL*)url{
    if(!url.isFileURL)return nil;
    int fd=open(url.path.fileSystemRepresentation,O_RDONLY|O_NOFOLLOW|O_NONBLOCK);
    if(fd<0)return nil;
    struct stat st;
    if(fstat(fd,&st)!=0||!S_ISREG(st.st_mode)||st.st_size<=0){close(fd);return nil;}
    return [[self alloc]initWithFD:fd];
}
+ (instancetype)scratch{
    NSString *name=[NSTemporaryDirectory() stringByAppendingPathComponent:@"zfl-send-XXXXXXXX"];
    char *path=strdup(name.fileSystemRepresentation);
    if(!path)return nil;
    int fd=mkstemp(path);
    if(fd>=0){
        if(fchmod(fd,0600)!=0||unlink(path)!=0){close(fd);unlink(path);fd=-1;}
    }
    free(path);
    return fd<0?nil:[[self alloc]initWithFD:fd];
}
- (BOOL)append:(NSData*)data{
    const uint8_t *bytes=data.bytes;NSUInteger offset=0;
    while(offset<data.length){
        ssize_t n=write(_fd,bytes+offset,MIN((NSUInteger)8192,data.length-offset));
        if(n<0&&errno==EINTR)continue;
        if(n<=0)return NO;
        offset+=(NSUInteger)n;
    }
    return YES;
}
@end
// Disk headroom, not a file-size policy. The 64 MiB free-space floor
// preserves room for normal app/database work (prior MediaBudget policy).
static BOOL ZFLSpoolRoom(ZFLAttachmentFile *file,uint64_t plaintext,uint64_t extra){
    if(!file||plaintext>UINT32_MAX-32)return NO; // current ARMv7 encrypted_len addressability
    struct statfs fs;
    if(fstatfs(file.fd,&fs)!=0||fs.f_bavail<=0||fs.f_bsize==0)return NO;
    uint64_t available=(uint64_t)fs.f_bavail*(uint64_t)fs.f_bsize;
    uint64_t cipher=(plaintext/16+1)*16+10;
    return extra<=UINT64_MAX-cipher-64ULL*1024*1024&&available>=extra+cipher+64ULL*1024*1024;
}
static size_t ZFLReadImageBytes(void *info,void *buffer,off_t position,size_t count){
    if(position<0)return 0;
    ZFLAttachmentFile *file=(__bridge ZFLAttachmentFile*)info;
    size_t done=0;
    while(done<count){
        ssize_t n=pread(file.fd,(uint8_t*)buffer+done,MIN((size_t)8192,count-done),position+(off_t)done);
        if(n<0&&errno==EINTR)continue;
        if(n<=0)break;
        done+=(size_t)n;
    }
    return done;
}
static void ZFLReleaseImageFile(void *info){(void)CFBridgingRelease(info);}
static CGImageSourceRef ZFLImageSourceForFile(ZFLAttachmentFile *file){
    if(!file.length||file.length>INT64_MAX)return NULL;
    CGDataProviderDirectCallbacks callbacks={0,NULL,NULL,ZFLReadImageBytes,ZFLReleaseImageFile};
    void *info=(__bridge_retained void*)file;
    CGDataProviderRef provider=CGDataProviderCreateDirect(info,(off_t)file.length,&callbacks);
    if(!provider){ZFLReleaseImageFile(info);return NULL;}
    CGImageSourceRef src=CGImageSourceCreateWithDataProvider(provider,
        (__bridge CFDictionaryRef)@{(__bridge NSString*)kCGImageSourceShouldCache:@NO});
    CGDataProviderRelease(provider);return src;
}
static NSData *ZFLSmallJPEG(CGImageRef image){
    if(!image||CGImageGetWidth(image)>160||CGImageGetHeight(image)>160)return nil;
    for(NSNumber *quality in @[@0.65,@0.4,@0.2]){
        NSMutableData *encoded=[NSMutableData data];
        CGImageDestinationRef dest=CGImageDestinationCreateWithData((__bridge CFMutableDataRef)encoded,CFSTR("public.jpeg"),1,NULL);
        if(!dest)break;
        CGImageDestinationAddImage(dest,image,(__bridge CFDictionaryRef)@{(__bridge NSString*)kCGImageDestinationLossyCompressionQuality:quality});
        BOOL ok=CGImageDestinationFinalize(dest);CFRelease(dest);
        if(ok&&encoded.length>=5&&encoded.length<=12*1024)return encoded;
    }
    return nil;
}
static NSDictionary *ZFLFilePhotoInfo(ZFLAttachmentFile *file){
    CGImageSourceRef src=ZFLImageSourceForFile(file);
    if(!src)return @{};
    NSDictionary *props=CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(src,0,NULL));
    uint64_t w=[props[(__bridge NSString*)kCGImagePropertyPixelWidth] unsignedLongLongValue];
    uint64_t h=[props[(__bridge NSString*)kCGImagePropertyPixelHeight] unsignedLongLongValue];
    NSMutableDictionary *meta=[NSMutableDictionary dictionary];
    if(w&&h&&w<=UINT32_MAX&&h<=UINT32_MAX){
        meta[@"width"]=@(w);meta[@"height"]=@(h);
        // Above decoder budget use only an existing embedded thumbnail.
        // Never block original file transfer based on pixel count.
        BOOL decode=w<=8192&&h<=8192&&w*h<=12000000;
        NSDictionary *opts=@{(__bridge NSString*)kCGImageSourceShouldCache:@NO,
            (__bridge NSString*)kCGImageSourceCreateThumbnailFromImageAlways:@(decode),
            (__bridge NSString*)kCGImageSourceCreateThumbnailWithTransform:@YES,
            (__bridge NSString*)kCGImageSourceThumbnailMaxPixelSize:@160};
        if(CGImageSourceGetCount(src)==1){
            CGImageRef image=CGImageSourceCreateThumbnailAtIndex(src,0,(__bridge CFDictionaryRef)opts);
            NSData *jpg=ZFLSmallJPEG(image);if(image)CGImageRelease(image);
            if(jpg)meta[@"thumb"]=[jpg base64EncodedStringWithOptions:0];
        }
    }
    CFRelease(src);return meta;
}
// Optional conversion, never the only way to transmit a large photo.
// The output resolution is explicitly communicated to the user.
// This limits decoded pixels, not original file size.
static size_t ZFLWriteJPEGBytes(void *info,const void *bytes,size_t count){
    ZFLAttachmentFile *file=(__bridge ZFLAttachmentFile*)info;
    if(!ZFLSpoolRoom(file,file.length+count,count))return 0;
    size_t done=0;
    while(done<count){
        ssize_t n=write(file.fd,(const uint8_t*)bytes+done,MIN((size_t)8192,count-done));
        if(n<0&&errno==EINTR)continue;
        if(n<=0)break;
        done+=(size_t)n;
    }
    return done;
}
static ZFLAttachmentFile *ZFLJPEGFileFromImage(CGImageRef image){
    if(!image||CGImageGetWidth(image)>2048||CGImageGetHeight(image)>2048)return nil;
    ZFLAttachmentFile *file=[ZFLAttachmentFile scratch];
    if(!file)return nil;
    CGDataConsumerCallbacks callbacks={ZFLWriteJPEGBytes,NULL};
    CGDataConsumerRef consumer=CGDataConsumerCreate((__bridge void*)file,&callbacks);
    if(!consumer)return nil;
    CGImageDestinationRef dest=CGImageDestinationCreateWithDataConsumer(consumer,CFSTR("public.jpeg"),1,NULL);
    CGDataConsumerRelease(consumer);
    if(!dest)return nil;
    CGImageDestinationAddImage(dest,image,(__bridge CFDictionaryRef)@{(__bridge NSString*)kCGImageDestinationLossyCompressionQuality:@0.88});
    BOOL ok=CGImageDestinationFinalize(dest);CFRelease(dest);
    return ok&&file.length?file:nil;
}
static ZFLAttachmentFile *ZFLCompatibleJPEG(ZFLAttachmentFile *source,BOOL webp){
    if(!source.length)return nil;
    CGImageRef image=NULL;
    if(webp){
        // Reuse the already-qualified bounded WebP decoder. This decode
        // budget does not constrain original-as-document or sticker send.
        if(source.length>4*1024*1024)return nil;
        NSMutableData *data=[NSMutableData dataWithLength:(NSUInteger)source.length];
        if(ZFLReadImageBytes((__bridge void*)source,data.mutableBytes,0,data.length)!=data.length)return nil;
        uint8_t *rgba=NULL;int w=0,h=0;
        if(!zfl_webp_first_rgba(data.bytes,data.length,&rgba,&w,&h))return nil;
        CGDataProviderRef provider=CGDataProviderCreateWithData(NULL,rgba,(size_t)w*h*4,ZFLReleaseRGBA);
        if(!provider){zfl_codec_free(rgba);return nil;}
        CGColorSpaceRef space=CGColorSpaceCreateDeviceRGB();
        if(space){image=CGImageCreate(w,h,8,32,(size_t)w*4,space,kCGImageAlphaLast|kCGBitmapByteOrder32Big,provider,NULL,false,kCGRenderingIntentDefault);CGColorSpaceRelease(space);}
        CGDataProviderRelease(provider);
    }else{
        CGImageSourceRef src=ZFLImageSourceForFile(source);
        if(!src)return nil;
        NSDictionary *props=CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(src,0,NULL));
        uint64_t w=[props[(__bridge NSString*)kCGImagePropertyPixelWidth] unsignedLongLongValue];
        uint64_t h=[props[(__bridge NSString*)kCGImagePropertyPixelHeight] unsignedLongLongValue];
        if(CGImageSourceGetCount(src)==1&&w&&h&&w<=8192&&h<=8192&&w*h<=12000000){
            NSDictionary *opts=@{(__bridge NSString*)kCGImageSourceShouldCache:@NO,
                (__bridge NSString*)kCGImageSourceCreateThumbnailFromImageAlways:@YES,
                (__bridge NSString*)kCGImageSourceCreateThumbnailWithTransform:@YES,
                (__bridge NSString*)kCGImageSourceThumbnailMaxPixelSize:@2048};
            image=CGImageSourceCreateThumbnailAtIndex(src,0,(__bridge CFDictionaryRef)opts);
        }
        CFRelease(src);
    }
    ZFLAttachmentFile *result=ZFLJPEGFileFromImage(image);
    if(image)CGImageRelease(image);
    return result;
}
static BOOL ZFLFilePresentationContract(NSData *jpeg,NSData *png){
    ZFLAttachmentFile *file=[ZFLAttachmentFile scratch];
    if(!file||![file append:jpeg]||file.length!=jpeg.length)return NO;
    struct stat st;
    if(fstat(file.fd,&st)!=0||st.st_nlink!=0||(st.st_mode&077)!=0)return NO;
    NSDictionary *meta=ZFLFilePhotoInfo(file);
    NSData *thumb=[[NSData alloc]initWithBase64EncodedString:meta[@"thumb"]?:@"" options:0];
    if(![meta[@"width"] isEqual:@4]||![meta[@"height"] isEqual:@4]||!DecodePreview(thumb))return NO;
    ZFLAttachmentFile *original=[ZFLAttachmentFile scratch];
    if(!original||![original append:png])return NO;
    ZFLAttachmentFile *converted=ZFLCompatibleJPEG(original,NO);
    uint8_t magic[3]={0};
    if(!converted||pread(converted.fd,magic,3,0)!=3||magic[0]!=255||magic[1]!=216||magic[2]!=255||original.length!=png.length)return NO;
    NSDictionary *convertedMeta=ZFLFilePhotoInfo(converted);
    return [convertedMeta[@"width"] isEqual:@4]&&[convertedMeta[@"height"] isEqual:@4];
}
static BOOL PresentationContract(void) {
    if(!DeliveryContract()||!RoutingContract())return NO;
    UIGraphicsBeginImageContextWithOptions(CGSizeMake(4,4),YES,1);
    [[UIColor redColor]setFill];UIRectFill(CGRectMake(0,0,4,4));
    UIImage *image=UIGraphicsGetImageFromCurrentImageContext();UIGraphicsEndImageContext();
    NSData *jpg=UIImageJPEGRepresentation(image,0.7);
    NSDictionary *photo=ZFLPhotoPreview(jpg);
    if(![photo[@"width"] isEqual:@4]||![photo[@"height"] isEqual:@4]||!DecodePreview(photo[@"jpeg"])||ZFLPhotoPreview([NSData data]))return NO;
    if(!ZFLFilePresentationContract(jpg,UIImagePNGRepresentation(image)))return NO;
    UIImage *decoded=DecodePreview(jpg);
    uint8_t wave[]={0,20,80,40};
    NSData *actual=[NSData dataWithBytes:wave length:sizeof(wave)];
    if(!(decoded!=nil && decoded.size.width==4 && decoded.size.height==4 &&
        DrawWaveform(actual)!=nil && DrawWaveform([NSData data])==nil &&
        DecodePreview([@"invalid" dataUsingEncoding:NSUTF8StringEncoding])==nil))return NO;
    ZFLLiveMessage *fixture=[[ZFLLiveMessage alloc]initWithIdentifier:@"offline" dialogIdentifier:@"self"
        text:@"Photo" date:[NSDate date] outgoing:YES];
    CGFloat plain=[NGMessageCell heightForMessage:fixture constrainedWidth:320];
    fixture.thumbnail=jpg;
    CGFloat media=[NGMessageCell heightForMessage:fixture constrainedWidth:320];
    if(media<plain+96)return NO;
    NGMessageCell *cell=[[NGMessageCell alloc]initWithStyle:UITableViewCellStyleDefault reuseIdentifier:@"offline"];
    cell.frame=CGRectMake(0,0,320,media);
    [cell configureWithMessage:fixture];[cell setNeedsLayout];[cell layoutIfNeeded];
    UIImageView *preview=[cell valueForKey:@"inlineImageView"];
    if(!preview.image||preview.hidden||CGRectGetHeight(preview.frame)!=96)return NO;
    fixture.thumbnail=nil;
    [cell configureWithMessage:fixture];[cell setNeedsLayout];[cell layoutIfNeeded];
    return preview.image==nil&&preview.hidden;
}

// Used by the donor cell for display only. Do not modify the original body.
NSString *ZFLDisplayText(NGMessage *message) {
    if(![message isKindOfClass:[ZFLLiveMessage class]]) return message.text;
    ZFLLiveMessage *m=(ZFLLiveMessage*)message;
    NSString *body=m.mediaReference?[message.text stringByAppendingString:@"\nTap to open attachment"]:message.text;
    if(m.participant.length&&!m.isOutgoing){
        NSString *label=[m.participant hasSuffix:@"@lid"]?[NSString stringWithFormat:@"Participant %@",m.participant]:
            [@"+" stringByAppendingString:[[m.participant componentsSeparatedByString:@"@"] firstObject]];
        if(m.senderName.length)label=[NSString stringWithFormat:@"%@ · %@",m.senderName,label];
        body=[NSString stringWithFormat:@"%@\n%@",label,body];
    }
    return m.delivery.length ? [NSString stringWithFormat:@"%@\n%@",body,m.delivery] : body;
}

@interface ZFLLiveBackend : NSObject <NGMessagingBackend,UIDocumentInteractionControllerDelegate,UIDocumentPickerDelegate,UIImagePickerControllerDelegate,UINavigationControllerDelegate,UIPopoverPresentationControllerDelegate>
@property(nonatomic,readonly) NSString *status;
@property(nonatomic,readonly) NSString *code;
@property(nonatomic,readonly) BOOL active;
@property(nonatomic,readonly) BOOL connected;
@property(nonatomic,readonly) BOOL hasSession;
+ (instancetype)shared;
- (void)start:(NSString *)phone direct:(BOOL)direct;
- (void)start:(NSString *)phone direct:(BOOL)direct foregroundReconnect:(BOOL)reconnect;
- (void)stop;
- (void)openHistory:(NSString*)dialog;
- (void)notificationVisible:(NSString*)dialog visible:(BOOL)visible;
- (void)requestNotificationPermission;
- (BOOL)canSendTo:(NSString*)dialog;
- (BOOL)canAttachTo:(NSString*)dialog;
- (void)pickAttachment:(NSString*)dialog presenter:(UIViewController*)presenter;
- (void)closeHistory:(NSString*)dialog;
- (void)olderHistory:(NSString*)dialog;
- (BOOL)canLoadHistory:(NSString*)dialog;
- (BOOL)canRequestPhoneHistory:(NSString*)dialog;
- (void)requestPhoneHistory:(NSString*)dialog;
- (void)openMedia:(ZFLLiveMessage*)message presenter:(UIViewController*)presenter;
- (NSString*)historyStatus:(NSString*)dialog;
@end

@implementation ZFLLiveBackend {
    zfl_live *_engine;
    ZFLLifecycle _lifecycle;
    NSTimeInterval _networkRetryAt;
    NSMutableSet<NSArray*> *_notificationSeen;
    NSMutableDictionary<NSString*,NSNumber*> *_unread;
    NSString *_visibleDialog;
    BOOL _notificationDrain;
    NSTimer *_timer;
    NSMutableArray<ZFLLiveMessage *> *_messages;
    NSMutableDictionary<NSString *,NSString *> *_historyNames;
    NSMutableDictionary<NSString *,NSString *> *_groupNames;
    NSMutableDictionary<NSArray *,NSDictionary *> *_senderNames;
    NSMutableDictionary<NSString *,NSDictionary *> *_dialogSummaries;
    NSMutableDictionary<NSArray *,NSDictionary *> *_early;
    NGMessageCompletion _pending;
    NSString *_pendingDialog;
    BOOL _attachmentPicking;
    NSString *_attachmentDialog;
    __weak UIViewController *_attachmentPresenter;
    UIDocumentPickerViewController *_attachmentPicker;
    UIImagePickerController *_photoPicker;
    NSUInteger _attachmentGeneration;
    NSUInteger _attachmentSession;
    PHAssetResourceDataRequestID _photoRequest;
    BOOL _photoRequestActive;
    NSString *_session;
    NSString *_status;
    NSString *_code;
    NSDate *_codeExpiry;
    BOOL _connected;
    BOOL _allowDirect;
    BOOL _stopping;
    BOOL _terminal;
    UIBackgroundTaskIdentifier _backgroundTask;
    NSMutableDictionary *_diagnostics;
    NSString *_diagnosticPath;
    // A single serial queue owns the native SQLite handle. Never run
    // Keychain, encryption, or database reads on the main run loop.
    dispatch_queue_t _archiveQueue;
    zfl_personal_archive *_archive;
    NSUInteger _archiveGeneration;
    NSUInteger _archivePending;
    BOOL _archiveAccepting;
    NSString *_mediaToken;
    NSString *_mediaDirectory;
    NSString *_mediaPath;
    NSString *_mediaConverted;
    BOOL _mediaConverting;
    ZFLAttachmentPlayer *_mediaPlayer;
    BOOL _mediaAnimated;
    NSNumber *_mediaLength;
    __weak UIViewController *_mediaPresenter;
    UIDocumentInteractionController *_mediaPreview;
    NSUInteger _historyImported;
    BOOL _historyPartial;
    BOOL _historyUIChanged;
    NSString *_historyDialog;
    NSMutableArray<ZFLLiveMessage*> *_olderRows;
    NSDictionary *_historyCursor;
    NSDictionary *_historyAnchor;
    NSString *_phoneHistoryDialog;
    NSDate *_phoneHistoryDeadline;
    NSString *_phoneHistoryNotice;
    NSUInteger _historyGeneration;
    BOOL _historyLoading;
    BOOL _historyFailed;
}
+ (instancetype)shared {
    static ZFLLiveBackend *b;
    static dispatch_once_t once;
    dispatch_once(&once,^{b=[[self alloc]init];});
    return b;
}
- (instancetype)init {
    if((self=[super init])){
        _archiveQueue=dispatch_queue_create("com.lmhdez.zapfast-legacy.history",DISPATCH_QUEUE_SERIAL);
        _messages=[NSMutableArray array];_early=[NSMutableDictionary dictionary];
        _notificationSeen=[NSMutableSet set];_unread=[NSMutableDictionary dictionary];
        _historyNames=[NSMutableDictionary dictionary];_groupNames=[NSMutableDictionary dictionary];_senderNames=[NSMutableDictionary dictionary];_dialogSummaries=[NSMutableDictionary dictionary];
        _status=@"Disconnected — connect manually";
        _backgroundTask=UIBackgroundTaskInvalid;
        _lifecycle.active=[UIApplication sharedApplication].applicationState==UIApplicationStateActive;
        _diagnostics=[@{@"presentation_contract":@(PresentationContract()&&ZFLArchiveKeyPolicyContract()&&ZFLArchivePageUIContract()&&[self offlineRoutingStoreContract]&&zfl_lifecycle_contract()),@"lifecycle_contract":@(zfl_lifecycle_contract()),@"startup_rss_bytes":ZFLDemoRSS(),@"launch_pid":@(getpid()),
            @"started_at":@([[NSDate date] timeIntervalSince1970]),@"active":@NO,@"connected":@0,
            @"submitted":@0,@"inbound_text":@0,@"inbound_media":@0,@"server_ack":@0,
            @"server_nack":@0,@"receipt_events":@0,@"clean_shutdown":@0,
            @"uncertain_send":@0,@"errors":@0,@"timer_observed":@0,@"timer_unknown":@0,@"timer_conflict":@0} mutableCopy];
        NSString *docs=[NSSearchPathForDirectoriesInDomains(NSDocumentDirectory,NSUserDomainMask,YES) firstObject];
        _diagnosticPath=[docs stringByAppendingPathComponent:@"zfl-preview-report.plist"];
        [self saveDiagnostics];
        NSString *base=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
        NSString *dir=[base stringByAppendingPathComponent:@"ZapFastSession"];
        NSError *err=nil;
        BOOL ok=[[NSFileManager defaultManager] createDirectoryAtPath:dir withIntermediateDirectories:YES
            attributes:@{NSFilePosixPermissions:@0700,NSFileProtectionKey:NSFileProtectionCompleteUntilFirstUserAuthentication} error:&err];
        if(ok) {
            NSURL *url=[NSURL fileURLWithPath:dir isDirectory:YES];
            [url setResourceValue:@YES forKey:NSURLIsExcludedFromBackupKey error:nil];
            _session=[dir stringByAppendingPathComponent:@"zfl-session.sqlite"];
        } else { _status=@"Private session directory unavailable"; }
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(becameActive:) name:UIApplicationDidBecomeActiveNotification object:nil];
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(background:)
            name:UIApplicationDidEnterBackgroundNotification object:nil];
    }
    return self;
}
- (void)saveDiagnostics {
    // No phone number, pairing code, identifiers, text, thumbnails or paths.
    if(_diagnosticPath)[_diagnostics writeToFile:_diagnosticPath atomically:YES];
}
- (void)count:(NSString*)key {
    _diagnostics[key]=@([_diagnostics[key] unsignedLongLongValue]+1);
    [self saveDiagnostics];
}
- (NSString*)status{return _status;}
- (NSString*)code{return _code;}
- (BOOL)connected{return _connected;}
- (BOOL)active{return _engine!=NULL;}
- (BOOL)hasSession{return _session && [[NSFileManager defaultManager] fileExistsAtPath:_session];}
- (void)requestNotificationPermission {
    UIApplication *app=[UIApplication sharedApplication];
    [app registerUserNotificationSettings:[UIUserNotificationSettings settingsForTypes:(UIUserNotificationTypeAlert|UIUserNotificationTypeBadge) categories:nil]];
}
- (void)updateNotificationBadge {
    UIApplication *app=[UIApplication sharedApplication];
    if(!(app.currentUserNotificationSettings.types&UIUserNotificationTypeBadge))return;
    NSUInteger total=0;for(NSNumber *n in _unread.allValues)total+=n.unsignedIntegerValue;
    app.applicationIconBadgeNumber=(NSInteger)total;
}
- (void)notificationVisible:(NSString*)dialog visible:(BOOL)visible {
    if(!ValidDialog(dialog))return;
    if(!visible){if([_visibleDialog isEqual:dialog])_visibleDialog=nil;return;}
    _visibleDialog=[dialog copy];
    if([UIApplication sharedApplication].applicationState==UIApplicationStateActive&&_unread[dialog]){
        [_unread removeObjectForKey:dialog];[self updateNotificationBadge];[self changed];
    }
}
- (void)observeIncomingNotification:(NSDictionary*)event message:(ZFLLiveMessage*)message duplicate:(BOOL)duplicate {
    NSArray *key=message.routeKey;
    NSNumber *stamp=[event[@"timestamp"] isKindOfClass:[NSNumber class]]?event[@"timestamp"]:nil;
    if(!key||!zfl_notification_accept(_lifecycle.authenticated&&(_connected||_notificationDrain),
        !message.isOutgoing&&![key[0] isEqual:DialogID],stamp&&zfl_notification_fresh(stamp.doubleValue,[[NSDate date] timeIntervalSince1970]),
        duplicate||[_notificationSeen containsObject:key],_notificationSeen.count))return;
    [_notificationSeen addObject:key];
    UIApplication *app=[UIApplication sharedApplication];
    BOOL foreground=app.applicationState==UIApplicationStateActive;
    if(!zfl_notification_unread(foreground,[_visibleDialog isEqual:key[0]]))return;
    _unread[key[0]]=@([_unread[key[0]] unsignedIntegerValue]+1);
    [self updateNotificationBadge];
    if(zfl_notification_alert(foreground,(app.currentUserNotificationSettings.types&UIUserNotificationTypeAlert)!=0)){
        UILocalNotification *notice=[[UILocalNotification alloc]init];
        notice.alertBody=@"New message in ZapFast";
        [app presentLocalNotificationNow:notice];
    }
}
- (void)changed {
    [[NSNotificationCenter defaultCenter] postNotificationName:Changed object:self];
}
- (void)setStatus:(NSString*)s {
    _status=[s copy];
    [[NSNotificationCenter defaultCenter] postNotificationName:StatusChanged object:self];
}
- (void)mediaAlert:(NSString*)text presenter:(UIViewController*)presenter {
    if(!presenter.view.window||presenter.presentedViewController||
        (presenter.navigationController&&presenter.navigationController.topViewController!=presenter))return;
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Attachment" message:text preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
    [presenter presentViewController:a animated:YES completion:nil];
}
- (void)clearMedia {
    // Only the app-created temporary file and its exclusive directory.
    _mediaPlayer=nil;_mediaAnimated=NO;
    if(_mediaConverted)unlink(_mediaConverted.fileSystemRepresentation);
    _mediaConverted=nil;_mediaConverting=NO;
    if(_mediaPath)unlink(_mediaPath.fileSystemRepresentation);
    if(_mediaDirectory)rmdir(_mediaDirectory.fileSystemRepresentation);
    _mediaToken=nil;_mediaPath=nil;_mediaDirectory=nil;_mediaLength=nil;_mediaPreview=nil;_mediaPresenter=nil;
}
- (void)openMedia:(ZFLLiveMessage*)message presenter:(UIViewController*)presenter {
    if(!message.mediaReference||!message.mediaKind)return;
    if(!_connected||!_engine||_stopping){[self mediaAlert:@"Connect to download this attachment." presenter:presenter];return;}
    if(_mediaToken||_mediaPreview){[self mediaAlert:@"An attachment is already open or downloading." presenter:presenter];return;}
    NSDictionary *r=message.mediaReference;
    if(![r[@"length"] isKindOfClass:[NSNumber class]]||[r[@"length"] unsignedLongLongValue]==0||
        [r[@"length"] unsignedLongLongValue]>32ULL*1024*1024)return;
    NSString *mime=[r[@"mime"] isKindOfClass:[NSString class]]?[r[@"mime"] lowercaseString]:@"";
    mime=[[mime componentsSeparatedByString:@";"] firstObject];
    NSDictionary *exts=@{@"image/jpeg":@"jpg",@"image/png":@"png",@"image/webp":@"webp",@"image/gif":@"gif",
        @"video/mp4":@"mp4",@"video/quicktime":@"mov",@"video/webm":@"webm",@"video/x-matroska":@"mkv",
        @"video/x-msvideo":@"avi",@"video/3gpp":@"3gp",
        @"audio/mp4":@"m4a",@"audio/m4a":@"m4a",@"audio/x-m4a":@"m4a",@"audio/aac":@"aac",@"audio/amr":@"amr",
        @"audio/mpeg":@"mp3",@"audio/ogg":@"ogg",@"application/ogg":@"ogg",@"audio/wav":@"wav",@"audio/flac":@"flac",
        @"application/pdf":@"pdf",@"application/zip":@"zip",@"text/plain":@"txt",@"text/csv":@"csv",
        @"text/html":@"html",@"application/json":@"json",@"application/msword":@"doc",
        @"application/vnd.ms-excel":@"xls",@"application/vnd.ms-powerpoint":@"ppt",
        @"application/vnd.openxmlformats-officedocument.wordprocessingml.document":@"docx",
        @"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet":@"xlsx",
        @"application/vnd.openxmlformats-officedocument.presentationml.presentation":@"pptx"};
    NSString *ext=exts[mime]?:@"bin";
    NSString *token=[[[NSUUID UUID] UUIDString] stringByReplacingOccurrencesOfString:@"-" withString:@""];
    if(token.length!=32)return;
    NSString *dir=[NSTemporaryDirectory() stringByAppendingPathComponent:[@"zfl-media-" stringByAppendingString:token]];
    NSString *path=[dir stringByAppendingPathComponent:[@"media." stringByAppendingString:ext]];
    if(mkdir(dir.fileSystemRepresentation,0700)!=0){[self mediaAlert:@"Temporary storage unavailable." presenter:presenter];return;}
    _mediaToken=token;_mediaDirectory=dir;_mediaPath=path;_mediaPresenter=presenter;_mediaLength=r[@"length"];
    _mediaAnimated=message.mediaAnimated;
    NSData *request=[NSJSONSerialization dataWithJSONObject:@{@"token":token,@"type":message.mediaKind,@"reference":r} options:0 error:nil];
    NSData *dest=[path dataUsingEncoding:NSUTF8StringEncoding];
    if(!request.length||request.length>8192||dest.length>1024||
        zfl_live_request_media(_engine,request.bytes,(uint32_t)request.length,dest.bytes,(uint32_t)dest.length)!=0){
        [self clearMedia];[self mediaAlert:@"Download could not be queued." presenter:presenter];return;
    }
    [self setStatus:@"Downloading attachment…"];
}
- (void)mediaResult:(NSDictionary*)event {
    if(!_mediaToken||![_mediaToken isEqual:event[@"token"]])return;
    UIViewController *presenter=_mediaPresenter;
    struct stat s;
    BOOL valid=[event[@"ok"] isEqual:@YES]&&_mediaPath&&lstat(_mediaPath.fileSystemRepresentation,&s)==0&&
        S_ISREG(s.st_mode)&&s.st_uid==getuid()&&s.st_nlink==1&&(s.st_mode&07777)==0600&&
        s.st_size>0&&(unsigned long long)s.st_size==[_mediaLength unsignedLongLongValue];
    if(!valid){
        [self clearMedia];[self setStatus:@"Attachment download failed"];
        [self mediaAlert:@"The attachment could not be downloaded or verified. It may have expired." presenter:presenter];return;
    }
    if(!_connected||!presenter.view.window||presenter.presentedViewController||
        (presenter.navigationController&&presenter.navigationController.topViewController!=presenter)){
        [self clearMedia];return;
    }
    NSString *ext=_mediaPath.pathExtension;
    if([ext isEqual:@"webp"]&&_mediaAnimated){[self presentPlayerAtPath:_mediaPath animation:YES presenter:presenter];return;}
    if([ext isEqual:@"webp"]||[ext isEqual:@"ogg"]){
        // Keep the original until the background conversion has finished.
        // On shutdown, the callback owns cleanup; do not race the decoder.
        _mediaConverting=YES;
        NSString *token=[_mediaToken copy],*input=[_mediaPath copy];
        BOOL audio=[ext isEqual:@"ogg"];
        NSString *output=[_mediaDirectory stringByAppendingPathComponent:audio?@"decoded.wav":@"decoded.png"];
        _mediaConverted=output;
        [self setStatus:@"Decoding attachment…"];
        dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT,0),^{
            @autoreleasepool{
                BOOL ok=audio?zfl_opus_to_wav(input.fileSystemRepresentation,output.fileSystemRepresentation):ZFLWebPToPNG(input,output);
                dispatch_async(dispatch_get_main_queue(),^{
                    if(![self->_mediaToken isEqual:token])return;
                    self->_mediaConverting=NO;
                    UIViewController *p=self->_mediaPresenter;
                    if(!ok||!self->_connected||!p.view.window||p.presentedViewController||
                       (p.navigationController&&p.navigationController.topViewController!=p)){
                        [self clearMedia];
                        if(!ok)[self mediaAlert:@"Could not decode this attachment. WebP is limited to 1 megapixel; Opus to 10 minutes." presenter:p];
                        return;
                    }
                    if(audio)[self presentPlayerAtPath:output animation:NO presenter:p];
                    else [self presentMediaAtPath:output presenter:p];
                });
            }
        });
        return;
    }
    [self presentMediaAtPath:_mediaPath presenter:presenter];
}
- (void)presentPlayerAtPath:(NSString*)path animation:(BOOL)animation presenter:(UIViewController*)presenter {
    ZFLAttachmentPlayer *player=[ZFLAttachmentPlayer new];player.path=path;player.animation=animation;
    NSString *token=[_mediaToken copy];
    __weak ZFLLiveBackend *weakSelf=self;
    player.onClose=^{
        ZFLLiveBackend *b=weakSelf;
        if(b&&[b->_mediaToken isEqual:token])[b clearMedia];
    };
    _mediaPlayer=player;
    UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:player];
    nav.modalPresentationStyle=UIModalPresentationFullScreen;
    [presenter presentViewController:nav animated:YES completion:nil];
    [self setStatus:animation?@"Playing sticker":@"Playing attachment"];
}
- (void)presentMediaAtPath:(NSString*)path presenter:(UIViewController*)presenter {
    [self setStatus:@"Attachment downloaded"];
    _mediaPreview=[UIDocumentInteractionController interactionControllerWithURL:[NSURL fileURLWithPath:path]];
    _mediaPreview.delegate=self;
    if(![_mediaPreview presentPreviewAnimated:YES]){
        if(![_mediaPreview presentOpenInMenuFromRect:presenter.view.bounds inView:presenter.view animated:YES]){
            [self clearMedia];
            [self mediaAlert:@"Download verified, but this format is not supported by the iOS 9 viewer." presenter:presenter];
        }
    }
}
- (UIViewController*)documentInteractionControllerViewControllerForPreview:(UIDocumentInteractionController*)controller {
    return _mediaPresenter;
}
- (void)documentInteractionControllerDidEndPreview:(UIDocumentInteractionController*)controller {
    if(controller==_mediaPreview)[self clearMedia];
}
- (void)closePersonalArchive {
    _archiveAccepting=NO;
    dispatch_async(_archiveQueue,^{
        if(self->_archive)zfl_personal_archive_close(&self->_archive);
    });
}
- (void)mergeDialogSummary:(NSDictionary*)summary {
    NSString *route=summary[@"dialog"],*identifier=summary[@"id"],*text=summary[@"text"];
    NSNumber *stamp=summary[@"timestamp"];
    if(!ValidDialog(route)||(![route isEqual:DialogID]&&!_allowDirect)||
        ![identifier isKindOfClass:[NSString class]]||identifier.length==0||identifier.length>256||
        ![text isKindOfClass:[NSString class]]||![stamp isKindOfClass:[NSNumber class]]||
        stamp.doubleValue<=0||stamp.doubleValue>4102444800.0)return;
    NSDictionary *old=_dialogSummaries[route];
    if(old&&([old[@"timestamp"] doubleValue]>stamp.doubleValue||
        ([old[@"timestamp"] doubleValue]==stamp.doubleValue&&[old[@"id"] compare:identifier]!=NSOrderedAscending)))return;
    if(!_dialogSummaries[route]&&_dialogSummaries.count>=512){
        NSString *oldest=nil;double t=DBL_MAX;
        for(NSString *key in _dialogSummaries){
            if([key isEqual:DialogID])continue;
            double v=[_dialogSummaries[key][@"timestamp"] doubleValue];
            if(v<t){t=v;oldest=key;}
        }
        if(!oldest||t>=stamp.doubleValue)return;
        [_dialogSummaries removeObjectForKey:oldest];
    }
    NSDictionary *labels=@{@"photo":@"Photo",@"video":@"Video",@"voice":@"Voice message",@"audio":@"Audio",@"sticker":@"Sticker",@"document":@"Document"};
    NSString *kind=[summary[@"media_type"] isKindOfClass:[NSString class]]?summary[@"media_type"]:nil;
    if(kind&&labels[kind])text=labels[kind];
    if(text.length>160)text=[text substringToIndex:160];
    _dialogSummaries[route]=@{@"timestamp":stamp,@"id":identifier,@"text":text};
}
- (void)loadSavedDialogPage:(NSDictionary*)cursor generation:(NSUInteger)generation page:(NSUInteger)index {
    if(!_archiveAccepting||!_allowDirect||generation!=_archiveGeneration||index>=64)return;
    dispatch_async(_archiveQueue,^{
        @autoreleasepool{
            NSMutableData *buffer=[NSMutableData dataWithLength:32768];
            uint32_t n=0;
            int32_t rc=self->_archive?zfl_personal_archive_dialogs(self->_archive,
                cursor?[cursor[@"watermark"] longLongValue]:-1,
                cursor?[cursor[@"before_timestamp"] longLongValue]:4102444801LL,
                cursor?[cursor[@"before_seq"] longLongValue]:INT64_MAX,
                buffer.mutableBytes,(uint32_t)buffer.length,&n):-2;
            id p=rc==0&&n>0&&n<=buffer.length?[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buffer.bytes length:n] options:0 error:nil]:nil;
            BOOL valid=[p isKindOfClass:[NSDictionary class]]&&[p[@"rows"] isKindOfClass:[NSArray class]]&&
                [p[@"rows"] count]<=8&&[p[@"watermark"] isKindOfClass:[NSNumber class]]&&
                [p[@"before_timestamp"] isKindOfClass:[NSNumber class]]&&[p[@"before_seq"] isKindOfClass:[NSNumber class]]&&
                [p[@"more"] isKindOfClass:[NSNumber class]];
            dispatch_async(dispatch_get_main_queue(),^{
                if(self->_archiveGeneration!=generation||!self->_archiveAccepting)return;
                if(!valid){[self setStatus:@"Saved conversations partially loaded"];return;}
                for(id row in p[@"rows"])if([row isKindOfClass:[NSDictionary class]])[self mergeDialogSummary:row];
                [self changed];
                if([p[@"more"] boolValue]){
                    if(index+1>=64){[self setStatus:@"Showing up to 512 saved conversations"];return;}
                    NSDictionary *next=@{@"watermark":p[@"watermark"],@"before_timestamp":p[@"before_timestamp"],@"before_seq":p[@"before_seq"]};
                    [self loadSavedDialogPage:next generation:generation page:index+1];
                }
            });
        }
    });
}
- (void)openPersonalArchive:(id)account {
    if(_archiveAccepting||![account isKindOfClass:[NSString class]]||!ValidDialog(account)||ValidGroup(account)||[account isEqual:DialogID]){
        [self setStatus:@"Connected — local history unavailable"];
        return;
    }
    _archiveAccepting=YES;
    NSUInteger generation=_archiveGeneration;
    NSString *owner=[account copy];
    NSString *dialog=_allowDirect?nil:DialogID;
    dispatch_async(_archiveQueue,^{
        @autoreleasepool {
            if(self->_archive)zfl_personal_archive_close(&self->_archive);
            self->_archive=ZFLPersonalOpen(owner);
            NSArray *recent=self->_archive?ZFLPersonalRecent(self->_archive,dialog):nil;
            if(!recent&&self->_archive)zfl_personal_archive_close(&self->_archive);
            dispatch_async(dispatch_get_main_queue(),^{
                if(self->_archiveGeneration!=generation)return;
                if(!recent){
                    self->_archiveAccepting=NO;
                    if(self->_connected)[self setStatus:@"Connected — local history unavailable; existing files preserved"];
                    return;
                }
                // Restore only the bounded initial window. Archived rows
                // pass through the same message/media presentation path.
                for(NSDictionary *event in [recent reverseObjectEnumerator]){
                    ZFLLiveMessage *old=[self find:EventKey(event)];
                    ZFLLiveMessage *m=[self record:event submitted:NO];
                    if(!old&&m.isOutgoing)m.delivery=@"Saved message · status unknown";
                }
                [self changed];
                if(self->_allowDirect)[self loadSavedDialogPage:nil generation:generation page:0];
            });
        }
    });
}
- (void)archiveMessage:(NSDictionary*)event {
    [self archiveMessage:event historical:NO];
}
- (void)archiveMessage:(NSDictionary*)event historical:(BOOL)historical {
    if(!_archiveAccepting||![event[@"archive_eligible"] isEqual:@YES])return;
    if(_archivePending>=32){
        [self setStatus:@"Connected — local history busy; a message was not saved"];
        return;
    }
    _archivePending++;
    NSUInteger generation=_archiveGeneration;
    NSMutableDictionary *copy=[event mutableCopy];
    [copy removeObjectForKey:@"sender_name"]; // Presentation metadata never enters the archive.
    dispatch_async(_archiveQueue,^{
        @autoreleasepool {
            uint8_t nonce[12]={0};
            NSData *body=[NSJSONSerialization dataWithJSONObject:copy options:0 error:nil];
            int32_t rc=-2;
            if(self->_archive&&body.length>0&&body.length<=32768&&ZFLSystemRandom(nonce,sizeof(nonce)))
                rc=zfl_personal_archive_append(self->_archive,body.bytes,(uint32_t)body.length,nonce);
            ZFLWipe(nonce,sizeof(nonce));
            dispatch_async(dispatch_get_main_queue(),^{
                if(self->_archiveGeneration!=generation)return;
                if(self->_archivePending)self->_archivePending--;
                if(historical){
                    if(rc==0){
                        self->_historyImported++;
                        ZFLLiveMessage *old=[self find:EventKey(copy)];
                        ZFLLiveMessage *m=[self record:copy submitted:NO];
                        if(!old&&m.isOutgoing)m.delivery=@"Saved message · status unknown";
                        // Only extend the currently exhausted saved window.
                        // A newer page is otherwise discovered through its
                        // normal cursor; no unbounded history cache.
                        if([self->_historyDialog isEqual:copy[@"dialog"]]&&self->_historyCursor&&
                            ![self->_historyCursor[@"more"] boolValue]&&self->_historyAnchor&&
                            [copy[@"timestamp"] longLongValue]<=[self->_historyAnchor[@"timestamp"] longLongValue]){
                            if(self->_olderRows.count<Limit){
                                ZFLLiveMessage *loaded=[self record:copy submitted:NO into:self->_olderRows];
                                if(loaded&&[copy[@"timestamp"] longLongValue]<[self->_historyAnchor[@"timestamp"] longLongValue])
                                    self->_historyAnchor=@{@"id":copy[@"id"],@"timestamp":copy[@"timestamp"],@"outgoing":copy[@"outgoing"]};
                            }else{
                                // Keep DB rows, but allow another local page
                                // after the window is closed/reopened.
                                self->_phoneHistoryNotice=@"Saved history window limit reached";
                            }
                        }
                        self->_historyUIChanged=YES;
                    }else if(rc<0){
                        self->_historyPartial=YES;self->_historyUIChanged=YES;
                    }
                }else if(rc<0&&self->_connected)[self setStatus:@"Connected — a message was not saved to local history"];
            });
        }
    });
}
- (void)start:(NSString*)phone direct:(BOOL)direct {
    [self start:phone direct:direct foregroundReconnect:NO];
}
- (void)start:(NSString*)phone direct:(BOOL)direct foregroundReconnect:(BOOL)reconnect {
    NSAssert([NSThread isMainThread],@"main thread");
    if(_engine||_lifecycle.running||!_session||!_lifecycle.active||
        [UIApplication sharedApplication].applicationState!=UIApplicationStateActive)return;
    if((phone.length>0)==self.hasSession) { [self setStatus:@"Session already exists or resume unavailable."]; return; }
    NSData *path=[_session dataUsingEncoding:NSUTF8StringEncoding];
    NSData *number=[phone dataUsingEncoding:NSUTF8StringEncoding];
    if(path.length>1024||number.length>15){[self setStatus:@"Invalid input"];return;}
    int32_t rc=zfl_live_open(path.bytes,(uint32_t)path.length,number.bytes,(uint32_t)number.length,direct?1:0,&_engine);
    if(rc!=0){zfl_lifecycle_disarm(&_lifecycle);[self setStatus:@"Could not open private session"];return;}
    // Pairing is never automatically resumed. Only an explicit resume of an existing session opts in.
    BOOL started=zfl_lifecycle_start(&_lifecycle,reconnect&&phone.length==0,direct);
    NSAssert(started,@"single main-thread engine owner");(void)started;
    _archiveGeneration++;[self finishAttachmentSelection];_archivePending=0;_historyImported=0;_historyPartial=NO;_historyUIChanged=NO;[self closePersonalArchive];
    _historyGeneration++;_historyCursor=nil;_historyAnchor=nil;[_olderRows removeAllObjects];_historyLoading=NO;_historyFailed=NO;
    _phoneHistoryDialog=nil;_phoneHistoryDeadline=nil;_phoneHistoryNotice=nil;
    _stopping=NO;_terminal=NO;_connected=NO;_code=nil;_codeExpiry=nil;
    _allowDirect=direct;_notificationDrain=NO;
    if(phone.length){[_notificationSeen removeAllObjects];[_unread removeAllObjects];[self updateNotificationBadge];}
    [_messages removeAllObjects];[_historyNames removeAllObjects];[_groupNames removeAllObjects];[_senderNames removeAllObjects];[_dialogSummaries removeAllObjects];[self changed];
    [_early removeAllObjects];
    [self setStatus:@"Connecting…"];
    _timer=[NSTimer timerWithTimeInterval:0.10 target:self selector:@selector(tick:) userInfo:nil repeats:YES];
    [[NSRunLoop mainRunLoop] addTimer:_timer forMode:NSRunLoopCommonModes];
}
- (void)requestEngineStop {
    if(!_engine||_stopping)return;
    _stopping=YES;_connected=NO;_code=nil;_codeExpiry=nil;
    [self finishAttachmentSelection];
    zfl_live_stop(_engine);
    [self setStatus:@"Disconnecting…"];
}
- (void)stop {
    _notificationDrain=NO;
    zfl_lifecycle_stop(&_lifecycle);
    [self requestEngineStop];
}
- (BOOL)uncertainLifecycleWork {
    if(_pending||_phoneHistoryDialog||_attachmentPicking||_mediaToken||_mediaConverting||_mediaPreview||_mediaPlayer)return YES;
    for(ZFLLiveMessage *m in _messages)
        if(m.localSubmitted&&DeliveryRank(m.delivery)<2)return YES;
    return NO;
}
- (void)tryForegroundResume {
    if(_engine||[UIApplication sharedApplication].applicationState!=UIApplicationStateActive)return;
    BOOL network=_lifecycle.network_pending;
    if(network&&_lifecycle.pending&&_lifecycle.clean){
        NSTimeInterval delay=_networkRetryAt-[NSProcessInfo processInfo].systemUptime;
        if(delay>0){
            NSUInteger generation=_archiveGeneration;
            __weak ZFLLiveBackend *weakBackend=self;
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(int64_t)(delay*NSEC_PER_SEC)),dispatch_get_main_queue(),^{
                ZFLLiveBackend *backend=weakBackend;
                if(backend&&backend->_archiveGeneration==generation&&backend->_lifecycle.network_pending)
                    [backend tryForegroundResume];
            });
            return;
        }
    }
    if(!zfl_lifecycle_take_resume(&_lifecycle,self.hasSession))return;
    if([self uncertainLifecycleWork]){zfl_lifecycle_disarm(&_lifecycle);return;}
    BOOL direct=_lifecycle.direct,used=_lifecycle.network_used;
    [self count:network?@"network_resume_attempts":@"foreground_resume_attempts"];
    [self start:nil direct:direct foregroundReconnect:YES];
    _lifecycle.network_used=used;
}
- (void)becameActive:(NSNotification*)n {
    zfl_lifecycle_foreground(&_lifecycle);
    _notificationDrain=NO;
    if(_visibleDialog)[self notificationVisible:_visibleDialog visible:YES];
    [self updateNotificationBadge];
    _diagnostics[@"active"]=@YES;_diagnostics[@"foreground_rss_bytes"]=ZFLDemoRSS();
    [self count:@"foreground_events"];
    [self tryForegroundResume];
}
- (void)background:(NSNotification*)n {
    _diagnostics[@"active"]=@NO;_diagnostics[@"background_rss_bytes"]=ZFLDemoRSS();
    [self count:@"background_events"];
    [PreviewCache() removeAllObjects];
    _notificationDrain=_connected&&!_stopping&&_lifecycle.authenticated;
    BOOL stop=zfl_lifecycle_background(&_lifecycle,self.hasSession,[self uncertainLifecycleWork]);
    if(!_engine)return;
    UIApplication *app=[UIApplication sharedApplication];
    if(_backgroundTask==UIBackgroundTaskInvalid)
        _backgroundTask=[app beginBackgroundTaskWithExpirationHandler:^{
            // Never reopen a session after the OS withdraws shutdown time.
            self->_notificationDrain=NO;
            zfl_lifecycle_disarm(&self->_lifecycle);
            if(self->_engine) zfl_live_stop(self->_engine);
            [self count:@"background_expirations"];
            [self endBackground];
        }];
    if(stop||!_stopping)[self requestEngineStop];
}
- (void)endBackground {
    if(_backgroundTask!=UIBackgroundTaskInvalid){
        UIBackgroundTaskIdentifier t=_backgroundTask;_backgroundTask=UIBackgroundTaskInvalid;
        [[UIApplication sharedApplication] endBackgroundTask:t];
    }
}
- (ZFLLiveMessage*)find:(NSArray*)key {
    for(ZFLLiveMessage *m in _messages)if([m.routeKey isEqual:key])return m;
    return nil;
}
// Adapted from ZapFast worker/early_events.rs: bounded waiting events,
// monotonic age, oldest-first eviction. No durable message archive yet.
- (void)pruneEarlyAt:(NSTimeInterval)now {
    for(NSArray *key in [_early.allKeys copy]){
        NSNumber *at=_early[key][@"at"];
        if(!at||now-at.doubleValue>=3600.0)[_early removeObjectForKey:key];
    }
}
- (void)rememberStatus:(NSString*)status key:(NSArray*)key {
    if(!key||!status.length)return;
    NSTimeInterval now=[NSProcessInfo processInfo].systemUptime;
    [self pruneEarlyAt:now];
    NSDictionary *old=_early[key];
    if(!old&&_early.count>=64){
        NSArray *oldest=nil;
        double first=now;
        for(NSArray *k in _early){
            double at=[_early[k][@"at"] doubleValue];
            if(!oldest||at<first){oldest=k;first=at;}
        }
        if(oldest)[_early removeObjectForKey:oldest];
    }
    _early[key]=@{@"status":MergeDelivery(old[@"status"],status),@"at":old[@"at"]?:@(now)};
}
- (NSString*)takeStatus:(NSArray*)key {
    [self pruneEarlyAt:[NSProcessInfo processInfo].systemUptime];
    NSString *status=_early[key][@"status"];
    [_early removeObjectForKey:key];return status;
}
- (void)clearLocalEarly {
    for(NSArray *key in [_early.allKeys copy])
        if([key[0] hasPrefix:@"local:"]) [_early removeObjectForKey:key];
}
- (void)applyStatus:(NSString*)status message:(ZFLLiveMessage*)m {
    if(!m.isOutgoing)return;
    NSString *merged=MergeDelivery(m.delivery,status);
    if(![merged isEqual:m.delivery]){m.delivery=merged;[self changed];}
}
- (void)recordStatus:(NSString*)status event:(NSDictionary*)event {
    NSArray *key=EventKey(event);
    if(!key||(![key[0] isEqual:DialogID]&&!_allowDirect))return;
    ZFLLiveMessage *m=[self find:key];
    if(m)[self applyStatus:status message:m];
    else [self rememberStatus:status key:key];
}
- (void)recordLocalAck:(NSString*)status dialog:(NSString*)dialog identifier:(id)identifier {
    if(!ValidDialog(dialog)||(![dialog isEqual:DialogID]&&!_allowDirect))return;
    NSArray *key=MessageKey(dialog,identifier);
    if(!key)return;
    ZFLLiveMessage *m=nil;
    if(ValidGroup(dialog)){
        // ACKs identify the local send, not a participant receipt.
        for(ZFLLiveMessage *candidate in _messages){
            if(candidate.localSubmitted&&[candidate.routeKey[0] isEqual:dialog]&&[candidate.routeKey[1] isEqual:identifier]){
                if(m)return; m=candidate;
            }
        }
    }else m=[self find:key];
    if(m.localSubmitted){[self applyStatus:status message:m];return;}
    // An ACK without a source cannot be attributed to a phone-synced row.
    // Wait only during an explicit outstanding local submission.
    if(_pending&&[_pendingDialog isEqual:dialog])[self rememberStatus:status key:MessageKey([@"local:" stringByAppendingString:dialog],identifier)];
}
- (ZFLLiveMessage*)record:(NSDictionary*)event submitted:(BOOL)submitted {
    return [self record:event submitted:submitted into:_messages];
}
// Display labels cannot establish identity or replace message contents.
static NSArray *ZFLNameKey(NSArray *routeKey){
    if(routeKey.count==3)return @[routeKey[0],routeKey[2]];
    if(routeKey.count==2&&! [routeKey[0] isEqual:DialogID])return @[routeKey[0]];
    return nil;
}
static BOOL ZFLValidSenderName(id name){
    if(![name isKindOfClass:[NSString class]]||[name lengthOfBytesUsingEncoding:NSUTF8StringEncoding]>128||
        ![[name stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]] length]||
        [name rangeOfCharacterFromSet:[NSCharacterSet controlCharacterSet]].location!=NSNotFound)return NO;
    for(NSUInteger i=0;i<[name length];i++){
        unichar c=[name characterAtIndex:i];
        if(c==0x061c||c==0x200e||c==0x200f||(c>=0x202a&&c<=0x202e)||(c>=0x2066&&c<=0x2069))return NO;
    }
    return YES;
}
- (void)applySenderName:(NSDictionary*)event message:(ZFLLiveMessage*)m {
    if(!_allowDirect||m.isOutgoing)return;
    NSArray *key=ZFLNameKey(m.routeKey);
    if(!key)return;
    id name=event[@"sender_name"],stamp=event[@"timestamp"];
    NSDictionary *old=_senderNames[key];
    if(ZFLValidSenderName(name)&&[stamp isKindOfClass:[NSNumber class]]&&
        [stamp doubleValue]>=1&&[stamp doubleValue]<=4102444800.0&&
        (!old||[stamp doubleValue]>[old[@"stamp"] doubleValue])){
        if(old||_senderNames.count<512){
            _senderNames[key]=@{@"name":[name copy],@"stamp":stamp};
            for(ZFLLiveMessage *candidate in _messages)
                if(!candidate.isOutgoing&&[ZFLNameKey(candidate.routeKey) isEqual:key])candidate.senderName=name;
            for(ZFLLiveMessage *candidate in _olderRows)
                if(!candidate.isOutgoing&&[ZFLNameKey(candidate.routeKey) isEqual:key])candidate.senderName=name;
        }
    }
    m.senderName=_senderNames[key][@"name"];
}
- (ZFLLiveMessage*)record:(NSDictionary*)event submitted:(BOOL)submitted into:(NSMutableArray<ZFLLiveMessage*>*)target {
    NSArray *key=EventKey(event);
    if(!key||![event[@"outgoing"] isKindOfClass:[NSNumber class]])return nil;
    BOOL outgoing=[event[@"outgoing"] boolValue];
    BOOL own=[key[0] isEqual:DialogID];
    if((own&&!outgoing)||(!own&&!_allowDirect)||(submitted&&!outgoing))return nil;
    NSString *identifier=key[1],*text=event[@"text"];
    if(![identifier isKindOfClass:[NSString class]]||identifier.length==0||identifier.length>256||
       ![text isKindOfClass:[NSString class]]||[text lengthOfBytesUsingEncoding:NSUTF8StringEncoding]>4096)return nil;
    NSDictionary *media=[event[@"media"] isKindOfClass:[NSDictionary class]]?event[@"media"]:nil;
    NSData *thumb=nil,*wave=nil;
    if(media) {
        NSDictionary *labels=@{@"photo":@"Photo",@"video":@"Video",@"voice":@"Voice message",
            @"audio":@"Audio",@"sticker":@"Sticker",@"document":@"Document"};
        NSString *label=[media[@"type"] isKindOfClass:[NSString class]]?labels[media[@"type"]]:nil;
        if(!label)return nil;
        NSMutableString *description=[label mutableCopy];
        NSNumber *duration=[media[@"duration"] isKindOfClass:[NSNumber class]]?media[@"duration"]:nil;
        if(duration&&duration.doubleValue>=0&&duration.doubleValue<=86400) {
            unsigned sec=duration.unsignedIntValue;
            [description appendFormat:@" · %u:%02u",sec/60,sec%60];
        }
        for(NSString *key in @[@"filename",@"caption"]) {
            NSString *v=[media[key] isKindOfClass:[NSString class]]?media[key]:nil;
            if(v.length && [v lengthOfBytesUsingEncoding:NSUTF8StringEncoding]<=512)[description appendFormat:@"\n%@",v];
        }
        thumb=DecodeBounded(media[@"thumb"],12*1024);wave=DecodeBounded(media[@"waveform"],256);
        text=description;
    }
    ZFLLiveMessage *m=nil;
    for(ZFLLiveMessage *candidate in target)if([candidate.routeKey isEqual:key]){m=candidate;break;}
    if(m&&m.isOutgoing!=outgoing)return nil;
    if(!m){
        NSNumber *stamp=[event[@"timestamp"] isKindOfClass:[NSNumber class]]?event[@"timestamp"]:nil;
        NSDate *date=stamp&&stamp.doubleValue>0&&stamp.doubleValue<4102444800.0?
            [NSDate dateWithTimeIntervalSince1970:stamp.doubleValue]:[NSDate date];
        NSString *participant=key.count==3?key[2]:nil;
        NSString *modelID=participant?[NSString stringWithFormat:@"%lu:%@%@",(unsigned long)participant.length,participant,identifier]:identifier;
        m=[[ZFLLiveMessage alloc]initWithIdentifier:modelID dialogIdentifier:key[0] text:text date:date outgoing:outgoing];
        m.participant=participant;m.routeKey=key;m.thumbnail=thumb;m.waveform=wave;
        if([media[@"download"] isKindOfClass:[NSDictionary class]]){m.mediaReference=media[@"download"];m.mediaKind=media[@"type"];m.mediaAnimated=[media[@"animated"] boolValue];}
        m.delivery=submitted?@"Submitted — awaiting server":(outgoing?(target==_messages?@"Synced from phone":@"Saved message · status unknown"):nil);
        [target addObject:m];
        [target sortUsingComparator:^NSComparisonResult(ZFLLiveMessage *a,ZFLLiveMessage *b){NSComparisonResult order=[a.date compare:b.date];return order==NSOrderedSame?[a.identifier compare:b.identifier]:order;}];
        if(target==_messages&&target.count>Limit)[target removeObjectAtIndex:0];
    }else if(submitted && [m.delivery isEqual:@"Synced from phone"])m.delivery=@"Submitted — awaiting server";
    [self applySenderName:event message:m];
    if(target!=_messages)return m;
    [self mergeDialogSummary:@{@"dialog":key[0],@"id":identifier,@"timestamp":@([m.date timeIntervalSince1970]),@"text":m.text?:@""}];
    NSString *early=[self takeStatus:key];
    if(m.isOutgoing&&early)m.delivery=MergeDelivery(m.delivery,early);
    if(submitted&&m.isOutgoing){
        m.localSubmitted=YES;
        NSString *local=[self takeStatus:MessageKey([@"local:" stringByAppendingString:key[0]],identifier)];
        if(local)m.delivery=MergeDelivery(m.delivery,local);
    }
    return m;
}
// Exercise the actual in-memory store without opening an engine or touching
// any account data. All identifiers and content here are synthetic.
- (BOOL)offlineRoutingStoreContract {
    BOOL saved=_allowDirect;
    NSString *a=@"15550000001@s.whatsapp.net",*b=@"15550000002@s.whatsapp.net";
    NSDictionary *incoming=@{@"dialog":a,@"id":@"fixture", @"outgoing":@NO,@"text":@"A"};
    NSDictionary *synced=@{@"dialog":b,@"id":@"fixture", @"outgoing":@YES,@"text":@"B"};
    _allowDirect=NO;
    BOOL ok=[self record:incoming submitted:NO]==nil;
    _allowDirect=YES;
    ZFLLiveMessage *ma=[self record:incoming submitted:NO];
    ZFLLiveMessage *mb=[self record:synced submitted:NO];
    ok=ok&&ma&&mb&&ma!=mb&&ma.delivery==nil&&[mb.delivery isEqual:@"Synced from phone"]&&
        [self record:incoming submitted:NO]==ma&&_messages.count==2&&
        [self record:incoming submitted:YES]==nil&&
        [self record:@{@"dialog":@"self",@"id":@"invalid",@"outgoing":@NO,@"text":@"X"} submitted:NO]==nil;
    [self recordStatus:@"Read event" event:incoming];
    ok=ok&&ma.delivery==nil;
    [self recordStatus:@"Delivered" event:synced];
    [self recordStatus:@"Played event" event:synced];
    [self recordStatus:@"Read event" event:synced];
    ok=ok&&[mb.delivery isEqual:@"Played event"];
    NSDictionary *late=@{@"dialog":b,@"id":@"late",@"outgoing":@YES,@"text":@"Late"};
    [self recordStatus:@"Read event" event:late];
    ZFLLiveMessage *ml=[self record:late submitted:NO];
    ok=ok&&[ml.delivery isEqual:@"Read event"];
    NSDictionary *echo=@{@"dialog":@"self",@"id":@"echo",@"outgoing":@YES,@"text":@"Echo"};
    ZFLLiveMessage *me=[self record:echo submitted:NO];
    [self recordLocalAck:@"Server accepted" dialog:DialogID identifier:@"echo"];
    ok=ok&&[me.delivery isEqual:@"Synced from phone"];
    _pending=[^(NGMessage *unused){} copy];_pendingDialog=DialogID;
    [self recordLocalAck:@"Server accepted" dialog:DialogID identifier:@"echo"];
    ok=ok&&[me.delivery isEqual:@"Synced from phone"];
    [self record:echo submitted:YES];_pending=nil;_pendingDialog=nil;[self clearLocalEarly];
    ok=ok&&me.localSubmitted&&[me.delivery isEqual:@"Server accepted"];
    NSArray *stale=MessageKey(a,@"stale");
    [self rememberStatus:@"Delivered" key:stale];
    [self pruneEarlyAt:[NSProcessInfo processInfo].systemUptime+3601];
    ok=ok&&_early[stale]==nil;
    for(NSUInteger i=0;i<80;i++)
        [self rememberStatus:@"Delivered" key:MessageKey(a,[NSString stringWithFormat:@"cap-%lu",(unsigned long)i])];
    ok=ok&&_early.count==64&&_early[MessageKey(a,@"cap-79")]!=nil;
    __block NSUInteger ac=0,bc=0,dc=0;
    [self fetchMessagesForDialogIdentifier:a completion:^(NSArray<NGMessage *> *rows){ac=rows.count;}];
    [self fetchMessagesForDialogIdentifier:b completion:^(NSArray<NGMessage *> *rows){bc=rows.count;}];
    [self fetchDialogsWithCompletion:^(NSArray<NGDialog *> *rows){dc=rows.count;}];
    ok=ok&&ac==1&&bc==2&&dc==3;
    _pending=[^(NGMessage *unused){} copy];_pendingDialog=b;
    [self recordLocalAck:@"Server accepted" dialog:a identifier:@"peer-send"];
    [self recordLocalAck:@"Server accepted" dialog:b identifier:@"peer-send"];
    NSDictionary *peer=@{@"dialog":b,@"id":@"peer-send",@"outgoing":@YES,@"text":@"Peer"};
    ZFLLiveMessage *pm=[self record:peer submitted:YES];
    ok=ok&&pm.localSubmitted&&[pm.delivery isEqual:@"Server accepted"]&&_early[MessageKey([@"local:" stringByAppendingString:a],@"peer-send")]==nil;
    [_messages removeObject:pm];_pending=nil;_pendingDialog=nil;[self clearLocalEarly];
    NSString *unseen=@"15550000003@s.whatsapp.net";
    ok=ok&&[self offlineHistoryBridgeContract];
    ok=ok&&[[self dialogFor:a].title isEqual:@"Fixture A"]&&[self dialogFor:unseen]==nil;
    ok=ok&&![self mergeHistoryNames:@[@{@"dialog":b,@"name":@"Fixture B"},
        @{@"dialog":a,@"name":@"Conflicting"}]]&&_historyNames[b]==nil;
    ok=ok&&[self mergeHistoryNames:@[@{@"dialog":a,@"name":[NSNull null]}]]&&
        [[self dialogFor:a].title isEqual:@"Fixture A"]&&_messages.count==4;
    NSString *g=@"12345-67890@g.us";
    NSDictionary *ga=@{@"dialog":g,@"id":@"same",@"participant":@"123@lid",@"outgoing":@NO,@"text":@"Group A"};
    NSDictionary *gb=@{@"dialog":g,@"id":@"same",@"participant":@"124@lid",@"outgoing":@NO,@"text":@"Group B"};
    ZFLLiveMessage *gma=[self record:ga submitted:NO],*gmb=[self record:gb submitted:NO];
    __block NSUInteger gc=0;
    [self fetchMessagesForDialogIdentifier:g completion:^(NSArray<NGMessage *> *rows){gc=rows.count;}];
    ok=ok&&gma&&gmb&&gma!=gmb&&![gma.identifier isEqual:gmb.identifier]&&gc==2&&
        [self record:ga submitted:NO]==gma&&[ZFLDisplayText(gma) hasPrefix:@"Participant 123@lid\n"]&&
        ![self canSendTo:g]&&![self canRequestPhoneHistory:g]&&
        [[self dialogFor:g].title isEqual:@"Group 12345-67890"];
    _pending=[^(NGMessage *unused){} copy];_pendingDialog=g;
    [self recordLocalAck:@"Server accepted" dialog:g identifier:@"group-send"];
    NSDictionary *gs=@{@"dialog":g,@"id":@"group-send",@"participant":@"125@lid",@"outgoing":@YES,@"text":@"Group send"};
    ZFLLiveMessage *gsm=[self record:gs submitted:YES];
    ok=ok&&gsm.localSubmitted&&[gsm.delivery isEqual:@"Server accepted"]&&gma.delivery==nil&&gmb.delivery==nil;
    [self recordLocalAck:@"Server accepted" dialog:g identifier:@"same"];
    ok=ok&&gma.delivery==nil&&gmb.delivery==nil;
    _pending=nil;_pendingDialog=nil;[self clearLocalEarly];
    ok=ok&&[self mergeGroupNames:@[@{@"dialog":g,@"name":@"Fixture group"},@{@"dialog":@"999@g.us",@"name":@"Unseen group"}]]&&
        [[self dialogFor:g].title isEqual:@"Fixture group"]&&[self dialogFor:@"999@g.us"]==nil;
    ok=ok&&![self mergeGroupNames:@[@{@"dialog":g,@"name":@"Changed"},@{@"dialog":a,@"name":@"Invalid"}]]&&
        [[self dialogFor:g].title isEqual:@"Fixture group"];
    ok=ok&&[self mergeGroupNames:@[@{@"dialog":g,@"name":@"Renamed group"}]]&&
        [[self dialogFor:g].title isEqual:@"Renamed group"];
    NSMutableDictionary *named=[ga mutableCopy];named[@"sender_name"]=@"Fixture Ana";named[@"timestamp"]=@100;
    [self record:named submitted:NO];
    ok=ok&&[gma.senderName isEqual:@"Fixture Ana"]&&gmb.senderName==nil&&
        [ZFLDisplayText(gma) hasPrefix:@"Fixture Ana · "];
    named[@"sender_name"]=@"Older";named[@"timestamp"]=@99;[self record:named submitted:NO];
    ok=ok&&[gma.senderName isEqual:@"Fixture Ana"];
    named[@"sender_name"]=@"New";named[@"timestamp"]=@101;[self record:named submitted:NO];
    ok=ok&&[gma.senderName isEqual:@"New"]&&!ZFLValidSenderName(@"Bad\nname")&&
        !ZFLValidSenderName([@"x" stringByPaddingToLength:129 withString:@"x" startingAtIndex:0]);
    [_historyNames removeAllObjects];[_groupNames removeAllObjects];[_senderNames removeAllObjects];[_dialogSummaries removeAllObjects];
    [_messages removeAllObjects];[_early removeAllObjects];_allowDirect=saved;
    return ok;
}
- (void)event:(NSDictionary*)event {
    NSString *kind=event[@"kind"];
    if([kind isEqual:@"code"]){
        if(!_stopping && [event[@"code"] isKindOfClass:[NSString class]]){
            _code=[event[@"code"] copy];
            _codeExpiry=[NSDate dateWithTimeIntervalSinceNow:MIN(240,MAX(0,[event[@"ttl"] doubleValue]))];
            [self setStatus:@"Enter code in WhatsApp on your phone"];
        }
    }else if([kind isEqual:@"connected"]){
        if(!_stopping){zfl_lifecycle_connected(&_lifecycle);_connected=YES;_code=nil;_codeExpiry=nil;[self count:@"connected"];[self setStatus:_allowDirect?@"Connected — chats and groups":@"Connected — self-chat only"];[self openPersonalArchive:event[@"archive_account"]];[self changed];}
    }else if([kind isEqual:@"group_names"]){
        if(_connected&&!_stopping&&[self mergeGroupNames:event[@"rows"]])[self changed];
    }else if([kind isEqual:@"message"]){
        BOOL duplicate=[self find:EventKey(event)]!=nil;
        ZFLLiveMessage *message=[self record:event submitted:NO];
        if(message){[self observeIncomingNotification:event message:message duplicate:duplicate];[self archiveMessage:event];[self count:event[@"media"]?@"inbound_media":@"inbound_text"];[self changed];}
    }else if([kind isEqual:@"submitted"]){
        ZFLLiveMessage *m=(_pending&&[_pendingDialog isEqual:event[@"dialog"]])?[self record:event submitted:YES]:nil;
        if(m){[self archiveMessage:event];[self count:@"submitted"];}
        NGMessageCompletion completion=_pending;_pending=nil;_pendingDialog=nil;[self clearLocalEarly];
        if(completion)completion(m);
        [self changed];
    }else if([kind isEqual:@"ack"]){
        if(SelfEventKey(event)&&[event[@"accepted"] isKindOfClass:[NSNumber class]]){
            [self count:[event[@"accepted"] boolValue]?@"server_ack":@"server_nack"];
            [self recordStatus:[event[@"accepted"] boolValue]?@"Server accepted":@"Server rejected" event:event];
        }
    }else if([kind isEqual:@"local_ack"]){
        if(ValidDialog(event[@"dialog"])&&MessageKey(event[@"dialog"],event[@"id"])&&([event[@"dialog"] isEqual:DialogID]||_allowDirect)&&[event[@"accepted"] isKindOfClass:[NSNumber class]]){
            [self count:[event[@"accepted"] boolValue]?@"server_ack":@"server_nack"];
            [self recordLocalAck:[event[@"accepted"] boolValue]?@"Server accepted":@"Server rejected" dialog:event[@"dialog"] identifier:event[@"id"]];
        }
    }else if([kind isEqual:@"receipt"]){
        [self count:@"receipt_events"];
        NSDictionary *labels=@{@"delivered":@"Delivered",@"read event":@"Read event",
            @"played event":@"Played event",@"own delivery event":@"Own delivery event",
            @"own read event":@"Own read event",@"own played event":@"Own played event"};
        NSString *s=[event[@"status"] isKindOfClass:[NSString class]]?labels[event[@"status"]]:nil;
        BOOL own=[event[@"dialog"] isEqual:DialogID];
        if(s&&own==[s hasPrefix:@"Own "])[self recordStatus:s event:event];
    }else if([kind isEqual:@"send_refused"]){
        NGMessageCompletion completion=_pending;_pending=nil;_pendingDialog=nil;[self clearLocalEarly];
        if(completion)completion(nil);
        if([event[@"reason"] isEqual:@"media_upload"]||[event[@"reason"] isEqual:@"media_busy"]){[self setStatus:@"Attachment upload unavailable — not submitted"];[self changed];return;}
        [self setStatus:[event[@"reason"] isEqual:@"group_policy"]?@"Send refused — group membership or settings unsupported":([event[@"reason"] isEqual:@"route_or_timer"]?@"Send refused — conversation or timer unsupported":@"Send refused before transmission — correlation capacity")];
    }else if([kind isEqual:@"send_uncertain"]){
        zfl_lifecycle_disarm(&_lifecycle);
        [self count:@"uncertain_send"];
        NGMessageCompletion completion=_pending;_pending=nil;_pendingDialog=nil;[self clearLocalEarly];if(completion)completion(nil);
        [self setStatus:@"Send outcome uncertain — no automatic retry"];
    }else if([kind isEqual:@"timer_observed"]||[kind isEqual:@"timer_unknown"]||[kind isEqual:@"timer_conflict"]){
        // Aggregate only: no conversation identifiers, timer values or timestamps in diagnostics.
        [self count:kind];
    }else if([kind isEqual:@"media_result"]){
        [self mediaResult:event];
    }else if([kind isEqual:@"history_phone_result"]||[kind isEqual:@"history_phone_refused"]||[kind isEqual:@"history_phone_uncertain"]){
        if(_phoneHistoryDialog&&[_phoneHistoryDialog isEqual:event[@"dialog"]]){
            if([kind isEqual:@"history_phone_uncertain"]){
                _phoneHistoryNotice=@"Request not confirmed; waiting for phone";
            }else{
                _phoneHistoryNotice=[kind isEqual:@"history_phone_refused"]?@"Phone request refused":
                    ([event[@"answered"] boolValue]?@"Phone replied · history may be partial":@"No phone response · tap From phone to retry");
                _phoneHistoryDialog=nil;_phoneHistoryDeadline=nil;
            }
            [self changed];
        }
    }else if([kind isEqual:@"disconnected"]){
        _notificationDrain=NO;
        // A transport-close callback during our own background shutdown is
        // expected; a spontaneous disconnect still requires manual recovery.
        if(!_stopping){
            BOOL eligible=zfl_lifecycle_network_lost(&_lifecycle,[event[@"retryable"] isEqual:@YES],
                self.hasSession,[self uncertainLifecycleWork]);
            if(eligible){
                _networkRetryAt=[NSProcessInfo processInfo].systemUptime+2.0;
                [self count:@"network_recovery_candidates"];
            }
            [self requestEngineStop];
        }
        _connected=NO;_stopping=YES;_code=nil;
        [self setStatus:_lifecycle.network_pending?@"Connection lost — checking safe recovery":@"Connection lost — resume manually"];
    }else if([kind isEqual:@"error"]){
        _notificationDrain=NO;
        zfl_lifecycle_stop(&_lifecycle);
        [self count:@"errors"];
        _connected=NO;_code=nil;_terminal=YES;
        [self setStatus:@"Connection failed or unlinked — inspect linked devices"];
    }else if([kind isEqual:@"stopped"]){
        _notificationDrain=NO;
        BOOL recovered=_lifecycle.network_pending&&[event[@"transport_recovery"] isEqual:@YES];
        // A transport recovery requires its own final supervisor verdict,
        // not an ordinary shutdown report that lacks the cause.
        zfl_lifecycle_terminal(&_lifecycle,_lifecycle.network_pending?recovered:[event[@"clean"] isEqual:@YES]);
        if(recovered)[self count:@"transport_cleanup_confirmed"];
        if([event[@"clean"] boolValue])[self count:@"clean_shutdown"];
        _connected=NO;_code=nil;_terminal=YES;
        [self setStatus:recovered?@"Transport closed — recovering…":([event[@"clean"] boolValue]?@"Disconnected — connect manually":@"Shutdown uncertain — inspect linked devices")];
    }
}
- (void)tick:(NSTimer*)timer {
    if(timer!=_timer||!_engine)return;
    if(_codeExpiry && [_codeExpiry timeIntervalSinceNow]<=0){_code=nil;_codeExpiry=nil;[self setStatus:@"Pairing code expired"]; }
    uint8_t buffer[32768];
    for(unsigned i=0;i<8;i++){
        uint32_t n=0;int32_t rc=zfl_live_poll(_engine,buffer,sizeof(buffer),&n);
        if(rc==1)break;
        if(rc!=0||n>sizeof(buffer)){[self stop];break;}
        id event=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buffer length:n] options:0 error:nil];
        if(![event isKindOfClass:[NSDictionary class]]){[self stop];break;}
        [self event:event];
    }
    // Dedicated history lane, only when authorized and storage has space.
    // Live sends/receipts above always take priority over bulk history.
    if(_connected&&_allowDirect&&_archiveAccepting&&!_stopping){
        for(unsigned i=0;i<4&&_archivePending<16;i++){
            uint32_t n=0;
            int32_t status=zfl_live_poll_history(_engine,buffer,sizeof(buffer),&n);
            if(status==1)break;
            if(status!=0||n==0||n>sizeof(buffer)){_historyPartial=YES;_historyUIChanged=YES;break;}
            id event=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buffer length:n] options:0 error:nil];
            if(![event isKindOfClass:[NSDictionary class]]||[event[@"kind"] isEqual:@"history_partial"]){
                _historyPartial=YES;_historyUIChanged=YES;continue;
            }
            if(![event[@"kind"] isEqual:@"message"]||![event[@"archive_eligible"] isEqual:@YES]){
                _historyPartial=YES;_historyUIChanged=YES;continue;
            }
            [self archiveMessage:event historical:YES];
        }
    }
    if(_phoneHistoryDeadline&&[_phoneHistoryDeadline timeIntervalSinceNow]<=0){
        _phoneHistoryDialog=nil;_phoneHistoryDeadline=nil;
        _phoneHistoryNotice=@"Phone request timed out · no automatic retry";_historyUIChanged=YES;
    }
    if(_historyUIChanged){
        _historyUIChanged=NO;
        if(_connected)[self setStatus:[NSString stringWithFormat:@"Connected · %lu history messages saved%@",
            (unsigned long)_historyImported,_historyPartial?@" · partial":@""]];
        [self changed];
    }
    int32_t rc=zfl_live_destroy(&_engine);
    if(rc==2)return;
    if(_engine)return;
    if([self uncertainLifecycleWork])zfl_lifecycle_disarm(&_lifecycle);
    zfl_lifecycle_destroyed(&_lifecycle,rc==0);
    if(_attachmentPicking)[self finishAttachmentSelection];
    [self closePersonalArchive];
    _archiveGeneration++;_archivePending=0;_historyGeneration++;_historyLoading=NO;
    if(!_mediaPreview&&!_mediaConverting&&!_mediaPlayer)[self clearMedia];
    _phoneHistoryDialog=nil;_phoneHistoryDeadline=nil;_phoneHistoryNotice=nil;
    [_timer invalidate];_timer=nil;_connected=NO;_code=nil;_codeExpiry=nil;_stopping=NO;
    NGMessageCompletion completion=_pending;_pending=nil;_pendingDialog=nil;[self clearLocalEarly];if(completion)completion(nil);
    if(!_terminal||rc!=0)[self setStatus:@"Engine stopped — outcome uncertain"];
    _diagnostics[@"stopped_rss_bytes"]=ZFLDemoRSS();[self count:@"engine_teardowns"];
    [self endBackground];[self changed];
    // Ensure account UI observes the handle becoming available.
    [self setStatus:_status];
    [self tryForegroundResume];
}
// Offline-only adapter for bounded history metadata. A name snapshot may
// enrich an existing live dialog but must not create one, modify its messages,
// or overwrite an already accepted name without a versioned update protocol.
// The current boundary is exercised with synthetic data only. Do not
// dispatch this event from a live session until account privacy, snapshot
// freshness and cross-chunk reconciliation are qualified.
- (BOOL)mergeHistoryEnvelope:(id)envelope {
    if(![envelope isKindOfClass:[NSDictionary class]]||[envelope count]!=3||
       ![envelope[@"kind"] isEqual:@"history_names"]||
       ![envelope[@"schema"] isKindOfClass:[NSNumber class]]||
       CFGetTypeID((__bridge CFTypeRef)envelope[@"schema"])==CFBooleanGetTypeID()||
       ![envelope[@"schema"] isEqual:@1])return NO;
    NSArray *rows=envelope[@"rows"];
    if(![rows isKindOfClass:[NSArray class]]||rows.count>64)return NO;
    for(id row in rows){
        if(![row isKindOfClass:[NSDictionary class]]||[row count]!=2||
            !row[@"dialog"]||!row[@"name"])return NO;
    }
    return [self mergeHistoryNames:rows];
}
- (BOOL)offlineHistoryBridgeContract {
    uint8_t sentinel=0x5a;
    uint32_t n=0;
    if(zfl_history_fixture(&sentinel,1,&n)!=2||sentinel!=0x5a||n<=1||n>32768)return NO;
    NSMutableData *data=[NSMutableData dataWithLength:n];
    uint32_t written=0;
    if(zfl_history_fixture(data.mutableBytes,n,&written)!=0||written!=n)return NO;
    id envelope=[NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
    if(![envelope isKindOfClass:[NSDictionary class]])return NO;
    NSArray *rows=envelope[@"rows"];
    if(![rows isKindOfClass:[NSArray class]]||rows.count!=3)return NO;
    NSMutableSet *ids=[NSMutableSet set];
    for(id row in rows){
        if(![row isKindOfClass:[NSDictionary class]]||![row[@"dialog"] isKindOfClass:[NSString class]])return NO;
        [ids addObject:row[@"dialog"]];
    }
    if(![ids isEqual:[NSSet setWithArray:@[@"15550000001@s.whatsapp.net",
        @"15550000002@s.whatsapp.net",@"15550000003@s.whatsapp.net"]]])return NO;
    if([self mergeHistoryEnvelope:@{@"kind":@"history_names",@"schema":@2,@"rows":rows}]||
       [self mergeHistoryEnvelope:@{@"kind":@"history_names",@"schema":@YES,@"rows":rows}]||
       [self mergeHistoryEnvelope:@{@"kind":@"history_names",@"schema":@1,@"rows":@[
           @{@"dialog":@"15550000001@s.whatsapp.net",@"name":@"Fixture A",@"timer":@0}]}])return NO;
    return [self mergeHistoryEnvelope:envelope]&&_historyNames[@"15550000002@s.whatsapp.net"]==nil;
}
- (BOOL)mergeHistoryNames:(NSArray*)rows {
    if(!_allowDirect||![rows isKindOfClass:[NSArray class]]||rows.count>64)return NO;
    NSMutableDictionary *next=[_historyNames mutableCopy];
    for(id item in rows){
        if(![item isKindOfClass:[NSDictionary class]])return NO;
        NSString *dialog=item[@"dialog"];
        id name=item[@"name"];
        if(!ValidDialog(dialog)||[dialog isEqual:DialogID])return NO;
        if(!name||name==[NSNull null])continue;
        if(![name isKindOfClass:[NSString class]]||
           [name lengthOfBytesUsingEncoding:NSUTF8StringEncoding]>256||
           ![[name stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]] length]||
           [name rangeOfCharacterFromSet:[NSCharacterSet controlCharacterSet]].location!=NSNotFound)return NO;
        NSString *old=next[dialog];
        if(old&&![old isEqual:name])return NO;
        next[dialog]=[name copy];
        if(next.count>64)return NO;
    }
    _historyNames=next;
    [self changed];return YES;
}
// Authenticated session-only labels. Metadata alone does not create chats.
- (BOOL)mergeGroupNames:(id)rows {
    if(!_allowDirect||![rows isKindOfClass:[NSArray class]]||[rows count]>32)return NO;
    NSMutableDictionary *next=[_groupNames mutableCopy];
    NSMutableSet *seen=[NSMutableSet set];
    for(id row in rows){
        if(![row isKindOfClass:[NSDictionary class]]||[row count]!=2)return NO;
        NSString *route=row[@"dialog"],*name=row[@"name"];
        if(!ValidGroup(route)||![name isKindOfClass:[NSString class]]||
            [name lengthOfBytesUsingEncoding:NSUTF8StringEncoding]>256||
            ![[name stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]] length]||
            [name rangeOfCharacterFromSet:[NSCharacterSet controlCharacterSet]].location!=NSNotFound||
            [seen containsObject:route])return NO;
        [seen addObject:route];next[route]=[name copy];
        if(next.count>512)return NO;
    }
    _groupNames=next;return YES;
}
- (NGDialog*)dialogFor:(NSString*)identifier {
    if(!ValidDialog(identifier))return nil;
    ZFLLiveMessage *last=nil;
    for(ZFLLiveMessage *m in [_messages reverseObjectEnumerator])
        if([m.routeKey[0] isEqual:identifier]){last=m;break;}
    BOOL own=[identifier isEqual:DialogID];
    NSDictionary *summary=_dialogSummaries[identifier];
    if(!own&&(!_allowDirect||(!last&&!summary)))return nil;
    BOOL summaryNewer=summary&&(!last||[summary[@"timestamp"] doubleValue]>=[last.date timeIntervalSince1970]);
    NSString *routeName=[[identifier componentsSeparatedByString:@"@"] firstObject];
    NSString *push=_senderNames[@[identifier]][@"name"];
    NSString *fallback=[(ValidGroup(identifier)?@"Group ":@"+" ) stringByAppendingString:routeName];
    NSString *name=own?@"Message yourself":(_groupNames[identifier]?:_historyNames[identifier]?:(push?[NSString stringWithFormat:@"%@ · %@",push,fallback]:fallback));
    return [[NGDialog alloc]initWithIdentifier:identifier title:name avatarLetters:own?@"ME":@"WA" accentColorHex:@"128C7E"
        lastMessageText:summaryNewer?summary[@"text"]:(last?last.text:@"Self-chat · connect in Account") lastMessageDate:summaryNewer?[NSDate dateWithTimeIntervalSince1970:[summary[@"timestamp"] doubleValue]]:(last?last.date:[NSDate dateWithTimeIntervalSince1970:0]) unreadCount:[_unread[identifier] unsignedIntegerValue]];
}
- (void)fetchDialogsWithCompletion:(NGDialogsCompletion)completion {
    NSMutableArray *dialogs=[NSMutableArray array];
    NSMutableSet *seen=[NSMutableSet set];
    for(ZFLLiveMessage *m in [_messages reverseObjectEnumerator]){
        NSString *identifier=m.routeKey[0];
        if(!identifier||[seen containsObject:identifier])continue;
        [seen addObject:identifier];
        NGDialog *dialog=[self dialogFor:identifier];if(dialog)[dialogs addObject:dialog];
    }
    for(NSString *identifier in _dialogSummaries){
        if([seen containsObject:identifier]||[identifier isEqual:DialogID])continue;
        NGDialog *dialog=[self dialogFor:identifier];if(dialog)[dialogs addObject:dialog];
    }
    if(![seen containsObject:DialogID])[dialogs addObject:[self dialogFor:DialogID]];
    [dialogs sortUsingComparator:^NSComparisonResult(NGDialog *a,NGDialog *b){
        NSComparisonResult order=[b.lastMessageDate compare:a.lastMessageDate];
        return order==NSOrderedSame?[a.identifier compare:b.identifier]:order;
    }];
    completion([dialogs copy]);
}
- (void)fetchDialogWithIdentifier:(NSString*)identifier completion:(NGDialogCompletion)completion {
    completion([self dialogFor:identifier]);
}
- (void)fetchMessagesForDialogIdentifier:(NSString*)identifier completion:(NGMessagesCompletion)completion {
    NSMutableDictionary *byKey=[NSMutableDictionary dictionary];
    if([_historyDialog isEqual:identifier]){
        for(ZFLLiveMessage *m in _olderRows)if(m.routeKey)byKey[m.routeKey]=m;
    }
    for(ZFLLiveMessage *m in _messages)if([m.routeKey[0] isEqual:identifier])byKey[m.routeKey]=m;
    NSArray *rows=[[byKey allValues] sortedArrayUsingComparator:^NSComparisonResult(ZFLLiveMessage *a,ZFLLiveMessage *b){
        NSComparisonResult order=[a.date compare:b.date];
        return order==NSOrderedSame?[a.identifier compare:b.identifier]:order;
    }];
    completion(rows);
}
- (void)openHistory:(NSString*)dialog {
    if(!ValidDialog(dialog)||(![dialog isEqual:DialogID]&&!_allowDirect))return;
    if(![_historyDialog isEqual:dialog]){
        _historyGeneration++;_historyDialog=[dialog copy];_olderRows=[NSMutableArray array];
        _historyCursor=nil;_historyAnchor=nil;_phoneHistoryNotice=nil;_historyLoading=NO;_historyFailed=NO;
    }
    if(!_historyCursor&&!_historyFailed&&[self canLoadHistory:dialog])[self olderHistory:dialog];
}
- (void)closeHistory:(NSString*)dialog {
    if(![_historyDialog isEqual:dialog])return;
    _historyGeneration++;_historyDialog=nil;_olderRows=nil;_historyCursor=nil;_historyAnchor=nil;_phoneHistoryNotice=nil;
    _historyLoading=NO;_historyFailed=NO;
}
- (BOOL)canLoadHistory:(NSString*)dialog {
    return _archiveAccepting&&[_historyDialog isEqual:dialog]&&!_historyLoading&&
        (!_historyCursor||[_historyCursor[@"more"] boolValue])&&_olderRows.count+8<=Limit;
}
- (BOOL)canRequestPhoneHistory:(NSString*)dialog {
    return !ValidGroup(dialog)&&_connected&&_allowDirect&&_engine&&!_stopping&&_archiveAccepting&&
        [_historyDialog isEqual:dialog]&&!_historyLoading&&!_phoneHistoryDialog&&
        _historyCursor&&![_historyCursor[@"more"] boolValue]&&_historyAnchor&&_olderRows.count+8<=Limit;
}
- (void)requestPhoneHistory:(NSString*)dialog {
    if(![self canRequestPhoneHistory:dialog])return;
    NSData *route=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    NSData *identifier=[_historyAnchor[@"id"] dataUsingEncoding:NSUTF8StringEncoding];
    if(route.length==0||route.length>256||identifier.length==0||identifier.length>256)return;
    int32_t rc=zfl_live_request_older(_engine,route.bytes,(uint32_t)route.length,identifier.bytes,
        (uint32_t)identifier.length,[_historyAnchor[@"outgoing"] boolValue]?1:0,[_historyAnchor[@"timestamp"] longLongValue]);
    if(rc==0){
        _phoneHistoryDialog=[dialog copy];_phoneHistoryDeadline=[NSDate dateWithTimeIntervalSinceNow:65];
        _phoneHistoryNotice=@"Waiting for older messages from phone…";
    }else _phoneHistoryNotice=@"Phone request not queued · try again";
    [self changed];
}
- (NSString*)historyStatus:(NSString*)dialog {
    if(![_historyDialog isEqual:dialog])return @"";
    if(_historyLoading)return @"Loading older messages…";
    if(_historyFailed)return @"Load failed — tap Older";
    if([_phoneHistoryDialog isEqual:dialog])return _phoneHistoryNotice?:@"Waiting for phone…";
    if(_historyCursor&&![_historyCursor[@"more"] boolValue]){
        if(_phoneHistoryNotice)return _phoneHistoryNotice;
        if([self canRequestPhoneHistory:dialog])return @"Start of saved history · request more from phone";
        return @"Start of saved history";
    }
    if(_olderRows.count+8>Limit)return @"History window limit reached";
    if(!_archiveAccepting)return @"Connect to load saved history";
    return @"Scroll up for older saved messages";
}
- (void)olderHistory:(NSString*)dialog {
    if(![self canLoadHistory:dialog])return;
    _historyLoading=YES;_historyFailed=NO;
    NSUInteger generation=_historyGeneration,session=_archiveGeneration;
    NSDictionary *cursor=_historyCursor;
    NSString *route=[dialog copy];
    dispatch_async(_archiveQueue,^{
        @autoreleasepool {
            NSDictionary *page=self->_archive?ZFLPersonalPage(self->_archive,route,
                cursor?[cursor[@"watermark"] longLongValue]:-1,
                cursor?[cursor[@"before_timestamp"] longLongValue]:4102444801LL,
                cursor?[cursor[@"before_seq"] longLongValue]:INT64_MAX):nil;
            dispatch_async(dispatch_get_main_queue(),^{
                if(self->_historyGeneration!=generation||self->_archiveGeneration!=session)return;
                self->_historyLoading=NO;
                if(!page){self->_historyFailed=YES;[self changed];return;}
                for(NSDictionary *event in page[@"rows"]){
                    if([event[@"dialog"] isEqual:route]){
                        ZFLLiveMessage *m=[self record:event submitted:NO into:self->_olderRows];
                        if(m)self->_historyAnchor=@{@"id":event[@"id"],@"timestamp":event[@"timestamp"],@"outgoing":event[@"outgoing"]};
                    }
                }
                // Cursor carries only scalar metadata, not message payloads.
                self->_historyCursor=@{@"watermark":page[@"watermark"],@"before_timestamp":page[@"before_timestamp"],
                    @"before_seq":page[@"before_seq"],@"more":page[@"more"]};
                [self changed];
            });
        }
    });
}
- (BOOL)canSendTo:(NSString*)dialog {
    return _lifecycle.active&&_connected&&_engine&&!_stopping&&ValidDialog(dialog)&&
        ([dialog isEqual:DialogID]||(_allowDirect&&[self dialogFor:dialog]!=nil));
}
// Import only a provider-selected file. Never read arbitrary paths from
// a remote message. The import copy belongs to the provider/iOS lifecycle.
- (BOOL)canAttachTo:(NSString*)dialog {
    return [self canSendTo:dialog]&&!_pending&&!_attachmentPicking&&!_mediaToken&&!_mediaPreview&&!_mediaConverting;
}
- (void)finishAttachmentSelection {
    _attachmentPicking=NO;_attachmentGeneration++;_attachmentDialog=nil;_attachmentPresenter=nil;_attachmentPicker=nil;_photoPicker=nil;
    if(_photoRequestActive){_photoRequestActive=NO;[[PHAssetResourceManager defaultManager] cancelDataRequest:_photoRequest];}
    [self changed];
}
- (void)attachmentAlert:(UIViewController*)presenter text:(NSString*)text {
    if(!presenter.view.window||presenter.presentedViewController)return;
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Attachment" message:text preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
    [presenter presentViewController:a animated:YES completion:nil];
}
// Wait only for an already-dismissed system picker/choice sheet. Never
// present a confirmation over an unrelated modal.
static void ZFLAfterPicker(UIViewController *presenter,NSUInteger attempts,void(^done)(BOOL)){
    if(!presenter.view.window){done(NO);return;}
    if(!presenter.presentedViewController){done(YES);return;}
    if(!attempts){done(NO);return;}
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(int64_t)(0.15*NSEC_PER_SEC)),dispatch_get_main_queue(),^{ZFLAfterPicker(presenter,attempts-1,done);});
}
- (BOOL)attachmentCurrent:(NSUInteger)generation {
    return _attachmentPicking&&_attachmentGeneration==generation&&_attachmentSession==_archiveGeneration&&[self canSendTo:_attachmentDialog]&&!_pending;
}
- (void)pickAttachment:(NSString*)dialog presenter:(UIViewController*)presenter {
    if(![self canAttachTo:dialog]||!presenter.view.window||presenter.presentedViewController)return;
    _attachmentPicking=YES;_attachmentDialog=[dialog copy];_attachmentPresenter=presenter;_attachmentSession=_archiveGeneration;
    NSUInteger generation=++_attachmentGeneration;
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Attach" message:@"Choose a local file or original photo. Original photos may include location metadata." preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"Files" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
        ZFLAfterPicker(presenter,12,^(BOOL ready){
            if(![self attachmentCurrent:generation])return;
            if(!ready){[self finishAttachmentSelection];return;}
            UIDocumentPickerViewController *picker=[[UIDocumentPickerViewController alloc]initWithDocumentTypes:@[@"public.data",@"public.content",@"public.image",@"public.movie",@"public.audio"] inMode:UIDocumentPickerModeImport];
            picker.delegate=self;self->_attachmentPicker=picker;
            [presenter presentViewController:picker animated:YES completion:nil];
        });
    }]];
    if([UIImagePickerController isSourceTypeAvailable:UIImagePickerControllerSourceTypePhotoLibrary]){
        [a addAction:[UIAlertAction actionWithTitle:@"Original photo" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
            ZFLAfterPicker(presenter,12,^(BOOL ready){
                if(![self attachmentCurrent:generation])return;
                if(!ready){[self finishAttachmentSelection];return;}
                UIImagePickerController *picker=[[UIImagePickerController alloc]init];
                picker.sourceType=UIImagePickerControllerSourceTypePhotoLibrary;
                picker.mediaTypes=@[@"public.image"];picker.allowsEditing=NO;picker.delegate=self;
                self->_photoPicker=picker;
                if(UI_USER_INTERFACE_IDIOM()==UIUserInterfaceIdiomPad){
                    picker.modalPresentationStyle=UIModalPresentationPopover;
                    UIPopoverPresentationController *pop=picker.popoverPresentationController;
                    pop.sourceView=presenter.view;pop.sourceRect=CGRectMake(CGRectGetMidX(presenter.view.bounds),CGRectGetMidY(presenter.view.bounds),1,1);
                    pop.permittedArrowDirections=0;pop.delegate=self;
                }
                [presenter presentViewController:picker animated:YES completion:nil];
            });
        }]];
    }
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:^(UIAlertAction *x){[self finishAttachmentSelection];}]];
    [presenter presentViewController:a animated:YES completion:nil];[self changed];
}
- (void)popoverPresentationControllerDidDismissPopover:(UIPopoverPresentationController*)controller {
    if(controller.presentedViewController==_photoPicker)[self finishAttachmentSelection];
}
- (void)imagePickerControllerDidCancel:(UIImagePickerController*)picker {
    if(picker!=_photoPicker)return;
    NSUInteger generation=_attachmentGeneration;
    [picker dismissViewControllerAnimated:YES completion:^{if(self->_attachmentGeneration==generation)[self finishAttachmentSelection];}];
}
// An inactivity deadline, not a deadline proportional to file size.
- (void)watchPhotoRead:(ZFLAttachmentFile*)file generation:(NSUInteger)generation lastLength:(uint64_t)last {
    __weak ZFLLiveBackend *weakBackend=self;
    __weak ZFLAttachmentFile *weakFile=file;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,30*NSEC_PER_SEC),dispatch_get_main_queue(),^{
        ZFLLiveBackend *backend=weakBackend;ZFLAttachmentFile *currentFile=weakFile;
        if(!backend||!currentFile||backend->_attachmentGeneration!=generation||!backend->_photoRequestActive)return;
        uint64_t current=currentFile.length;
        if(current==last){
            UIViewController *p=backend->_attachmentPresenter;[backend finishAttachmentSelection];
            [backend attachmentAlert:p text:@"Local photo read stalled."];
        }else [backend watchPhotoRead:currentFile generation:generation lastLength:current];
    });
}
- (void)imagePickerController:(UIImagePickerController*)picker didFinishPickingMediaWithInfo:(NSDictionary*)info {
    if(picker!=_photoPicker||!_attachmentPicking)return;
    NSURL *url=info[UIImagePickerControllerReferenceURL]; // Do not retain OriginalImage.
    NSUInteger generation=_attachmentGeneration;
    _photoPicker=nil;
    [picker dismissViewControllerAnimated:YES completion:^{
        if(![self attachmentCurrent:generation])return;
        if(![url isKindOfClass:[NSURL class]]||[PHPhotoLibrary authorizationStatus]!=PHAuthorizationStatusAuthorized){
            UIViewController *p=self->_attachmentPresenter;[self finishAttachmentSelection];
            [self attachmentAlert:p text:@"Photo access is unavailable. Use Files or allow Photos access."];return;
        }
        PHAsset *asset=[[PHAsset fetchAssetsWithALAssetURLs:@[url] options:nil] firstObject];
        PHAssetResource *resource=nil;
        if(asset){
            for(PHAssetResource *candidate in [PHAssetResource assetResourcesForAsset:asset]){
                if(candidate.type==PHAssetResourceTypePhoto){resource=candidate;break;}
            }
        }
        if(!resource){
            UIViewController *p=self->_attachmentPresenter;[self finishAttachmentSelection];
            [self attachmentAlert:p text:@"Original local photo is unavailable."];return;
        }
        PHAssetResourceRequestOptions *opts=[[PHAssetResourceRequestOptions alloc]init];opts.networkAccessAllowed=NO;
        ZFLAttachmentFile *file=[ZFLAttachmentFile scratch];
        if(!file){UIViewController *p=self->_attachmentPresenter;[self finishAttachmentSelection];[self attachmentAlert:p text:@"Unable to create private attachment spool."];return;}
        NSString *filename=resource.originalFilename?:@"photo.bin";
        __block BOOL failed=NO;
        PHAssetResourceManager *manager=[PHAssetResourceManager defaultManager];
        self->_photoRequestActive=YES;
        self->_photoRequest=[manager requestDataForAssetResource:resource options:opts dataReceivedHandler:^(NSData *chunk){
            BOOL cancel=NO;
            @synchronized(file){
                uint64_t current=file.length;
                if(!failed){
                    if(chunk.length>UINT32_MAX-current||!ZFLSpoolRoom(file,current+chunk.length,chunk.length)||![file append:chunk]){
                        failed=YES;cancel=YES;
                    }
                }
            }
            if(cancel)dispatch_async(dispatch_get_main_queue(),^{
                if(self->_attachmentGeneration==generation&&self->_photoRequestActive){
                    UIViewController *p=self->_attachmentPresenter;[self finishAttachmentSelection];
                    [self attachmentAlert:p text:@"Not enough free storage for original and encrypted upload."];
                }
            });
        } completionHandler:^(NSError *error){
            BOOL valid;
            @synchronized(file){valid=!error&&!failed&&file.length>0;}
            dispatch_async(dispatch_get_main_queue(),^{
                if(self->_attachmentGeneration!=generation)return;
                self->_photoRequestActive=NO;
                if([self attachmentCurrent:generation])[self prepareAttachmentFile:valid?file:nil filename:filename url:nil generation:generation];
            });
        }];
        [self watchPhotoRead:file generation:generation lastLength:0];
    }];
}
- (void)documentPickerWasCancelled:(UIDocumentPickerViewController*)controller {
    if(controller==_attachmentPicker)[self finishAttachmentSelection];
}
- (void)documentPicker:(UIDocumentPickerViewController*)controller didPickDocumentAtURL:(NSURL*)url {
    if(controller!=_attachmentPicker||!_attachmentPicking)return;
    _attachmentPicker=nil;
    NSUInteger generation=_attachmentGeneration;
    dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT,0),^{
        @autoreleasepool {
            ZFLAttachmentFile *file=[ZFLAttachmentFile openURL:url];NSString *filename=[url.lastPathComponent copy];
            dispatch_async(dispatch_get_main_queue(),^{if([self attachmentCurrent:generation])[self prepareAttachmentFile:file filename:filename url:url generation:generation];});
        }
    });
}
// AVFoundation is queried only for a provider-selected local URL, off main.
// Do not fabricate duration or a poster if the legacy decoder cannot read it.
static NSDictionary *ZFLFileAVInfo(NSURL *url,BOOL video){
    if(!url.isFileURL)return @{};
    AVURLAsset *asset=[AVURLAsset URLAssetWithURL:url options:@{AVURLAssetPreferPreciseDurationAndTimingKey:@NO}];
    NSMutableDictionary *meta=[NSMutableDictionary dictionary];
    double seconds=CMTimeGetSeconds(asset.duration);
    if(isfinite(seconds)&&seconds>0&&seconds<=UINT32_MAX)meta[@"seconds"]=@((uint32_t)ceil(seconds));
    if(video){
        AVAssetTrack *track=[[asset tracksWithMediaType:AVMediaTypeVideo] firstObject];
        if(track){
            CGSize size=track.naturalSize;
            if(size.width>0&&size.height>0&&(double)size.width<=4294967295.0&&(double)size.height<=4294967295.0){
                meta[@"width"]=@((uint32_t)size.width);meta[@"height"]=@((uint32_t)size.height);
            }
            if(size.width>0&&size.height>0&&size.width*size.height<=12000000){
                AVAssetImageGenerator *generator=[[AVAssetImageGenerator alloc]initWithAsset:asset];
                generator.appliesPreferredTrackTransform=YES;generator.maximumSize=CGSizeMake(160,160);
                CGImageRef frame=[generator copyCGImageAtTime:kCMTimeZero actualTime:NULL error:NULL];
                NSData *thumb=ZFLSmallJPEG(frame);if(frame)CGImageRelease(frame);
                if(thumb)meta[@"thumb"]=[thumb base64EncodedStringWithOptions:0];
            }
        }
    }
    return meta;
}
- (void)submitAttachmentFile:(ZFLAttachmentFile*)file filename:(NSString*)filename meta:(NSDictionary*)meta mode:(uint32_t)mode generation:(NSUInteger)generation {
    if(![self attachmentCurrent:generation]){[self finishAttachmentSelection];return;}
    ZFLAttachmentFile *spool=[ZFLAttachmentFile scratch];
    if(!ZFLSpoolRoom(spool,file.length,0)){
        UIViewController *p=_attachmentPresenter;[self finishAttachmentSelection];
        [self attachmentAlert:p text:@"Insufficient storage for encrypted upload."];return;
    }
    NSData *route=[_attachmentDialog dataUsingEncoding:NSUTF8StringEncoding],*name=[filename dataUsingEncoding:NSUTF8StringEncoding];
    NSData *metadata=[NSJSONSerialization dataWithJSONObject:meta?:@{} options:0 error:NULL];
    int32_t rc=zfl_live_send_file(_engine,route.bytes,(uint32_t)route.length,mode,name.bytes,(uint32_t)name.length,
        file.fd,spool.fd,metadata.bytes,(uint32_t)metadata.length);
    if(rc==0){
        _pendingDialog=[_attachmentDialog copy];
        __weak ZFLLiveBackend *weakBackend=self;
        _pending=[^(NGMessage *m){if(!m)[weakBackend setStatus:@"Attachment not confirmed — check phone before retrying"];} copy];
        [self setStatus:@"Uploading attachment…"];
    }else [self setStatus:@"Attachment not queued — format or storage unsupported"];
    [self finishAttachmentSelection];
}
- (void)convertAttachmentFile:(ZFLAttachmentFile*)file filename:(NSString*)filename generation:(NSUInteger)generation {
    if(![self attachmentCurrent:generation])return;
    [self setStatus:@"Preparing compatible JPEG…"];
    dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT,0),^{
        @autoreleasepool {
            ZFLAttachmentFile *converted=ZFLCompatibleJPEG(file,[filename.pathExtension.lowercaseString isEqual:@"webp"]);
            NSDictionary *meta=converted?ZFLFilePhotoInfo(converted):@{};
            NSString *newName=[[filename stringByDeletingPathExtension] stringByAppendingPathExtension:@"jpg"];
            dispatch_async(dispatch_get_main_queue(),^{
                if(![self attachmentCurrent:generation])return;
                if(!converted){
                    UIViewController *presenter=self->_attachmentPresenter;
                    ZFLAfterPicker(presenter,12,^(BOOL ready){
                        if(![self attachmentCurrent:generation])return;
                        [self finishAttachmentSelection];
                        if(ready)[self attachmentAlert:presenter text:@"Conversion exceeded the decoder budget or format is unsupported. Re-select and send the original as a document."];
                    });
                    return;
                }
                [self submitAttachmentFile:converted filename:newName meta:meta mode:0 generation:generation];
            });
        }
    });
}
- (void)prepareAttachmentFile:(ZFLAttachmentFile*)file filename:(NSString*)filename url:(NSURL*)url generation:(NSUInteger)generation {
    if(![self attachmentCurrent:generation])return;
    dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT,0),^{
        @autoreleasepool {
            NSString *ext=filename.pathExtension.lowercaseString;
            NSDictionary *meta=@{};
            if(file&&[@[@"jpg",@"jpeg",@"png",@"bmp",@"tif",@"tiff",@"heic",@"heif",@"webp",@"gif"] containsObject:ext])meta=ZFLFilePhotoInfo(file);
            else if(file&&[@[@"mp4",@"m4v",@"m4a",@"mp3",@"aac",@"amr"] containsObject:ext])
                meta=ZFLFileAVInfo(url,[@[@"mp4",@"m4v"] containsObject:ext]);
            dispatch_async(dispatch_get_main_queue(),^{
                if(![self attachmentCurrent:generation])return;
                UIViewController *presenter=self->_attachmentPresenter;
                ZFLAfterPicker(presenter,12,^(BOOL ready){
                    if(![self attachmentCurrent:generation])return;
                    NSData *name=[filename dataUsingEncoding:NSUTF8StringEncoding];
                    if(!ready||!file.length||!name.length||name.length>128){
                        [self finishAttachmentSelection];
                        if(ready)[self attachmentAlert:presenter text:@"Choose a readable local file with a valid name."];
                        return;
                    }
                    NSString *dialog=[self->_attachmentDialog copy];
                    NSString *title=[self dialogFor:dialog].title?:dialog;
                    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Send attachment?"
                        message:[NSString stringWithFormat:@"%@ (%llu KiB)\nTo: %@\nUnsupported inline formats are sent as original documents.",filename,(unsigned long long)((file.length+1023)/1024),title]
                        preferredStyle:UIAlertControllerStyleAlert];
                    void(^submit)(uint32_t)=^(uint32_t mode){[self submitAttachmentFile:file filename:filename meta:meta mode:mode generation:generation];};
                    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:^(UIAlertAction *x){[self finishAttachmentSelection];}]];
                    [a addAction:[UIAlertAction actionWithTitle:@"Send" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){submit(0);}]];
                    [a addAction:[UIAlertAction actionWithTitle:@"Send original as document" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){submit(1);}]];
                    if([@[@"png",@"bmp",@"tif",@"tiff",@"webp"] containsObject:ext])
                        [a addAction:[UIAlertAction actionWithTitle:@"Send compatible JPEG (max 2048 px)" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){[self convertAttachmentFile:file filename:filename generation:generation];}]];
                    if([ext isEqual:@"webp"])[a addAction:[UIAlertAction actionWithTitle:@"Send as sticker" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){submit(2);}]];
                    if([@[@"ogg",@"opus"] containsObject:ext])[a addAction:[UIAlertAction actionWithTitle:@"Send as voice clip" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){submit(3);}]];
                    if([@[@"mp4",@"m4v"] containsObject:ext])[a addAction:[UIAlertAction actionWithTitle:@"Send as looping GIF" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){submit(4);}]];
                    [presenter presentViewController:a animated:YES completion:nil];
                });
            });
        }
    });
}
- (void)sendText:(NSString*)text toDialogIdentifier:(NSString*)identifier completion:(NGMessageCompletion)completion {
    if(![self canSendTo:identifier]||_pending||_attachmentPicking){completion(nil);return;}
    NSData *d=[text dataUsingEncoding:NSUTF8StringEncoding],*route=[identifier dataUsingEncoding:NSUTF8StringEncoding];
    if(d.length==0||d.length>4096||route.length==0||route.length>256||
        zfl_live_send_to(_engine,route.bytes,(uint32_t)route.length,d.bytes,(uint32_t)d.length)!=0){completion(nil);return;}
    _pendingDialog=[identifier copy];_pending=[completion copy];
}
@end

// Aggregate instrumentation. Never record IDs, text, key material or paths.
static NSNumber *ZFLDemoRSS(void){
    mach_task_basic_info_data_t info;
    mach_msg_type_number_t count=MACH_TASK_BASIC_INFO_COUNT;
    if(task_info(mach_task_self(),MACH_TASK_BASIC_INFO,(task_info_t)&info,&count)!=KERN_SUCCESS)return @0;
    return @((unsigned long long)info.resident_size);
}
static NSTimeInterval ZFLDemoNow(void){return [NSProcessInfo processInfo].systemUptime;}
static void ZFLDemoSave(NSDictionary *report,NSString *filename){
    NSString *docs=[NSSearchPathForDirectoriesInDomains(NSDocumentDirectory,NSUserDomainMask,YES) firstObject];
    if(docs)[report writeToFile:[docs stringByAppendingPathComponent:filename] atomically:YES];
}

// Explicit Keychain test, never touches the production service. Do not
// delete an item unless this invocation actually created it successfully.
static NSDictionary *ZFLKeychainFixture(void){
    NSString *service=@"com.lmhdez.zapfast-legacy.diagnostics.keychain.v1";
    uint8_t identity[32]={0},key[32]={0},reopened[32]={0},duplicate[32]={0};
    NSMutableDictionary *report=[@{@"schema":@1,@"launch_pid":@(getpid()),
        @"started_at":@([[NSDate date]timeIntervalSince1970]),@"result":@"FAIL",@"cleanup":@NO,
        @"creation_attempted":@NO,@"created":@NO} mutableCopy];
    if(!ZFLSystemRandom(identity,sizeof(identity)))return report;
    NSData *fixtureID=[NSData dataWithBytes:identity length:sizeof(identity)];
    ZFLWipe(identity,sizeof(identity));
    ZFLKeyRead read=^OSStatus(NSData *a,uint8_t *k){return ZFLKeyReadForService(a,service,k);};
    ZFLKeyAdd add=^OSStatus(NSData *a,const uint8_t *k){return ZFLKeyAddForService(a,service,k);};
    ZFLRandom rng=^BOOL(uint8_t *k,size_t n){return ZFLSystemRandom(k,n);};
    OSStatus missing=ZFLArchiveKeyAcquire(fixtureID,NO,read,add,rng,reopened);
    report[@"missing_status"]=@(missing);
    if(missing==errSecItemNotFound){
        report[@"creation_attempted"]=@YES;
        OSStatus create=ZFLArchiveKeyAcquire(fixtureID,YES,read,add,rng,key);
        report[@"create_status"]=@(create);
        if(create==errSecSuccess){
            report[@"created"]=@YES;
            OSStatus open=ZFLArchiveKeyAcquire(fixtureID,NO,read,add,rng,reopened);
            OSStatus dup=ZFLArchiveKeyAcquire(fixtureID,YES,read,add,rng,duplicate);
            report[@"open_status"]=@(open);report[@"duplicate_status"]=@(dup);
            BOOL equal=open==errSecSuccess&&memcmp(key,reopened,32)==0;
            report[@"roundtrip_equal"]=@(equal);
            NSDictionary *query=ZFLKeyQueryForService(fixtureID,service);
            OSStatus removed=SecItemDelete((__bridge CFDictionaryRef)query);
            OSStatus after=ZFLArchiveKeyAcquire(fixtureID,NO,read,add,rng,reopened);
            report[@"delete_status"]=@(removed);report[@"after_delete_status"]=@(after);
            BOOL clean=removed==errSecSuccess&&after==errSecItemNotFound;
            report[@"cleanup"]=@(clean);
            report[@"result"]=(equal&&dup==errSecDuplicateItem&&clean)?@"PASS":@"FAIL";
        }
    }
    ZFLWipe(key,sizeof(key));ZFLWipe(reopened,sizeof(reopened));ZFLWipe(duplicate,sizeof(duplicate));
    report[@"finished_at"]=@([[NSDate date]timeIntervalSince1970]);
    return [report copy];
}

// P6.8: only a local, private synthetic fixture. No production service,
// fallback key, network, or recovery by generating a replacement key.
// BEGIN PORTABLE RECOVERY PREFLIGHT
// This exact block is extracted and compiled by the host-only C tests.
static int ZFLRecoveryFileMetadataValid(const struct stat *s,uid_t owner,off_t min,off_t max){
    return S_ISREG(s->st_mode)&&s->st_uid==owner&&s->st_nlink==1&&
        (s->st_mode&07777)==0600&&s->st_size>=min&&s->st_size<=max;
}
static int ZFLRecoveryDirectoryMetadataValid(const struct stat *s,uid_t owner){
    return S_ISDIR(s->st_mode)&&s->st_uid==owner&&(s->st_mode&07777)==0700;
}
static int ZFLRecoveryEntryBounds(const char *name,off_t *min,off_t *max){
    if(!name||!min||!max)return 0;
    if(strcmp(name,"archive-id")==0){*min=32;*max=32;return 1;}
    if(strcmp(name,"fixture.sqlite")==0||strcmp(name,"fixture.sqlite-journal")==0){
        *min=0;*max=2097152;return 1;
    }
    return 0;
}
static int ZFLRecoveryReadIdentity(const char *path,uid_t owner,uint8_t out[32]){
    struct stat initial,opened,final;
    if(!path||!out||lstat(path,&initial)!=0||
        !ZFLRecoveryFileMetadataValid(&initial,owner,32,32))return 0;
    int fd=open(path,O_RDONLY|O_NOFOLLOW|O_NONBLOCK);
    if(fd<0)return 0;
    int ok=fstat(fd,&opened)==0&&ZFLRecoveryFileMetadataValid(&opened,owner,32,32)&&
        opened.st_dev==initial.st_dev&&opened.st_ino==initial.st_ino;
    if(ok)ok=read(fd,out,32)==32&&fstat(fd,&opened)==0&&
        ZFLRecoveryFileMetadataValid(&opened,owner,32,32)&&
        lstat(path,&final)==0&&ZFLRecoveryFileMetadataValid(&final,owner,32,32)&&
        opened.st_dev==final.st_dev&&opened.st_ino==final.st_ino;
    int closed=close(fd);
    return ok&&closed==0;
}
// END PORTABLE RECOVERY PREFLIGHT
static BOOL ZFLFixtureFile(NSString *path,off_t min,off_t max){
    struct stat s;
    return path&&lstat(path.fileSystemRepresentation,&s)==0&&
        ZFLRecoveryFileMetadataValid(&s,getuid(),min,max);
}
// Recovery qualification is separate from the already accepted normal
// fixture. The four names are closed, compile-time diagnostic modes.
static NSString *ZFLRecoveryScenario(NSString *mode,BOOL cleanup){
    for(NSString *scenario in @[@"identity",@"key",@"archive",@"key-absent"]){
        NSString *name=[@"recover-test-" stringByAppendingString:scenario];
        if(cleanup)name=[name stringByAppendingString:@"-cleanup"];
        if([mode isEqual:name])return scenario;
    }
    return nil;
}
static BOOL ZFLAbsentPath(NSString *path){
    struct stat s;
    return path&&lstat(path.fileSystemRepresentation,&s)!=0&&errno==ENOENT;
}
static BOOL ZFLPrivateDirectory(NSString *path){
    struct stat s;
    return path&&lstat(path.fileSystemRepresentation,&s)==0&&
        ZFLRecoveryDirectoryMetadataValid(&s,getuid());
}
static BOOL ZFLFlushDirectory(NSString *path){
    int fd=open(path.fileSystemRepresentation,O_RDONLY|O_NOFOLLOW);
    if(fd<0)return NO;
    int synced=fsync(fd),closed=close(fd);
    return synced==0&&closed==0;
}
// Real personal archive, distinct from all diagnostic fixtures and the
// engine session. Existing partial/mismatched archives are never replaced.
// Called exclusively by the history queue after authenticated connection.
static zfl_personal_archive *ZFLPersonalOpen(NSString *account){
    NSString *support=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
    if(!support)return NULL;
    NSString *root=[support stringByAppendingPathComponent:@"ZapFastArchiveV1"];
    NSString *meta=[root stringByAppendingPathComponent:@"archive-id"];
    NSString *db=[root stringByAppendingPathComponent:@"archive.sqlite"];
    uint8_t idBytes[32]={0},key[32]={0};
    zfl_personal_archive *archive=NULL;
    do{
        BOOL create=ZFLAbsentPath(root);
        if(create){
            if(mkdir(root.fileSystemRepresentation,0700)!=0||!ZFLPrivateDirectory(root)||
               !ZFLSystemRandom(idBytes,32))break;
            int fd=open(meta.fileSystemRepresentation,O_WRONLY|O_CREAT|O_EXCL|O_NOFOLLOW,0600);
            if(fd<0)break;
            ssize_t n=write(fd,idBytes,32);
            int synced=fsync(fd),closed=close(fd);
            if(n!=32||synced!=0||closed!=0||!ZFLFlushDirectory(root))break;
        }else{
            if(!ZFLPrivateDirectory(root)||!ZFLRecoveryReadIdentity(meta.fileSystemRepresentation,getuid(),idBytes))break;
            NSError *error=nil;
            NSArray *entries=[[NSFileManager defaultManager]contentsOfDirectoryAtPath:root error:&error];
            if(error||entries.count!=2||![entries containsObject:@"archive-id"]||![entries containsObject:@"archive.sqlite"])break;
        }
        NSData *idData=[NSData dataWithBytes:idBytes length:32];
        if(ZFLArchiveKeychainAcquire(idData,create,key)!=errSecSuccess)break;
        if(create&&ZFLArchiveKeychainAcquire(idData,NO,key)!=errSecSuccess)break;
        NSData *p=[db dataUsingEncoding:NSUTF8StringEncoding];
        NSData *a=[account dataUsingEncoding:NSUTF8StringEncoding];
        if(p.length==0||p.length>1024||a.length==0||a.length>256)break;
        if(zfl_personal_archive_open(p.bytes,(uint32_t)p.length,key,idBytes,a.bytes,(uint32_t)a.length,create?1:0,&archive)!=0)break;
    }while(0);
    ZFLWipe(idBytes,32);ZFLWipe(key,32);
    return archive;
}
// Initial UI window, up to 32 rows, newest first. Further per-dialog
// keyset pages already have a native ABI; scroll integration follows.
static NSDictionary *ZFLPersonalPage(zfl_personal_archive *archive,NSString *dialog,int64_t watermark,int64_t stamp,int64_t seq){
    NSData *d=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    NSMutableData *buffer=[NSMutableData dataWithLength:8*32768+2048];
    uint32_t n=0;
    int32_t rc=zfl_personal_archive_page(archive,d.bytes,(uint32_t)d.length,watermark,stamp,seq,
        buffer.mutableBytes,(uint32_t)buffer.length,&n);
    if(rc!=0||n==0||n>buffer.length)return nil;
    id page=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buffer.bytes length:n] options:0 error:nil];
    if(![page isKindOfClass:[NSDictionary class]]||![page[@"rows"] isKindOfClass:[NSArray class]]||
        [page[@"rows"] count]>8||![page[@"watermark"] isKindOfClass:[NSNumber class]]||
        ![page[@"before_timestamp"] isKindOfClass:[NSNumber class]]||
        ![page[@"before_seq"] isKindOfClass:[NSNumber class]]||![page[@"more"] isKindOfClass:[NSNumber class]])return nil;
    for(id row in page[@"rows"])if(![row isKindOfClass:[NSDictionary class]])return nil;
    return page;
}
static NSArray *ZFLPersonalRecent(zfl_personal_archive *archive,NSString *dialog){
    NSMutableArray *rows=[NSMutableArray array];
    int64_t watermark=-1,stamp=4102444801LL,seq=INT64_MAX;
    for(NSUInteger i=0;i<4;i++){
        @autoreleasepool{
            NSDictionary *page=ZFLPersonalPage(archive,dialog,watermark,stamp,seq);
            if(!page)return nil;
            [rows addObjectsFromArray:page[@"rows"]];
            watermark=[page[@"watermark"] longLongValue];
            stamp=[page[@"before_timestamp"] longLongValue];seq=[page[@"before_seq"] longLongValue];
            if(![page[@"more"] boolValue])break;
        }
    }
    return [rows copy];
}
// P6.9B laboratory only. Separate fixed service and root; neither is
// used by the real client or previous P6.8 recovery qualification.
static NSString *const ZFLIdentityLabService=@"com.lmhdez.zapfast-legacy.diagnostics.identity.v2";
static BOOL ZFLIdentityLabInventory(NSString *root,NSString *inner,NSString *meta,NSString *db) {
    if(!ZFLPrivateDirectory(root)||!ZFLPrivateDirectory(inner)||
       !ZFLFixtureFile(meta,32,32)||!ZFLFixtureFile(db,1,1048576))return NO;
    NSError *error=nil;
    NSArray *outer=[[NSFileManager defaultManager]contentsOfDirectoryAtPath:root error:&error];
    if(error||outer.count!=2||![outer containsObject:@"archive-id"]||
       ![outer containsObject:@"ZFLArchiveIdentityLabV1"])return NO;
    NSArray *entries=[[NSFileManager defaultManager]contentsOfDirectoryAtPath:inner error:&error];
    return !error&&entries.count==1&&[entries containsObject:@"archive.sqlite"];
}
static NSDictionary *ZFLIdentityLab(BOOL create) {
    NSMutableDictionary *report=[@{@"schema":@1,@"launch_pid":@(getpid()),
        @"started_at":@([[NSDate date]timeIntervalSince1970]),
        @"mode":create?@"identity-lab-create":@"identity-lab-resume",
        @"result":@"FAIL",@"stage":@"preflight",@"created":@NO,
        @"read_only":@(!create),@"cleanup":@NO} mutableCopy];
    NSString *support=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
    NSString *root=[support stringByAppendingPathComponent:@"ZFLArchiveIdentityQualificationV1"];
    NSString *inner=[root stringByAppendingPathComponent:@"ZFLArchiveIdentityLabV1"];
    NSString *meta=[root stringByAppendingPathComponent:@"archive-id"];
    NSString *db=[inner stringByAppendingPathComponent:@"archive.sqlite"];
    uint8_t idBytes[32]={0},key[32]={0},wrong[32]={0};
    do {
        struct stat st;
        if(!support||lstat(support.fileSystemRepresentation,&st)!=0||!S_ISDIR(st.st_mode)||
           st.st_uid!=getuid()||!ZFLAbsentPath([support stringByAppendingPathComponent:@"ZFLPersistenceFixtureV1"]))break;
        BOOL oldAbsent=YES;
        for(NSString *name in @[@"identity",@"key",@"archive",@"key-absent"]){
            if(!ZFLAbsentPath([support stringByAppendingPathComponent:[@"ZFLRecoveryQualificationV1-" stringByAppendingString:name]])){oldAbsent=NO;break;}
        }
        if(!oldAbsent)break;
        if(create){
            // Exclusive new root. Never resume a partial provision, never
            // replace existing identity, and never auto-delete on failure.
            if(!ZFLAbsentPath(root))break;
            report[@"stage"]=@"directory";
            if(mkdir(root.fileSystemRepresentation,0700)!=0||!ZFLPrivateDirectory(root)||
               !ZFLFlushDirectory(support)||mkdir(inner.fileSystemRepresentation,0700)!=0||
               !ZFLPrivateDirectory(inner)||!ZFLFlushDirectory(root))break;
            report[@"stage"]=@"identity";
            if(!ZFLSystemRandom(idBytes,32))break;
            int fd=open(meta.fileSystemRepresentation,O_WRONLY|O_CREAT|O_EXCL|O_NOFOLLOW,0600);
            if(fd<0)break;
            ssize_t n=write(fd,idBytes,32);int synced=fsync(fd);int closed=close(fd);
            if(n!=32||synced!=0||closed!=0||!ZFLFixtureFile(meta,32,32)||
               !ZFLFlushDirectory(root))break;
            NSData *idData=[NSData dataWithBytes:idBytes length:32];
            report[@"stage"]=@"key_provision";
            OSStatus status=ZFLArchiveKeyAcquire(idData,YES,
                ^OSStatus(NSData *a,uint8_t *k){return ZFLKeyReadForService(a,ZFLIdentityLabService,k);},
                ^OSStatus(NSData *a,const uint8_t *k){return ZFLKeyAddForService(a,ZFLIdentityLabService,k);},
                ^BOOL(uint8_t *k,size_t n){return ZFLSystemRandom(k,n);},key);
            report[@"key_status"]=@(status);
            if(status!=errSecSuccess)break;
            report[@"created"]=@YES;
            // Re-read the durable exact item; no fallback to generated bytes.
            status=ZFLKeyReadForService(idData,ZFLIdentityLabService,key);
            report[@"key_readback_status"]=@(status);
            if(status!=errSecSuccess)break;
        }else{
            // Resume has no route to create a directory, identity or key.
            if(!ZFLIdentityLabInventory(root,inner,meta,db)||
               !ZFLRecoveryReadIdentity(meta.fileSystemRepresentation,getuid(),idBytes))break;
            report[@"stage"]=@"key_read";
            NSData *idData=[NSData dataWithBytes:idBytes length:32];
            OSStatus status=ZFLKeyReadForService(idData,ZFLIdentityLabService,key);
            report[@"key_status"]=@(status);
            if(status!=errSecSuccess)break;
        }
        NSData *path=[db dataUsingEncoding:NSUTF8StringEncoding];
        if(!path||path.length==0||path.length>1024)break;
        report[@"stage"]=@"archive_authenticate";
        int32_t rc=zfl_archive_identity_lab(path.bytes,(uint32_t)path.length,key,idBytes,create?0:1);
        report[@"native_status"]=@(rc);
        if(rc!=0||!ZFLIdentityLabInventory(root,inner,meta,db))break;
        if(create){
            if(!ZFLFlushDirectory(inner)||!ZFLFlushDirectory(root))break;
        }else{
            // Negative authentication check on the SAME retained synthetic
            // database, without changing its keychain item or any file.
            memcpy(wrong,key,32);wrong[0]^=1;
            int32_t reject=zfl_archive_identity_lab(path.bytes,(uint32_t)path.length,wrong,idBytes,1);
            report[@"wrong_key_status"]=@(reject);
            if(reject!=-4||!ZFLIdentityLabInventory(root,inner,meta,db))break;
        }
        report[@"result"]=@"PASS";report[@"stage"]=@"complete";
    }while(0);
    ZFLWipe(idBytes,32);ZFLWipe(key,32);ZFLWipe(wrong,32);
    report[@"finished_at"]=@([[NSDate date]timeIntervalSince1970]);
    return [report copy];
}

static NSString *ZFLRecoveryTestRoot(NSString *base,NSString *scenario){
    struct stat st;
    if(!base||![@[@"identity",@"key",@"archive",@"key-absent"] containsObject:scenario]||
        lstat(base.fileSystemRepresentation,&st)!=0||!S_ISDIR(st.st_mode)||st.st_uid!=getuid()||
        !ZFLAbsentPath([base stringByAppendingPathComponent:@"ZFLPersistenceFixtureV1"]))return nil;
    return [base stringByAppendingPathComponent:[@"ZFLRecoveryQualificationV1-" stringByAppendingString:scenario]];
}
static NSString *ZFLRecoveryReportName(NSString *mode){
    // Only call with a mode accepted by ZFLRecoveryScenario.
    return [NSString stringWithFormat:@"zfl-%@.plist",mode];
}
// Explicit recovery is restricted to this diagnostic directory and exact
// service/account/group. Never enumerate or delete a Keychain namespace.
static NSDictionary *ZFLPersistenceRecover(NSString *scenario){
    NSMutableDictionary *report=[@{@"schema":@1,@"launch_pid":@(getpid()),
        @"started_at":@([[NSDate date]timeIntervalSince1970]),@"mode":scenario?[NSString stringWithFormat:@"recover-test-%@-cleanup",scenario]:@"persist-recover",
        @"result":@"FAIL",@"stage":@"preflight",@"cleanup":@NO} mutableCopy];
    NSString *service=scenario?[@"com.lmhdez.zapfast-legacy.diagnostics.recovery.v1." stringByAppendingString:scenario]:@"com.lmhdez.zapfast-legacy.diagnostics.persistence.v1";
    NSString *support=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
    NSString *base=scenario?ZFLRecoveryTestRoot(support,scenario):support;
    NSString *dir=[base stringByAppendingPathComponent:@"ZFLPersistenceFixtureV1"];
    NSString *meta=[dir stringByAppendingPathComponent:@"archive-id"];
    uint8_t idBytes[32]={0},check[32]={0};
    do {
        if(!base||(scenario&&!ZFLPrivateDirectory(base))||!ZFLPrivateDirectory(dir))break;
        NSError *error=nil;
        if(scenario){
            NSArray *outer=[[NSFileManager defaultManager]contentsOfDirectoryAtPath:base error:&error];
            if(error||outer.count!=1||![outer containsObject:@"ZFLPersistenceFixtureV1"])break;
        }
        NSArray *entries=[[NSFileManager defaultManager]contentsOfDirectoryAtPath:dir error:&error];
        if(error||![entries containsObject:@"archive-id"]||!ZFLFixtureFile(meta,32,32))break;
        // Interrupted DELETE-journal SQLite transaction may leave its exact
        // journal. Unknown entries or unsafe files block all recovery.
        BOOL safe=YES;
        for(NSString *entry in entries){
            off_t min=0,max=0;
            if(!ZFLRecoveryEntryBounds(entry.UTF8String,&min,&max)||
                !ZFLFixtureFile([dir stringByAppendingPathComponent:entry],min,max)){safe=NO;break;}
        }
        if(!safe)break;
        if(!ZFLRecoveryReadIdentity(meta.fileSystemRepresentation,getuid(),idBytes))break;
        NSData *idData=[NSData dataWithBytes:idBytes length:sizeof(idBytes)];
        NSDictionary *query=ZFLKeyQueryForService(idData,service);
        report[@"stage"]=@"key_delete";
        OSStatus removed=SecItemDelete((__bridge CFDictionaryRef)query);
        report[@"delete_status"]=@(removed);
        if(removed!=errSecSuccess&&removed!=errSecItemNotFound)break;
        OSStatus after=ZFLKeyReadForService(idData,service,check);
        report[@"after_delete_status"]=@(after);
        if(after!=errSecItemNotFound)break;
        // Keep the ID until key absence is confirmed and all known data files
        // are removed. A repeat with the same ID accepts item-not-found.
        report[@"stage"]=@"files";
        for(NSString *entry in entries){
            if([entry isEqual:@"archive-id"])continue;
            if(unlink([dir stringByAppendingPathComponent:entry].fileSystemRepresentation)!=0){safe=NO;break;}
        }
        if(!safe)break;
        entries=[[NSFileManager defaultManager]contentsOfDirectoryAtPath:dir error:&error];
        if(error||entries.count!=1||![entries containsObject:@"archive-id"])break;
        if(unlink(meta.fileSystemRepresentation)!=0||rmdir(dir.fileSystemRepresentation)!=0)break;
        if(scenario&&rmdir(base.fileSystemRepresentation)!=0)break;
        report[@"cleanup"]=@YES;report[@"stage"]=@"complete";report[@"result"]=@"PASS";
    }while(0);
    ZFLWipe(idBytes,sizeof(idBytes));ZFLWipe(check,sizeof(check));
    report[@"finished_at"]=@([[NSDate date]timeIntervalSince1970]);
    return [report copy];
}

static NSDictionary *ZFLPersistenceFixture(BOOL create,NSString *scenario){
    NSMutableDictionary *report=[@{@"schema":@1,@"launch_pid":@(getpid()),
        @"started_at":@([[NSDate date]timeIntervalSince1970]),
        @"mode":scenario?[@"recover-test-" stringByAppendingString:scenario]:(create?@"persist-create":@"persist-reopen"),
        @"result":@"FAIL",@"stage":@"preflight",@"cleanup":@NO,
        @"created":@NO,@"verified_rows":@0} mutableCopy];
    NSString *service=scenario?[@"com.lmhdez.zapfast-legacy.diagnostics.recovery.v1." stringByAppendingString:scenario]:@"com.lmhdez.zapfast-legacy.diagnostics.persistence.v1";
    NSString *support=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
    NSString *base=scenario?ZFLRecoveryTestRoot(support,scenario):support;
    NSString *dir=[base stringByAppendingPathComponent:@"ZFLPersistenceFixtureV1"];
    NSString *meta=[dir stringByAppendingPathComponent:@"archive-id"];
    NSString *db=[dir stringByAppendingPathComponent:@"fixture.sqlite"];
    uint8_t idBytes[32]={0},key[32]={0},nonces[96]={0},check[32]={0};
    do {
        if(!base||!dir||!meta||!db)break;
        struct stat st;
        if(create){
            if(scenario){
                // No existing test root may be reused. Do not silently clean
                // residual state; leave it for scoped operator investigation.
                if(!ZFLAbsentPath(base)||mkdir(base.fileSystemRepresentation,0700)!=0||!ZFLPrivateDirectory(base)||!ZFLFlushDirectory(support))break;
            }
            if(lstat(dir.fileSystemRepresentation,&st)==0||errno!=ENOENT)break;
            if(mkdir(dir.fileSystemRepresentation,0700)!=0||!ZFLPrivateDirectory(dir))break;
            report[@"stage"]=@"fixture_directory";
            if(!ZFLSystemRandom(idBytes,sizeof(idBytes)))break;
            NSData *idData=[NSData dataWithBytes:idBytes length:sizeof(idBytes)];
            int fd=open(meta.fileSystemRepresentation,O_WRONLY|O_CREAT|O_EXCL|O_NOFOLLOW,0600);
            if(fd<0)break;
            ssize_t n=write(fd,idBytes,sizeof(idBytes));int synced=fsync(fd);int closed=close(fd);
            if(n!=sizeof(idBytes)||synced!=0||closed!=0)break;
            // Do not create a key before the identity file and directory
            // entries have been flushed. Unsupported fsync fails closed.
            int dfd=open(dir.fileSystemRepresentation,O_RDONLY|O_NOFOLLOW);
            if(dfd<0)break;
            int ds=fsync(dfd);int dc=close(dfd);
            if(ds!=0||dc!=0)break;
            int bfd=open(base.fileSystemRepresentation,O_RDONLY|O_NOFOLLOW);
            if(bfd<0)break;
            int bs=fsync(bfd);int bc=close(bfd);
            if(bs!=0||bc!=0)break;
            if([scenario isEqual:@"identity"]){
                OSStatus missing=ZFLKeyReadForService(idData,service,check);
                report[@"key_status"]=@(missing);
                if(missing!=errSecItemNotFound)break;
                report[@"stage"]=@"after_identity";report[@"result"]=@"INJECTED";break;
            }
            report[@"stage"]=@"key_create";
            OSStatus status=ZFLArchiveKeyAcquire(idData,YES,
                ^OSStatus(NSData *a,uint8_t *k){return ZFLKeyReadForService(a,service,k);},
                ^OSStatus(NSData *a,const uint8_t *k){return ZFLKeyAddForService(a,service,k);},
                ^BOOL(uint8_t *k,size_t n){return ZFLSystemRandom(k,n);},key);
            report[@"key_status"]=@(status);
            if(status!=errSecSuccess)break;
            report[@"created"]=@YES;
            if([scenario isEqual:@"key"]){
                report[@"stage"]=@"after_key";report[@"result"]=@"INJECTED";break;
            }
            BOOL randomOK=YES;
            for(NSUInteger i=0;i<8;i++)if(!ZFLSystemRandom(nonces+i*12,12)){randomOK=NO;break;}
            if(!randomOK)break;
        }else{
            if(lstat(dir.fileSystemRepresentation,&st)!=0||!S_ISDIR(st.st_mode)||
                st.st_uid!=getuid()||(st.st_mode&0777)!=0700)break;
            NSError *error=nil;
            NSArray *entries=[[NSFileManager defaultManager]contentsOfDirectoryAtPath:dir error:&error];
            if(error||entries.count!=2||![entries containsObject:@"archive-id"]||
                ![entries containsObject:@"fixture.sqlite"]||!ZFLFixtureFile(meta,32,32)||
                !ZFLFixtureFile(db,1,1048576))break;
            int fd=open(meta.fileSystemRepresentation,O_RDONLY|O_NOFOLLOW);
            if(fd<0)break;
            ssize_t n=read(fd,idBytes,sizeof(idBytes));int closed=close(fd);
            if(n!=sizeof(idBytes)||closed!=0)break;
            NSData *idData=[NSData dataWithBytes:idBytes length:sizeof(idBytes)];
            report[@"stage"]=@"key_reopen";
            OSStatus status=ZFLArchiveKeyAcquire(idData,NO,
                ^OSStatus(NSData *a,uint8_t *k){return ZFLKeyReadForService(a,service,k);},
                ^OSStatus(NSData *a,const uint8_t *k){return ZFLKeyAddForService(a,service,k);},
                ^BOOL(uint8_t *k,size_t n){return ZFLSystemRandom(k,n);},key);
            report[@"key_status"]=@(status);
            if(status!=errSecSuccess)break;
        }
        report[@"stage"]=@"archive_verify";
        NSData *path=[db dataUsingEncoding:NSUTF8StringEncoding];
        if(!path||path.length>1024)break;
        int32_t rc=zfl_archive_persistence_fixture(path.bytes,(uint32_t)path.length,key,idBytes,
            create?0:1,create?nonces:NULL,create?96:0);
        report[@"native_status"]=@(rc);
        if(rc!=0||!ZFLFixtureFile(meta,32,32)||!ZFLFixtureFile(db,1,1048576))break;
        NSError *error=nil;
        NSArray *entries=[[NSFileManager defaultManager]contentsOfDirectoryAtPath:dir error:&error];
        if(error||entries.count!=2||![entries containsObject:@"archive-id"]||
            ![entries containsObject:@"fixture.sqlite"])break;
        report[@"verified_rows"]=@8;
        if(create){
            if([scenario isEqual:@"archive"]){
                report[@"stage"]=@"after_archive";report[@"result"]=@"INJECTED";break;
            }
            if([scenario isEqual:@"key-absent"]){
                // Explicit isolated scenario: retain identity and DB after
                // deleting the exact synthetic key, then exercise recovery.
                NSData *idData=[NSData dataWithBytes:idBytes length:sizeof(idBytes)];
                NSDictionary *query=ZFLKeyQueryForService(idData,service);
                OSStatus removed=SecItemDelete((__bridge CFDictionaryRef)query);
                OSStatus after=ZFLKeyReadForService(idData,service,check);
                report[@"delete_status"]=@(removed);report[@"after_delete_status"]=@(after);
                if(removed!=errSecSuccess||after!=errSecItemNotFound)break;
                report[@"stage"]=@"after_key_delete";report[@"result"]=@"INJECTED";break;
            }
            report[@"stage"]=@"retained_for_reopen";report[@"result"]=@"PASS";break;
        }
        // Only delete the exact fixture DB and its exact random key after
        // successful authentication. Retain metadata until key absence proven.
        report[@"stage"]=@"cleanup";
        if(unlink(db.fileSystemRepresentation)!=0)break;
        NSData *idData=[NSData dataWithBytes:idBytes length:sizeof(idBytes)];
        NSDictionary *query=ZFLKeyQueryForService(idData,service);
        OSStatus removed=SecItemDelete((__bridge CFDictionaryRef)query);
        OSStatus after=ZFLKeyReadForService(idData,service,check);
        report[@"delete_status"]=@(removed);report[@"after_delete_status"]=@(after);
        if(removed!=errSecSuccess||after!=errSecItemNotFound)break;
        if(unlink(meta.fileSystemRepresentation)!=0||rmdir(dir.fileSystemRepresentation)!=0)break;
        report[@"cleanup"]=@YES;report[@"stage"]=@"complete";report[@"result"]=@"PASS";
    }while(0);
    ZFLWipe(idBytes,sizeof(idBytes));ZFLWipe(key,sizeof(key));ZFLWipe(nonces,sizeof(nonces));ZFLWipe(check,sizeof(check));
    report[@"finished_at"]=@([[NSDate date]timeIntervalSince1970]);
    return [report copy];
}

// Separate read-only backend: no live engine, credentials or session.
@interface ZFLArchiveDemoBackend : NSObject <NGMessagingBackend>
@property(nonatomic,strong) NGDialog *dialog;
@property(nonatomic,copy) NSArray *rows;
@property(nonatomic,assign) NSUInteger nextPage;
@property(nonatomic,assign) NSUInteger generation;
@property(nonatomic,assign) BOOL loading;
@property(nonatomic,assign) BOOL failed;
@property(nonatomic,assign) BOOL closed;
@property(nonatomic,strong) NSMutableDictionary *metrics;
@property(nonatomic,copy) void (^progress)(void);
@property(nonatomic,assign) BOOL instrumented;
- (void)requestOlder;
- (void)saveMetrics;
- (void)close;
@end
@implementation ZFLArchiveDemoBackend
- (instancetype)init {
    if((self=[super init])){
        _rows=@[];
        _metrics=[@{@"schema":@1,@"launch_pid":@(getpid()),@"started_at":@([[NSDate date]timeIntervalSince1970]),
            @"baseline_rss_bytes":ZFLDemoRSS(),@"pages":@[],@"requests":@0,@"suppressed":@0,
            @"failures":@0,@"anchor_samples":@0,@"anchor_missing":@0,@"anchor_max_error_points":@0,
            @"closed":@NO,@"rows_after_close":@0} mutableCopy];
        _dialog=[[NGDialog alloc]initWithIdentifier:@"archive-demo" title:@"Offline history demo"
            avatarLetters:@"DE" accentColorHex:@"128C7E" lastMessageText:@"Synthetic messages"
            lastMessageDate:[NSDate dateWithTimeIntervalSince1970:1700004320] unreadCount:0];
    }
    return self;
}
- (void)saveMetrics {
    if(self.instrumented)ZFLDemoSave(self.metrics,@"zfl-demo-report.plist");
}
- (void)notify {
    [[NSNotificationCenter defaultCenter]postNotificationName:Changed object:self];
    if(self.progress)self.progress();
}
- (void)fetchDialogsWithCompletion:(NGDialogsCompletion)completion {completion(@[self.dialog]);}
- (void)fetchDialogWithIdentifier:(NSString*)identifier completion:(NGDialogCompletion)completion {
    completion([identifier isEqual:self.dialog.identifier]?self.dialog:nil);
}
- (void)fetchMessagesForDialogIdentifier:(NSString*)identifier completion:(NGMessagesCompletion)completion {
    completion([identifier isEqual:self.dialog.identifier]&&!self.closed?self.rows:@[]);
}
- (void)sendText:(NSString*)text toDialogIdentifier:(NSString*)identifier completion:(NGMessageCompletion)completion {completion(nil);}
- (void)requestOlder {
    if(![NSThread isMainThread])return;
    if(self.closed||self.loading||self.nextPage>=3||self.rows.count+24>Limit){
        self.metrics[@"suppressed"]=@([self.metrics[@"suppressed"] unsignedIntegerValue]+1);
        [self saveMetrics];return;
    }
    self.metrics[@"requests"]=@([self.metrics[@"requests"] unsignedIntegerValue]+1);
    NSTimeInterval requested=ZFLDemoNow();
    self.loading=YES;self.failed=NO;
    NSUInteger generation=++self.generation,index=self.nextPage;
    [self notify];
    __weak typeof(self) weakSelf=self;
    dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT,0), ^{
        @autoreleasepool {
            NSMutableData *data=[NSMutableData dataWithLength:32768];
            uint32_t n=0;
            NSTimeInterval begin=ZFLDemoNow();
            int32_t rc=zfl_archive_demo_page((uint32_t)index,data.mutableBytes,(uint32_t)data.length,&n);
            NSTimeInterval nativeMS=(ZFLDemoNow()-begin)*1000.0;
            id envelope=nil;
            if(rc==0&&n>0&&n<=data.length){
                data.length=n;
                envelope=[NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
            }
            dispatch_async(dispatch_get_main_queue(), ^{
                ZFLArchiveDemoBackend *strongSelf=weakSelf;
                if(!strongSelf||strongSelf.closed||strongSelf.generation!=generation)return;
                strongSelf.loading=NO;
                NSArray *next=nil;
                if([envelope isKindOfClass:[NSDictionary class]]&&[envelope count]==5&&
                   [envelope[@"kind"] isEqual:@"archive_demo"]&&[envelope[@"schema"] isEqual:@1]&&
                   [envelope[@"index"] isEqual:@(index)]&&[envelope[@"more"] isEqual:@(index<2)]&&
                   [envelope[@"rows"] isKindOfClass:[NSArray class]]&&[envelope[@"rows"] count]==24){
                    next=ZFLArchivePrependFixture(strongSelf.rows,envelope[@"rows"],strongSelf.dialog.identifier);
                }
                if(next){
                    strongSelf.rows=next;strongSelf.nextPage++;
                    NSMutableArray *pages=[strongSelf.metrics[@"pages"] mutableCopy];
                    [pages addObject:@{@"index":@(index),@"rows":@(next.count),@"native_ms":@(nativeMS),
                        @"completion_ms":@((ZFLDemoNow()-requested)*1000.0),@"rss_bytes":ZFLDemoRSS()}];
                    strongSelf.metrics[@"pages"]=pages;
                }else{
                    strongSelf.failed=YES;
                    strongSelf.metrics[@"failures"]=@([strongSelf.metrics[@"failures"] unsignedIntegerValue]+1);
                }
                [strongSelf saveMetrics];[strongSelf notify];
            });
        }
    });
}
- (void)close {
    self.closed=YES;self.generation++;self.loading=NO;self.rows=@[];
    if([self.metrics[@"result"] isEqual:@"RUNNING"])self.metrics[@"result"]=@"CANCELLED";
    self.progress=nil;
    self.metrics[@"closed"]=@YES;self.metrics[@"rows_after_close"]=@(self.rows.count);
    self.metrics[@"close_rss_bytes"]=ZFLDemoRSS();[self saveMetrics];
}
@end

// Narrow hooks called by the existing donor controller. Other backends
// retain exactly their existing behaviour.
BOOL ZFLPersonalIsBackend(id backend){return [backend isKindOfClass:[ZFLLiveBackend class]];}
BOOL ZFLPersonalCanSend(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)&&[backend canSendTo:dialog];}
BOOL ZFLPersonalCanAttach(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)&&[backend canAttachTo:dialog];}
void ZFLPersonalPickAttachment(id backend,NSString *dialog,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend pickAttachment:dialog presenter:presenter];}
void ZFLPersonalOpenMedia(id backend,NGMessage *message,UIViewController *presenter){
    if(ZFLPersonalIsBackend(backend)&&[message isKindOfClass:[ZFLLiveMessage class]])[backend openMedia:(ZFLLiveMessage*)message presenter:presenter];
}
void ZFLPersonalNotificationVisible(id backend,NSString *dialog,BOOL visible){if(ZFLPersonalIsBackend(backend))[backend notificationVisible:dialog visible:visible];}
void ZFLPersonalHistoryOpen(id backend,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend openHistory:dialog];}
void ZFLPersonalHistoryClose(id backend,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend closeHistory:dialog];}
BOOL ZFLPersonalHistoryCanLoad(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)&&[backend canLoadHistory:dialog];}
NSString *ZFLPersonalHistoryStatus(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)?[backend historyStatus:dialog]:nil;}
void ZFLPersonalHistoryLoad(id backend,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend olderHistory:dialog];}
BOOL ZFLPersonalHistoryCanRequestPhone(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)&&[backend canRequestPhoneHistory:dialog];}
void ZFLPersonalHistoryRequestPhone(id backend,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend requestPhoneHistory:dialog];}
BOOL ZFLArchiveDemoIsBackend(id backend){return [backend isKindOfClass:[ZFLArchiveDemoBackend class]];}
NSString *ZFLArchiveDemoStatus(id backend){
    if(!ZFLArchiveDemoIsBackend(backend))return nil;
    ZFLArchiveDemoBackend *b=backend;
    if(b.loading)return @"Loading older messages…";
    if(b.failed)return @"Load failed — tap Retry";
    if(b.nextPage>=3)return @"Start of synthetic history";
    return @"Synthetic only — scroll up for older messages";
}
BOOL ZFLArchiveDemoCanLoad(id backend){
    if(!ZFLArchiveDemoIsBackend(backend))return NO;
    ZFLArchiveDemoBackend *b=backend;
    return !b.loading&&!b.closed&&b.nextPage<3;
}
void ZFLArchiveDemoLoad(id backend){if(ZFLArchiveDemoIsBackend(backend))[backend requestOlder];}
void ZFLArchiveDemoClose(id backend){if(ZFLArchiveDemoIsBackend(backend))[backend close];}
void ZFLArchiveDemoAnchor(id backend,BOOL found,CGFloat error){
    if(!ZFLArchiveDemoIsBackend(backend))return;
    ZFLArchiveDemoBackend *b=backend;
    if(!b.instrumented)return;
    b.metrics[@"anchor_samples"]=@([b.metrics[@"anchor_samples"] unsignedIntegerValue]+1);
    if(!found||!isfinite(error))b.metrics[@"anchor_missing"]=@([b.metrics[@"anchor_missing"] unsignedIntegerValue]+1);
    else b.metrics[@"anchor_max_error_points"]=@(MAX([b.metrics[@"anchor_max_error_points"] doubleValue],fabs(error)));
    [b saveMetrics];
}

// Private diagnostic methods implemented by the pinned donor patch.
@interface NGChatViewController (ZFLDemoQualification)
- (BOOL)zflPrepareDemoAnchor;
- (void)zflLoadOlder;
@end

static void ZFLFinishDemo(ZFLArchiveDemoBackend *backend,NGChatViewController *chat,
    UINavigationController *nav,BOOL completed){
    if(backend.closed)return;
    BOOL ok=completed&&backend.nextPage==3&&backend.rows.count==72&&
        [backend.metrics[@"requests"] unsignedIntegerValue]==3&&
        [backend.metrics[@"suppressed"] unsignedIntegerValue]>=2&&
        [backend.metrics[@"failures"] unsignedIntegerValue]==0&&
        [backend.metrics[@"anchor_samples"] unsignedIntegerValue]==2&&
        [backend.metrics[@"anchor_missing"] unsignedIntegerValue]==0&&
        [backend.metrics[@"anchor_max_error_points"] doubleValue]<=2.0;
    for(NSUInteger i=0;ok&&i<backend.rows.count;i++){
        NGMessage *m=backend.rows[i];
        ok=[m.identifier isEqual:[NSString stringWithFormat:@"demo-%lu",(unsigned long)i+1]]&&
            [m.dialogIdentifier isEqual:backend.dialog.identifier];
    }
    backend.metrics[@"completed_rows"]=@(backend.rows.count);
    backend.metrics[@"result"]=ok?@"PASS":@"FAIL";
    backend.progress=nil;
    if(nav.topViewController==chat)[nav popViewControllerAnimated:NO];
    if(!backend.closed)[backend close];
    backend.metrics[@"finished_at"]=@([[NSDate date]timeIntervalSince1970]);
    backend.metrics[@"result"]=(ok&&backend.closed&&backend.rows.count==0)?@"PASS":@"FAIL";
    [backend saveMetrics];
}

// A one-shot local file, not a URL handler, socket or general command channel.
// Only the two synthetic operations are accepted. No session files are read.
static BOOL ZFLDiagnosticSessionEmpty(void){
    if([ZFLLiveBackend shared].active||[ZFLLiveBackend shared].hasSession)return NO;
    NSString *base=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
    if(!base)return NO;
    NSString *dir=[base stringByAppendingPathComponent:@"ZapFastSession"];
    struct stat st;
    if(lstat(dir.fileSystemRepresentation,&st)!=0)return NO;
    if(!S_ISDIR(st.st_mode))return NO;
    NSError *error=nil;
    NSArray *entries=[[NSFileManager defaultManager]contentsOfDirectoryAtPath:dir error:&error];
    return entries!=nil&&!error&&entries.count==0;
}
static NSDictionary *ZFLConsumeDiagnosticRequest(void){
    NSString *docs=[NSSearchPathForDirectoriesInDomains(NSDocumentDirectory,NSUserDomainMask,YES) firstObject];
    if(!docs)return nil;
    NSString *path=[docs stringByAppendingPathComponent:@"zfl-qualification-request.plist"];
    int fd=open(path.fileSystemRepresentation,O_RDONLY|O_NOFOLLOW|O_NONBLOCK);
    if(fd<0)return nil;
    struct stat st,atPath;
    uint8_t bytes[4096];ssize_t n=-1;
    BOOL valid=fstat(fd,&st)==0&&S_ISREG(st.st_mode)&&st.st_uid==getuid()&&
        (st.st_mode&0777)==0600&&st.st_nlink==1&&st.st_size>0&&st.st_size<=(off_t)sizeof(bytes);
    if(valid)n=read(fd,bytes,sizeof(bytes));
    valid=valid&&n==st.st_size&&lstat(path.fileSystemRepresentation,&atPath)==0&&
        st.st_dev==atPath.st_dev&&st.st_ino==atPath.st_ino;
    // Consume before executing. A failed unlink must not execute a request.
    if(valid)valid=unlink(path.fileSystemRepresentation)==0;
    close(fd);
    if(!valid)return nil;
    id req=[NSPropertyListSerialization propertyListWithData:[NSData dataWithBytes:bytes length:(NSUInteger)n]
        options:NSPropertyListImmutable format:NULL error:NULL];
    if(![req isKindOfClass:[NSDictionary class]]||[req count]!=4||
        ![req[@"schema"] isEqual:@1])return nil;
    NSString *nonce=req[@"nonce"],*mode=req[@"mode"];
    NSNumber *issued=req[@"issued_at"];
    if(![nonce isKindOfClass:[NSString class]]||nonce.length!=32||
        [nonce rangeOfCharacterFromSet:[[NSCharacterSet characterSetWithCharactersInString:@"0123456789abcdef"] invertedSet]].location!=NSNotFound||
        !([mode isEqual:@"paging"]||[mode isEqual:@"keychain"]||[mode isEqual:@"persist-create"]||[mode isEqual:@"persist-reopen"]||[mode isEqual:@"persist-recover"]||[mode isEqual:@"identity-lab-create"]||[mode isEqual:@"identity-lab-resume"]||ZFLRecoveryScenario(mode,NO)||ZFLRecoveryScenario(mode,YES))||
        ![issued isKindOfClass:[NSNumber class]]||
        CFGetTypeID((__bridge CFTypeRef)issued)==CFBooleanGetTypeID())return nil;
    double age=[[NSDate date]timeIntervalSince1970]-issued.doubleValue;
    if(!isfinite(age)||age<0||age>120||!ZFLDiagnosticSessionEmpty())return nil;
    return req;
}

#if ZFL_SSH_QUALIFICATION
// One bounded cold-start observation. No account operations or listener.
static BOOL ZFLSSHFinished=NO;
static BOOL ZFLSSHBegun=NO;
static id ZFLSSHBackgroundObserver=nil;
static NSTimeInterval ZFLSSHDeadline=0;
static void ZFLSSHFinish(void){
    ZFLSSHFinished=YES;
    if(ZFLSSHBackgroundObserver){
        [[NSNotificationCenter defaultCenter]removeObserver:ZFLSSHBackgroundObserver];
        ZFLSSHBackgroundObserver=nil;
    }
}
static BOOL ZFLSSHClaimNonce(NSString *docs,NSString *nonce){
    NSString *ledger=[docs stringByAppendingPathComponent:@"zfl-ssh-qualification-ledger"];
    if(mkdir(ledger.fileSystemRepresentation,0700)!=0&&errno!=EEXIST)return NO;
    int fd=open(ledger.fileSystemRepresentation,O_RDONLY|O_DIRECTORY|O_NOFOLLOW);
    if(fd<0)return NO;
    struct stat st;
    if(fstat(fd,&st)!=0||!S_ISDIR(st.st_mode)||st.st_uid!=getuid()||
       !zfl_ssh_private_mode(st.st_mode,0700)){close(fd);return NO;}
    DIR *dir=fdopendir(fd);
    if(!dir){close(fd);return NO;}
    BOOL valid=YES;
    size_t count=0;
    for(;;){
        errno=0;
        struct dirent *entry=readdir(dir);
        if(!entry){if(errno)valid=NO;break;}
        const char *name=entry->d_name;
        if(!strcmp(name,".")||!strcmp(name,".."))continue;
        if(++count>=ZFL_SSH_LEDGER_LIMIT||!zfl_ssh_request_valid("status",name,0)){valid=NO;break;}
        NSString *part=[NSString stringWithUTF8String:name];
        NSString *path=[ledger stringByAppendingPathComponent:part];
        if(lstat(path.fileSystemRepresentation,&st)!=0||
           !zfl_ssh_private_regular(&st,getuid())||st.st_size!=0){valid=NO;break;}
    }
    if(closedir(dir)!=0)valid=NO;
    return valid&&zfl_ssh_claim([ledger stringByAppendingPathComponent:nonce].fileSystemRepresentation,count)!=0;
}
static void ZFLSSHQualificationStatus(NSUInteger attempt){
    if(ZFLSSHFinished)return;
    if([NSProcessInfo processInfo].systemUptime>=ZFLSSHDeadline){ZFLSSHFinish();return;}
    if([UIApplication sharedApplication].applicationState!=UIApplicationStateActive){
        if(attempt<20)dispatch_after(dispatch_time(DISPATCH_TIME_NOW,NSEC_PER_SEC/4),dispatch_get_main_queue(),^{ZFLSSHQualificationStatus(attempt+1);});
        else ZFLSSHFinish();
        return;
    }
    ZFLSSHFinish();
    NSString *docs=[NSSearchPathForDirectoriesInDomains(NSDocumentDirectory,NSUserDomainMask,YES) firstObject];
    if(!docs)return;
    NSString *path=[docs stringByAppendingPathComponent:@"zfl-ssh-qualification-request.plist"];
    int fd=open(path.fileSystemRepresentation,O_RDONLY|O_NOFOLLOW|O_NONBLOCK);
    if(fd<0)return;
    struct stat st,atPath;
    uint8_t bytes[ZFL_SSH_REQUEST_LIMIT];ssize_t n=-1;
    BOOL valid=fstat(fd,&st)==0&&zfl_ssh_request_file(&st,getuid());
    if(valid)n=read(fd,bytes,sizeof(bytes));
    valid=valid&&n==st.st_size&&lstat(path.fileSystemRepresentation,&atPath)==0&&
        zfl_ssh_request_file(&atPath,getuid())&&st.st_size==atPath.st_size&&
        st.st_dev==atPath.st_dev&&st.st_ino==atPath.st_ino;
    if(valid)valid=unlink(path.fileSystemRepresentation)==0;
    close(fd);
    if(!valid)return;
    id req=[NSPropertyListSerialization propertyListWithData:[NSData dataWithBytes:bytes length:(NSUInteger)n]
        options:NSPropertyListImmutable format:NULL error:NULL];
    if(![req isKindOfClass:[NSDictionary class]]||[req count]!=4)return;
    id schema=req[@"schema"];
    if(!schema||CFGetTypeID((__bridge CFTypeRef)schema)!=CFNumberGetTypeID()||
       CFNumberIsFloatType((__bridge CFNumberRef)schema)||![schema isEqual:@1])return;
    NSString *mode=req[@"mode"],*nonce=req[@"nonce"];NSNumber *issued=req[@"issued_at"];
    if(![mode isKindOfClass:[NSString class]]||![nonce isKindOfClass:[NSString class]]||
       ![issued isKindOfClass:[NSNumber class]]||CFGetTypeID((__bridge CFTypeRef)issued)==CFBooleanGetTypeID())return;
    if(![mode isEqual:@"status"]||nonce.length!=32||[nonce rangeOfCharacterFromSet:
        [[NSCharacterSet characterSetWithCharactersInString:@"0123456789abcdef"] invertedSet]].location!=NSNotFound)return;
    double age=[[NSDate date]timeIntervalSince1970]-issued.doubleValue;
    if(!zfl_ssh_request_valid(mode.UTF8String,nonce.UTF8String,age))return;
    ZFLLiveBackend *b=[ZFLLiveBackend shared];
    if(!zfl_ssh_can_observe([UIApplication sharedApplication].applicationState==UIApplicationStateActive,b.active,b.hasSession,0)||
       !ZFLDiagnosticSessionEmpty())return;
    NSString *out=[docs stringByAppendingPathComponent:@"zfl-ssh-qualification-response.plist"];
    NSDictionary *response=@{@"schema":@1,@"mode":@"status",@"nonce":nonce,@"launch_pid":@(getpid()),
        @"observed_at":@([[NSDate date]timeIntervalSince1970]),@"result":@"PASS",@"engine_active":@NO,@"session_present":@NO,
        @"build":@"ZFL_SSH_QUALIFICATION_STATUS_V1"};
    NSData *encoded=[NSPropertyListSerialization dataWithPropertyList:response format:NSPropertyListXMLFormat_v1_0 options:0 error:NULL];
    if(!encoded||encoded.length>ZFL_SSH_REQUEST_LIMIT)return;
    // Refuse existing output before claiming a nonce; never overwrite it.
    struct stat outputState;
    if(lstat(out.fileSystemRepresentation,&outputState)==0||errno!=ENOENT)return;
    if(!ZFLSSHClaimNonce(docs,nonce))return;
    NSString *templatePath=[docs stringByAppendingPathComponent:@".zfl-ssh-response-XXXXXX"];
    char *temp=strdup(templatePath.fileSystemRepresentation);
    if(!temp)return;
    zfl_ssh_publish(out.fileSystemRepresentation,temp,encoded.bytes,encoded.length);
    free(temp);
}
static void ZFLSSHQualificationBegin(void){
    if(ZFLSSHBegun||ZFLSSHFinished)return;
    ZFLSSHBegun=YES;
    ZFLSSHDeadline=[NSProcessInfo processInfo].systemUptime+5.0;
    ZFLSSHBackgroundObserver=[[NSNotificationCenter defaultCenter]
        addObserverForName:UIApplicationDidEnterBackgroundNotification object:nil queue:[NSOperationQueue mainQueue]
        usingBlock:^(NSNotification *note){(void)note;ZFLSSHFinish();}];
    dispatch_async(dispatch_get_main_queue(), ^{ZFLSSHQualificationStatus(0);});
}
#endif

@interface ZFLAccount : UIViewController
@property(nonatomic,copy) NSDictionary *pendingDiagnostic;
- (void)runDiagnosticWhenVisible:(NSUInteger)attempt;
@end
@implementation ZFLAccount {
    UILabel *_label;
    UITextField *_phone;
    UIButton *_pair,*_resume,*_stop,*_demo,*_qualify,*_keytest,*_notifications;
    UISwitch *_direct;
    UILabel *_directLabel;
}
- (void)viewDidLoad {
    [super viewDidLoad];self.title=@"Account";self.view.backgroundColor=[UIColor whiteColor];
    _label=[[UILabel alloc]initWithFrame:CGRectZero];_label.numberOfLines=0;_label.font=[UIFont systemFontOfSize:15];[self.view addSubview:_label];
    _phone=[[UITextField alloc]initWithFrame:CGRectZero];_phone.borderStyle=UITextBorderStyleRoundedRect;
    _phone.placeholder=@"Country code + number (digits only)";_phone.keyboardType=UIKeyboardTypePhonePad;
    _phone.autocorrectionType=UITextAutocorrectionTypeNo;[self.view addSubview:_phone];
    _pair=[self button:@"Link new device" selector:@selector(pair)];
    _resume=[self button:@"Resume linked device" selector:@selector(resume)];
    _stop=[self button:@"Disconnect" selector:@selector(stop)];
    _demo=[self button:@"Offline history demo" selector:@selector(openArchiveDemo)];
    _qualify=[self button:@"Qualify offline history" selector:@selector(qualifyArchiveDemo)];
    _keytest=[self button:@"Test isolated Keychain item" selector:@selector(confirmKeychainFixture)];
    _notifications=[self button:@"Enable local notifications" selector:@selector(enableNotifications)];
    _direct=[[UISwitch alloc]initWithFrame:CGRectZero];[self.view addSubview:_direct];
    _directLabel=[[UILabel alloc]initWithFrame:CGRectZero];_directLabel.font=[UIFont systemFontOfSize:14];
    _directLabel.text=@"Enable chats and groups";[self.view addSubview:_directLabel];
    [[NSNotificationCenter defaultCenter]addObserver:self selector:@selector(refreshNotification:) name:StatusChanged object:nil];
    [self refresh];
}
- (UIButton*)button:(NSString*)title selector:(SEL)action {
    UIButton *b=[UIButton buttonWithType:UIButtonTypeSystem];[b setTitle:title forState:UIControlStateNormal];
    [b addTarget:self action:action forControlEvents:UIControlEventTouchUpInside];[self.view addSubview:b];return b;
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];CGFloat w=MAX(0,self.view.bounds.size.width-32);
    _label.frame=CGRectMake(16,12,w,146);_phone.frame=CGRectMake(16,166,w,38);
    _pair.frame=CGRectMake(16,212,w,44);_resume.frame=CGRectMake(16,258,w,44);_stop.frame=CGRectMake(16,304,w,44);
    _direct.frame=CGRectMake(16,362,51,31);_directLabel.frame=CGRectMake(78,362,MAX(0,w-62),31);
    _demo.frame=CGRectMake(16,405,w,44);
    _qualify.frame=CGRectMake(16,451,w,44);
    _keytest.frame=CGRectMake(16,497,w,44);
    _notifications.frame=CGRectMake(16,543,w,44);
}
- (void)refreshNotification:(NSNotification*)note { [self refresh]; }
- (void)refresh {
    ZFLLiveBackend *b=[ZFLLiveBackend shared];
    _label.text=[NSString stringWithFormat:@"Experimental native client. Self-chat or chats and groups.\nEligible messages saved locally; history may be partial.\n%@%@",b.status,b.code?[NSString stringWithFormat:@"\nCode: %@",b.code]:@""];
    _phone.enabled=!b.active&&!b.hasSession;_pair.enabled=_phone.enabled;_resume.enabled=!b.active&&b.hasSession;_stop.enabled=b.active;_direct.enabled=!b.active;_demo.enabled=!b.active;_qualify.enabled=!b.active;_keytest.enabled=!b.active;
}
- (void)enableNotifications {[[ZFLLiveBackend shared] requestNotificationPermission];}
- (void)pair {
    NSString *number=[_phone.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    NSCharacterSet *digits=[NSCharacterSet characterSetWithCharactersInString:@"0123456789"];
    if(number.length<8||number.length>15||[number hasPrefix:@"0"]||[number rangeOfCharacterFromSet:[digits invertedSet]].location!=NSNotFound){
        _label.text=@"Enter 8–15 digits including country code, without +.";return;
    }
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Link independent test client?"
        message:@"With chats and groups enabled, you can send text in existing individual chats and supported groups. Eligible phone history is saved locally. New live group messages are temporary. This unofficial client may affect your account. Continue only if authorized."
        preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [a addAction:[UIAlertAction actionWithTitle:@"Link" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
        self->_phone.text=@"";[self->_phone resignFirstResponder];[[ZFLLiveBackend shared] start:number direct:self->_direct.isOn];
    }]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)resume {
    BOOL direct=_direct.isOn;
    NSString *scope=direct?@"Chats and groups enabled. Eligible history is saved locally; new live group messages are temporary.":@"Self-chat only.";
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Resume linked device?"
        message:[scope stringByAppendingString:@"\nAutomatic reconnect is optional for this app run only, after verified shutdown. One network recovery attempt; foreground resume after clean stop. No automatic resend or new pairing. This unofficial client may affect your account."]
        preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [a addAction:[UIAlertAction actionWithTitle:@"Resume once" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
        [[ZFLLiveBackend shared] start:nil direct:direct foregroundReconnect:NO];
    }]];
    [a addAction:[UIAlertAction actionWithTitle:@"Resume + automatic reconnect" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
        [[ZFLLiveBackend shared] start:nil direct:direct foregroundReconnect:YES];
    }]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)openArchiveDemo {
    if([ZFLLiveBackend shared].active)return;
    ZFLArchiveDemoBackend *backend=[[ZFLArchiveDemoBackend alloc]init];
    NGChatViewController *chat=[[NGChatViewController alloc]initWithDialog:backend.dialog backend:backend];
    [self.navigationController pushViewController:chat animated:YES];
}
- (void)qualifyArchiveDemo {
    if([ZFLLiveBackend shared].active||self.navigationController.topViewController!=self)return;
    ZFLArchiveDemoBackend *backend=[[ZFLArchiveDemoBackend alloc]init];
    backend.instrumented=YES;backend.metrics[@"result"]=@"RUNNING";
    if(self.pendingDiagnostic)backend.metrics[@"request_nonce"]=self.pendingDiagnostic[@"nonce"];
    [backend saveMetrics];
    NGChatViewController *chat=[[NGChatViewController alloc]initWithDialog:backend.dialog backend:backend];
    UINavigationController *nav=self.navigationController;
    __weak ZFLArchiveDemoBackend *weakBackend=backend;
    __weak NGChatViewController *weakChat=chat;
    __weak UINavigationController *weakNav=nav;
    backend.progress=^{
        ZFLArchiveDemoBackend *b=weakBackend;
        if(!b||b.closed||b.loading)return;
        // Notification delivery and table reload finish before this step.
        dispatch_async(dispatch_get_main_queue(), ^{
            ZFLArchiveDemoBackend *b=weakBackend;
            NGChatViewController *vc=weakChat;
            UINavigationController *n=weakNav;
            if(!b||b.closed||b.loading)return;
            if(!vc||n.topViewController!=vc||b.failed){
                ZFLFinishDemo(b,vc,n,NO);return;
            }
            if(b.nextPage==3){
                [b requestOlder]; // exhausted request must be suppressed
                ZFLFinishDemo(b,vc,n,YES);return;
            }
            if(b.nextPage==0||![vc zflPrepareDemoAnchor]){
                ZFLFinishDemo(b,vc,n,NO);return;
            }
            [vc zflLoadOlder];
            [vc zflLoadOlder]; // concurrent duplicate must be suppressed
        });
    };
    [nav pushViewController:chat animated:NO];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,30*NSEC_PER_SEC),dispatch_get_main_queue(), ^{
        ZFLArchiveDemoBackend *b=weakBackend;
        if(b&&!b.closed)ZFLFinishDemo(b,weakChat,weakNav,NO);
    });
}
- (void)runDiagnosticWhenVisible:(NSUInteger)attempt {
    if(!self.pendingDiagnostic)return;
    if([UIApplication sharedApplication].applicationState!=UIApplicationStateActive||
       !self.view.window||self.navigationController.topViewController!=self){
        if(attempt<40){
            __weak ZFLAccount *weakSelf=self;
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW,NSEC_PER_SEC/4),dispatch_get_main_queue(), ^{
                [weakSelf runDiagnosticWhenVisible:attempt+1];
            });
        }else self.pendingDiagnostic=nil;
        return;
    }
    NSDictionary *req=self.pendingDiagnostic;
    double age=[[NSDate date]timeIntervalSince1970]-[req[@"issued_at"] doubleValue];
    if(!isfinite(age)||age<0||age>120||!ZFLDiagnosticSessionEmpty()){
        self.pendingDiagnostic=nil;return;
    }
    if([req[@"mode"] isEqual:@"paging"])[self qualifyArchiveDemo];
    else if([req[@"mode"] isEqual:@"keychain"]){
        // The SSH operator explicitly selects this separate request mode.
        NSMutableDictionary *report=[ZFLKeychainFixture() mutableCopy];
        report[@"request_nonce"]=req[@"nonce"];
        ZFLDemoSave(report,@"zfl-keychain-report.plist");
    }else if([req[@"mode"] isEqual:@"persist-create"]||[req[@"mode"] isEqual:@"persist-reopen"]){
        BOOL create=[req[@"mode"] isEqual:@"persist-create"];
        NSMutableDictionary *report=[ZFLPersistenceFixture(create,nil) mutableCopy];
        report[@"request_nonce"]=req[@"nonce"];
        ZFLDemoSave(report,create?@"zfl-persistence-create.plist":@"zfl-persistence-reopen.plist");
    }else if([req[@"mode"] isEqual:@"persist-recover"]){
        NSMutableDictionary *report=[ZFLPersistenceRecover(nil) mutableCopy];
        report[@"request_nonce"]=req[@"nonce"];
        ZFLDemoSave(report,@"zfl-persistence-recover.plist");
    }else if([req[@"mode"] isEqual:@"identity-lab-create"]||[req[@"mode"] isEqual:@"identity-lab-resume"]){
        if(![ZFLLiveBackend shared].active){
            BOOL create=[req[@"mode"] isEqual:@"identity-lab-create"];
            NSMutableDictionary *report=[ZFLIdentityLab(create) mutableCopy];
            report[@"request_nonce"]=req[@"nonce"];
            ZFLDemoSave(report,create?@"zfl-identity-lab-create.plist":@"zfl-identity-lab-resume.plist");
        }
    }else if(ZFLRecoveryScenario(req[@"mode"],NO)||ZFLRecoveryScenario(req[@"mode"],YES)){
        NSString *scenario=ZFLRecoveryScenario(req[@"mode"],NO);
        NSMutableDictionary *report=scenario?[ZFLPersistenceFixture(YES,scenario) mutableCopy]:[ZFLPersistenceRecover(ZFLRecoveryScenario(req[@"mode"],YES)) mutableCopy];
        report[@"request_nonce"]=req[@"nonce"];
        ZFLDemoSave(report,ZFLRecoveryReportName(req[@"mode"]));
    }
    self.pendingDiagnostic=nil;
}
- (void)confirmKeychainFixture {
    if([ZFLLiveBackend shared].active)return;
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Test isolated Keychain item?"
        message:@"Creates and removes a random diagnostic item under a separate service. No account or archive key is read. If cleanup fails, the synthetic item may remain."
        preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [a addAction:[UIAlertAction actionWithTitle:@"Run test" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action){
        if([ZFLLiveBackend shared].active)return;
        NSDictionary *report=ZFLKeychainFixture();
        ZFLDemoSave(report,@"zfl-keychain-report.plist");
        UIAlertController *result=[UIAlertController alertControllerWithTitle:@"Keychain diagnostic"
            message:report[@"result"] preferredStyle:UIAlertControllerStyleAlert];
        [result addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
        [self presentViewController:result animated:YES completion:nil];
    }]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)stop {[[ZFLLiveBackend shared] stop];}
- (void)dealloc {[[NSNotificationCenter defaultCenter]removeObserver:self];}
@end

id<NGMessagingBackend> ZFLApplicationBackend(void){return [ZFLLiveBackend shared];}
void ZFLAttachAccount(UITabBarController *tabs){
    ZFLAccount *account=[[ZFLAccount alloc]init];account.title=@"Account";
    UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:account];
    nav.tabBarItem=[[UITabBarItem alloc]initWithTitle:@"Account" image:nil tag:2];
    tabs.viewControllers=[tabs.viewControllers arrayByAddingObject:nav];
    NSDictionary *request=ZFLConsumeDiagnosticRequest();
#if ZFL_SSH_QUALIFICATION
    if(!request)ZFLSSHQualificationBegin();
#endif
    if(request){
        account.pendingDiagnostic=request;
        tabs.selectedViewController=nav;
        dispatch_async(dispatch_get_main_queue(), ^{[account runDiagnosticWhenVisible:0];});
    }
}
