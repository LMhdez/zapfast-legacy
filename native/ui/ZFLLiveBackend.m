#import <UIKit/UIKit.h>
#import <ImageIO/ImageIO.h>
#import <Photos/Photos.h>
#import <AVFoundation/AVFoundation.h>
#import <Security/Security.h>
#import <CommonCrypto/CommonDigest.h>
#import "NGMessagingBackend.h"
#import "NGDialog.h"
#import "NGMessage.h"
#import "NGMessageCell.h"
#import "NGChatViewController.h"
#import "NGTheme.h"
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"
#import "ZFLNavigationRailView.h"
#import "ZFLSplitViewController.h"
#import "ZFLMessageBubbleCell.h"
#import "ZFLRichComposerView.h"
#import "ZFLLoginLinkingViewController.h"
#import "ZFLAccountSwitcherPopover.h"
#import "ZFLMediaPickerViewController.h"
#import "ZFLCallsStageViewController.h"
#import "ZFLSettingsSplitViewController.h"
#import "ZFLAppLock.h"
#import "ZFLGiphy.h"
#import "ZFLStatePlaceholderView.h"
#import "ZFLAccountDetailViewController.h"
#import "ZFLCallsListController.h"
#import "ZFLSettingsDetailViewController.h"
#import "zfl_core.h"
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
#import <AudioToolbox/AudioToolbox.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <VideoToolbox/VideoToolbox.h>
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
extern int32_t zfl_live_session_status(const uint8_t*,uint32_t);
extern int32_t zfl_live_session_probe_json(const uint8_t*,uint32_t,uint8_t*,uint32_t,uint32_t*);

static NSString *ZFLSanitizedTelemetryToken(id value) {
    if (![value isKindOfClass:[NSString class]]) return nil;
    NSString *raw = (NSString *)value;
    if (!raw.length || [raw containsString:@"@"]) return nil;
    NSMutableString *out = [NSMutableString stringWithCapacity:48];
    NSUInteger digitRun = 0;
    for (NSUInteger i = 0; i < raw.length && out.length < 48; i++) {
        unichar c = [raw characterAtIndex:i];
        if (c >= '0' && c <= '9') {
            digitRun++;
            if (digitRun >= 6) return @"redacted_numeric";
            [out appendFormat:@"%C", c];
        } else {
            digitRun = 0;
            if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_') {
                [out appendFormat:@"%C", (unichar)tolower((int)c)];
            } else {
                [out appendString:@"_"];
            }
        }
    }
    return out.length ? [out copy] : nil;
}

static NSString *ZFLUserFriendlyFaultMessage(NSString *stage, NSString *cause, NSNumber *backoff) {
    if ([cause isEqual:@"pair_code_rate_overlimit"] || [cause isEqual:@"pair_code_bad_request_or_throttled"]) {
        if (backoff && backoff.unsignedLongValue > 0) {
            return [NSString stringWithFormat:@"Pairing rate-limited — wait %lus before retrying", backoff.unsignedLongValue];
        }
        return @"Pairing rate-limited or rejected — wait a moment before retrying";
    }
    if ([cause isEqual:@"pair_code_feature_not_available"]) {
        return @"Phone-number pairing unavailable for this account — check primary device";
    }
    if ([cause isEqual:@"pair_code_forbidden"] || [cause isEqual:@"pair_error"]) {
        return @"Pairing rejected or verification failed — request a new code";
    }
    if ([cause hasPrefix:@"logged_out_"] || [cause isEqual:@"unlinked"] || [cause isEqual:@"conflict_device_removed"]) {
        return @"Session unlinked or revoked — quarantine & reset session to link again";
    }
    if ([cause isEqual:@"client_outdated"] || [cause isEqual:@"connect_failure_client_outdated"]) {
        return @"Protocol version outdated — inspect build / update required";
    }
    if ([cause hasPrefix:@"temporary_ban_"]) {
        return @"Account temporarily restricted — wait before reconnecting";
    }
    if ([cause isEqual:@"auth_timeout"]) {
        return [stage isEqual:@"post_pair_reconnect"]
            ? @"Timed out during post-link reconnect — use Quarantine & Reset or inspect logs"
            : @"Pairing timed out before confirmation — request a new code";
    }
    if ([cause isEqual:@"qr_required_unpaired"]) {
        return @"Session incomplete (not paired) — tap Quarantine & Reset Session and link again";
    }
    if (cause.length) {
        return [NSString stringWithFormat:@"Connection failed (%@) — safe to retry", cause];
    }
    return @"Connection failed or unlinked — inspect linked devices";
}
extern int32_t zfl_live_mark_read(zfl_live*,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_save_contact(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_group_action(zfl_live*,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t,uint32_t,uint32_t);
extern int32_t zfl_live_create_group(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_message_action(zfl_live*,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_message_action_ex(zfl_live*,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_send_with_context(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_app_state_action(zfl_live*,const uint8_t*,uint32_t,uint32_t,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_app_state_action_ex(zfl_live*,const uint8_t*,uint32_t,uint32_t,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_vote_poll(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_forward_text(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_forward_text_ex(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_send_file_with_context(zfl_live*,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t,int32_t,int32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_set_presence_prefs(zfl_live*,uint32_t,uint32_t,uint32_t,uint32_t,uint32_t);
extern int32_t zfl_live_send_chatstate(zfl_live*,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_account_control(zfl_live*,uint32_t,const uint8_t*,uint32_t,uint32_t,uint32_t);
extern int32_t zfl_live_draft_set(const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_draft_get(const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_classify_image_route(const uint8_t*,uint32_t,uint32_t,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,uint32_t,uint32_t,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_pcm16_waveform(const int16_t*,uint32_t,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_sticker_collection_op(const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_batch_send_preflight(const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_batch_state_op(uint32_t,uint32_t,const uint8_t*,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_media_cache_op(uint32_t,const uint8_t*,uint32_t,uint32_t,uint64_t,uint64_t,uint64_t*);
extern int32_t zfl_live_cleanup_temp(const uint8_t*,uint32_t);
extern int32_t zfl_live_reconnect_gate(uint32_t,uint64_t,uint32_t,uint32_t,uint64_t*);
extern int32_t zfl_live_voice_recorder_op(uint32_t,uint32_t,uint32_t,const int16_t*,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_motion_photo_route(const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_call_start(zfl_live*,const uint8_t*,uint32_t,uint32_t,uint32_t);
extern int32_t zfl_live_call_action(zfl_live*,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_call_action_ex(zfl_live*,uint32_t,const uint8_t*,uint32_t,uint32_t,uint64_t);
extern int32_t zfl_live_call_link_op(zfl_live*,uint32_t,const uint8_t*,uint32_t,uint32_t,uint32_t);
extern int32_t zfl_live_call_state(zfl_live*,uint32_t*,uint32_t*,uint32_t*);
extern int32_t zfl_live_call_history(zfl_live*,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_voip_push_pcm(zfl_live*,const int16_t*,uint32_t);
extern int32_t zfl_live_voip_pull_pcm(zfl_live*,int16_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_voip_push_opus(zfl_live*,const uint8_t*,uint32_t);
extern int32_t zfl_live_voip_pull_opus(zfl_live*,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_voip_pull_opus_ex(zfl_live*,uint8_t*,uint32_t,uint32_t*,uint64_t*);
extern int32_t zfl_live_voip_push_video(zfl_live*,const uint8_t*,uint32_t);
extern int32_t zfl_live_voip_push_video_ex(zfl_live*,const uint8_t*,uint32_t,uint32_t,uint64_t);
extern int32_t zfl_live_voip_pull_video(zfl_live*,uint8_t*,uint32_t,uint32_t*,uint32_t*);
extern int32_t zfl_live_voip_pull_video_ex(zfl_live*,uint8_t*,uint32_t,uint32_t*,uint32_t*,uint32_t*,uint64_t*,uint32_t*);
extern int32_t zfl_live_voip_pull_video_v2(zfl_live*,uint8_t*,uint32_t,uint32_t*,uint32_t*,uint32_t*,uint64_t*,uint32_t*,uint64_t*);
extern void *zfl_voip_opus_encoder_create(int,int);
extern int32_t zfl_voip_opus_encode(void*,const int16_t*,int,uint8_t*,int32_t);
extern void *zfl_voip_opus_decoder_create(int,int);
extern int32_t zfl_voip_opus_decode(void*,const uint8_t*,int32_t,int16_t*,int);
extern void zfl_voip_opus_destroy(void*,void*);
extern int zfl_pcm16_to_ogg_opus(const int16_t*,size_t,int,const char*);
extern int zfl_h264_annexb_to_avcc(const uint8_t*,size_t,uint8_t*,size_t,size_t*,uint8_t*,size_t,size_t*,uint8_t*,size_t,size_t*,uint32_t*);
extern int zfl_avcc_to_annexb(const uint8_t*,size_t,const uint8_t*,size_t,const uint8_t*,size_t,uint8_t*,size_t,size_t*);
extern int32_t zfl_history_fixture(uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_archive_page_fixture(uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_archive_demo_page(uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_archive_persistence_fixture(const uint8_t*,uint32_t,const uint8_t*,const uint8_t*,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_archive_identity_lab(const uint8_t*,uint32_t,const uint8_t*,const uint8_t*,uint32_t);

typedef struct zfl_personal_archive zfl_personal_archive;
extern int32_t zfl_personal_archive_open(const uint8_t*,uint32_t,const uint8_t*,const uint8_t*,const uint8_t*,uint32_t,uint32_t,zfl_personal_archive**);
extern int32_t zfl_personal_archive_append(zfl_personal_archive*,const uint8_t*,uint32_t,const uint8_t*);
extern int32_t zfl_personal_archive_mutate(zfl_personal_archive*,const uint8_t*,uint32_t,const uint8_t*);
extern int32_t zfl_personal_archive_page(zfl_personal_archive*,const uint8_t*,uint32_t,int64_t,int64_t,int64_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_personal_archive_close(zfl_personal_archive**);
extern int32_t zfl_personal_archive_dialogs(zfl_personal_archive*,int64_t,int64_t,int64_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_personal_archive_search(zfl_personal_archive*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,int64_t,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_personal_archive_search_ex(zfl_personal_archive*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,int64_t,int64_t,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_export_chat(zfl_personal_archive*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern uintptr_t zfl_live_retain_core_ffi(uint32_t);
extern int32_t zfl_live_set_proxy(const uint8_t*,uint32_t);
extern int32_t zfl_live_fetch_link_preview(const uint8_t*,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_export_start(zfl_personal_archive*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t,const uint8_t*,uint32_t,uint64_t*);
extern int32_t zfl_live_export_poll(uint64_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_live_export_cancel(uint64_t);
extern int32_t zfl_live_export_discard(uint64_t);
extern int32_t zfl_live_create_poll(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_privacy_op(zfl_live*,const uint8_t*,uint32_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t);
extern int32_t zfl_live_lookup_picture(zfl_live*,const uint8_t*,uint32_t,uint32_t);
extern int32_t zfl_live_set_chat_ephemeral(zfl_live*,const uint8_t*,uint32_t,uint32_t);
#import "ZFLCoreBridge.h"
#import "ZFLChatFilterBar.h"
#import "ZFLLabelsViewController.h"
#import "ZFLPinBannerView.h"
#import "ZFLConversationInfoController.h"
#import "ZFLRichMessageCards.h"
#import "ZFLVoiceBarView.h"
#import "ZFLStagingStripView.h"
#import "ZFLImageCropEditorController.h"
#import "ZFLMediaViewerController.h"
#import "ZFLCallBannerView.h"
#import "ZFLStickerImporter.h"
extern int32_t zfl_personal_archive_aux_put(zfl_personal_archive*,int64_t,const uint8_t*,uint32_t,const uint8_t*,uint32_t,int64_t);
extern int32_t zfl_personal_archive_aux_get(zfl_personal_archive*,int64_t,const uint8_t*,uint32_t,uint8_t*,uint32_t,uint32_t*);
extern int32_t zfl_personal_archive_aux_page(zfl_personal_archive*,int64_t,int64_t,uint32_t,uint8_t*,uint32_t,uint32_t*);
static zfl_personal_archive *ZFLPersonalOpenForSlot(NSString *account,NSString *slotId,BOOL forceReadOnly,BOOL *openedReadOnly);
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
    self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(close)];
    self.title=self.animation?@"Sticker":@"Audio";
    [[NSNotificationCenter defaultCenter]addObserver:self selector:@selector(close) name:UIApplicationDidEnterBackgroundNotification object:nil];
    [[NSNotificationCenter defaultCenter]addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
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
    [self applyTheme];
}
- (void)applyTheme {
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor=p.windowColor;
    _time.textColor=p.textColor;
    _slider.minimumTrackTintColor=p.accentColor;
    [_play setTitleColor:p.accentColor forState:UIControlStateNormal];
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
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
static bool ZFLSystemRandom(uint8_t *out,size_t n) {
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
static NSString *ZFLArchiveKeychainServiceForSlot(NSString *slotId) {
    if(!slotId.length||[slotId isEqualToString:@"primary"])return @"com.lmhdez.zapfast-legacy.archive.v1";
    return [NSString stringWithFormat:@"com.lmhdez.zapfast-legacy.archive.%@.v1",slotId];
}
static OSStatus ZFLArchiveKeychainAcquireForSlot(NSData *archiveID,NSString *slotId,BOOL createNew,uint8_t *out) {
    NSString *svc=ZFLArchiveKeychainServiceForSlot(slotId);
    return ZFLArchiveKeyAcquire(archiveID,createNew,
        ^OSStatus(NSData *a,uint8_t *k){return ZFLKeyReadForService(a,svc,k);},
        ^OSStatus(NSData *a,const uint8_t *k){return ZFLKeyAddForService(a,svc,k);},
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
@property(nonatomic,copy) NSDictionary *rich;
@property(nonatomic,copy) NSDictionary *context;
@property(nonatomic,strong) NSMutableDictionary *reactions;
@property(nonatomic,strong) NSMutableDictionary<NSString*,NSString*> *reactionActors;
@property(nonatomic,copy) NSDictionary *exportPlan;
@property(nonatomic,copy) NSString *renderRoute;
@property(nonatomic,assign) BOOL edited;
@property(nonatomic,assign) BOOL revoked;
@property(nonatomic,assign) BOOL pinned;
@property(nonatomic,assign) BOOL starred;
@property(nonatomic,assign) BOOL viewOnce;
@property(nonatomic,assign) BOOL isForwarded;
@property(nonatomic,copy) NSArray<NSNumber*> *myPollVotes;
@property(nonatomic,strong) NSMutableDictionary *pollTallies;
@property(nonatomic,strong) NSMutableDictionary<NSString*,NSArray<NSString*>*> *pollVoterChoices;
@property(nonatomic,assign) NSUInteger pollUnknownCount;
@property(nonatomic,copy) NSString *enrichedText;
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
    id cached=[PreviewCache() objectForKey:key];
    if(cached==(id)[NSNull null])return nil;
    UIImage *image=(UIImage*)cached;
    if(!image){
        image=m.thumbnail?DecodePreview(data):DrawWaveform(data);
        if(image&&image.CGImage)[PreviewCache() setObject:image forKey:key
            cost:CGImageGetBytesPerRow(image.CGImage)*CGImageGetHeight(image.CGImage)+data.length];
        else [PreviewCache() setObject:[NSNull null] forKey:key cost:64];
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
// submission/acceptance and own-device sync events must never inflate peer read rank.
static NSUInteger DeliveryRank(NSString *s) {
    if([s isEqual:@"Played event"])return 6;
    if([s isEqual:@"Read event"])return 5;
    if([s isEqual:@"Delivered"])return 4;
    if([s isEqual:@"Server rejected"])return 3;
    if([s isEqual:@"Server accepted"]||[s isEqual:@"Own delivery event"]||[s isEqual:@"Own read event"]||[s isEqual:@"Own played event"])return 2;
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
    if(m.revoked){
        NSString *rev=@"This message was deleted";
        return m.delivery.length ? [NSString stringWithFormat:@"%@\n%@",rev,m.delivery] : rev;
    }
    NSString *baseText=m.enrichedText.length?m.enrichedText:message.text;
    NSString *body=m.mediaReference?[baseText stringByAppendingString:@"\nTap to open attachment"]:baseText;
    if(m.viewOnce&&![body containsString:@"View-once"]){
        body=@"[View-once message — protected content not cached]";
    }
    NSMutableArray *parts=[NSMutableArray array];
    if(m.context){
        if([m.context[@"forwarded"] boolValue]||[m.context[@"forward_score"] integerValue]>0)
            [parts addObject:@"Forwarded"];
        if([m.context[@"reply_to_id"] isKindOfClass:[NSString class]]){
            NSString *snip=[m.context[@"quoted_text"] isKindOfClass:[NSString class]]?m.context[@"quoted_text"]:@"";
            [parts addObject:snip.length?[NSString stringWithFormat:@"Reply to: %@",snip]:[NSString stringWithFormat:@"Reply to %@",m.context[@"reply_to_id"]]];
        }
        if([m.context[@"mentions"] isKindOfClass:[NSArray class]]&&[m.context[@"mentions"] count]>0)
            [parts addObject:[NSString stringWithFormat:@"Mentions: %@",[(NSArray*)m.context[@"mentions"] componentsJoinedByString:@", "]]];
    }
    if(body.length)[parts addObject:body];
    if(m.rich){
        NSString *rk=[m.rich[@"kind"] isKindOfClass:[NSString class]]?m.rich[@"kind"]:@"";
        if([rk isEqual:@"link_preview"]){
            NSString *u=[m.rich[@"url"] isKindOfClass:[NSString class]]?m.rich[@"url"]:@"";
            NSString *t=[m.rich[@"title"] isKindOfClass:[NSString class]]?m.rich[@"title"]:@"";
            NSString *d=[m.rich[@"description"] isKindOfClass:[NSString class]]?m.rich[@"description"]:@"";
            if(t.length||d.length||u.length){
                NSMutableString *lp=[NSMutableString stringWithFormat:@"Link: %@",t.length?t:(u.length?u:@"Preview")];
                if(d.length)[lp appendFormat:@"\n%@",d];
                if(u.length&&t.length)[lp appendFormat:@" (%@)",u];
                [parts addObject:lp];
            }
        }else if([rk isEqual:@"location"]||[rk isEqual:@"live_location"]){
            NSString *nm=[m.rich[@"name"] isKindOfClass:[NSString class]]?m.rich[@"name"]:@"Location";
            [parts addObject:[NSString stringWithFormat:@"%@ (%.4f, %.4f)%@",nm,[m.rich[@"lat"] doubleValue],[m.rich[@"lon"] doubleValue],[rk isEqual:@"live_location"]?@" · Live":@""]];
        }else if([rk isEqual:@"contact"]||[rk isEqual:@"contacts_array"]){
            NSString *dn=[m.rich[@"display_name"] isKindOfClass:[NSString class]]?m.rich[@"display_name"]:@"Contact vCard";
            [parts addObject:[NSString stringWithFormat:@"Contact: %@",dn]];
        }else if([rk isEqual:@"poll"]){
            NSString *q=[m.rich[@"question"] isKindOfClass:[NSString class]]?m.rich[@"question"]:@"Poll";
            NSMutableString *ps=[NSMutableString stringWithFormat:@"Poll: %@ (tap to vote)",q];
            NSArray *opts=[m.rich[@"options"] isKindOfClass:[NSArray class]]?m.rich[@"options"]:nil;
            for(NSDictionary *opt in opts){
                if(![opt isKindOfClass:[NSDictionary class]])continue;
                NSString *oname=[opt[@"name"] isKindOfClass:[NSString class]]?opt[@"name"]:@"Option";
                [ps appendFormat:@"\n• %@",oname];
            }
            [parts addObject:ps];
        }else if([rk hasPrefix:@"interactive"]){
            NSString *ib=[m.rich[@"body"] isKindOfClass:[NSString class]]?m.rich[@"body"]:@"Interactive card";
            NSArray *btns=[m.rich[@"buttons"] isKindOfClass:[NSArray class]]?m.rich[@"buttons"]:nil;
            NSMutableArray *labels=[NSMutableArray array];
            for(id btn in btns){
                if([btn isKindOfClass:[NSDictionary class]]){
                    NSString *bt=[btn[@"title"] isKindOfClass:[NSString class]]?btn[@"title"]:([btn[@"label"] isKindOfClass:[NSString class]]?btn[@"label"]:nil);
                    if(bt.length)[labels addObject:bt];
                }else if([btn isKindOfClass:[NSString class]]&&[btn length])[labels addObject:btn];
            }
            if(labels.count)[parts addObject:[NSString stringWithFormat:@"%@ [%@]",ib,[labels componentsJoinedByString:@" | "]]];
            else [parts addObject:ib];
        }
    }
    if([m.renderRoute isEqual:@"lottie_fallback_placeholder"]||[m.renderRoute isEqual:@"unsupported_lottie_placeholder"])
        [parts addObject:@"Lottie sticker (static/text fallback)"];
    if(m.exportPlan&&[m.exportPlan[@"page_count"] unsignedIntegerValue]>0)
        [parts addObject:[NSString stringWithFormat:@"Pages: %@",m.exportPlan[@"page_count"]]];
    NSMutableArray *flags=[NSMutableArray array];
    if(m.edited)[flags addObject:@"edited"];
    if(m.starred)[flags addObject:@"starred"];
    if(m.pinned)[flags addObject:@"pinned"];
    if(m.reactions.count){
        NSMutableArray *rs=[NSMutableArray array];
        for(NSString *em in m.reactions)[rs addObject:[NSString stringWithFormat:@"%@ %@",em,m.reactions[em]]];
        [flags addObject:[rs componentsJoinedByString:@" · "]];
    }
    if(flags.count)[parts addObject:[flags componentsJoinedByString:@" · "]];
    NSString *full=parts.count?[parts componentsJoinedByString:@"\n"]:(body?:@"");
    if(m.participant.length&&!m.isOutgoing){
        NSString *label=[m.participant hasSuffix:@"@lid"]?[NSString stringWithFormat:@"Participant %@",m.participant]:
            [@"+" stringByAppendingString:[[m.participant componentsSeparatedByString:@"@"] firstObject]];
        if(m.senderName.length)label=[NSString stringWithFormat:@"%@ · %@",m.senderName,label];
        full=[NSString stringWithFormat:@"%@\n%@",label,full];
    }
    return m.delivery.length ? [NSString stringWithFormat:@"%@\n%@",full,m.delivery] : full;
}

NSString *ZFLAccessibleMessageText(NGMessage *message) {
    if([message isKindOfClass:[ZFLLiveMessage class]]){
        ZFLLiveMessage *live=(ZFLLiveMessage*)message;
        if(live.viewOnce)return @"View-once message. Content hidden.";
        if(live.revoked)return @"This message was deleted.";
    }
    return ZFLDisplayText(message);
}

// Rendering must not construct the application backend: the startup presentation
// contract configures a cell while the singleton's dispatch_once is still active.
// Publish a non-owning delegate only after init returns; offline fixtures use nil.
static __weak id<ZFLRichCardActionDelegate> ZFLPublishedRichCardDelegate;

ZFLMessageBubbleViewModel *ZFLBubbleViewModelForMessage(NGMessage *message) {
    ZFLMessageBubbleViewModel *vm=[[ZFLMessageBubbleViewModel alloc]init];
    if(!message)return vm;
    vm.messageId=message.identifier?:@"";
    vm.outgoing=message.isOutgoing;
    NSTimeInterval ts=[message.date timeIntervalSince1970];
    if(isfinite(ts)&&ts>1.0){
        static NSDateFormatter *timeFmt;
        static dispatch_once_t once;
        dispatch_once(&once,^{
            timeFmt=[[NSDateFormatter alloc]init];
            timeFmt.dateFormat=@"HH:mm";
        });
        vm.timestampText=[timeFmt stringFromDate:message.date]?:@"";
    }else{
        vm.timestampText=@"";
    }
    NSString *displayBody=ZFLDisplayText(message)?:@"";
    vm.bodyText=displayBody;
    NSData *utf8=[displayBody dataUsingEncoding:NSUTF8StringEncoding];
    if(utf8.length>0&&utf8.length<=65536){
        vm.rtl=(zfl_core_message_is_rtl(utf8.bytes,(uint32_t)utf8.length)==1);
        uint8_t mbuf[16384];uint32_t mlen=0;
        if(zfl_core_parse_markup_json(utf8.bytes,(uint32_t)utf8.length,mbuf,sizeof(mbuf),&mlen)==0&&mlen>0&&mlen<=sizeof(mbuf)){
            id spans=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:mbuf length:mlen] options:0 error:nil];
            if([spans isKindOfClass:[NSArray class]])vm.markupSpans=spans;
        }
    }
    if([message isKindOfClass:[ZFLLiveMessage class]]){
        ZFLLiveMessage *m=(ZFLLiveMessage*)message;
        vm.edited=m.edited;
        vm.pinned=m.pinned;
        vm.starred=m.starred;
        vm.forwarded=m.isForwarded||[m.context[@"forwarded"] boolValue];
        if(!m.isOutgoing&&(m.senderName.length||m.participant.length)){
            vm.showSenderHeader=YES;
            vm.senderName=m.senderName.length?m.senderName:m.participant;
            vm.senderColor=[ZFLThemeManager sharedManager].currentPalette.accentColor;
        }
        if([m.context[@"reply_to_id"] isKindOfClass:[NSString class]]){
            vm.quotedAuthor=[m.context[@"reply_participant"] isKindOfClass:[NSString class]]?m.context[@"reply_participant"]:@"Reply";
            vm.quotedPreview=[m.context[@"quoted_text"] isKindOfClass:[NSString class]]?m.context[@"quoted_text"]:m.context[@"reply_to_id"];
        }
        if(m.reactions.count){
            NSMutableArray *chips=[NSMutableArray arrayWithCapacity:m.reactions.count];
            for(NSString *em in m.reactions){
                [chips addObject:@{@"emoji":em,@"count":m.reactions[em],@"mine":@NO}];
            }
            vm.reactionChips=chips;
        }
        if(m.isOutgoing&&m.delivery.length){
            if([m.delivery isEqualToString:@"Played event"])vm.receiptState=ZFLReceiptVisualPlayed;
            else if([m.delivery isEqualToString:@"Read event"])vm.receiptState=ZFLReceiptVisualRead;
            else if([m.delivery isEqualToString:@"Delivered"])vm.receiptState=ZFLReceiptVisualDelivered;
            else if([m.delivery hasPrefix:@"Server accepted"]||[m.delivery hasPrefix:@"Own "])vm.receiptState=ZFLReceiptVisualSent;
            else if([m.delivery hasPrefix:@"Submitted"])vm.receiptState=ZFLReceiptVisualPending;
        }
        id<ZFLRichCardActionDelegate> cardDel = ZFLPublishedRichCardDelegate;
        if (m.rich) {
            NSMutableDictionary *richCopy = [m.rich mutableCopy];
            if (m.pollTallies.count) richCopy[@"votes"] = [m.pollTallies copy];
            vm.customRichCardView = [ZFLRichMessageCards cardViewForRichPayload:richCopy
                                                                     messageId:(m.identifier ?: @"")
                                                                      outgoing:m.isOutgoing
                                                                      maxWidth:ZFLMetricCardWidth
                                                                      delegate:cardDel];
        } else if ([m.mediaKind isEqualToString:@"audio"] || [m.mediaKind isEqualToString:@"ptt"] || m.waveform.length > 0) {
            NSMutableArray *samples = [NSMutableArray array];
            if (m.waveform.length > 0) {
                const uint8_t *wb = (const uint8_t *)m.waveform.bytes;
                NSUInteger count = MIN((NSUInteger)64, m.waveform.length);
                for (NSUInteger i = 0; i < count; i++) {
                    [samples addObject:@((double)wb[i] / 255.0)];
                }
            }
            NSTimeInterval dur = [m.mediaReference[@"duration"] doubleValue];
            vm.customRichCardView = [ZFLRichMessageCards pttWaveformCardWithSamples:(samples.count ? samples : nil)
                                                                           duration:dur
                                                                            playing:NO
                                                                          speedRate:1.0f
                                                                           progress:0.0f
                                                                          messageId:(m.identifier ?: @"")
                                                                           outgoing:m.isOutgoing
                                                                           maxWidth:ZFLMetricCardWidth
                                                                           delegate:cardDel];
        } else if ([m.mediaKind isEqualToString:@"file"] || [m.mediaKind isEqualToString:@"document"]) {
            NSString *fn = [m.mediaReference[@"filename"] isKindOfClass:[NSString class]] ? m.mediaReference[@"filename"] :
                ([m.exportPlan[@"filename"] isKindOfClass:[NSString class]] ? m.exportPlan[@"filename"] : @"Document");
            uint64_t sz = (uint64_t)[m.mediaReference[@"file_length"] unsignedLongLongValue];
            NSUInteger pages = [m.exportPlan[@"page_count"] unsignedIntegerValue];
            vm.customRichCardView = [ZFLRichMessageCards documentCardWithFilename:fn
                                                                             size:sz
                                                                        pageCount:pages
                                                                        messageId:(m.identifier ?: @"")
                                                                         outgoing:m.isOutgoing
                                                                         maxWidth:ZFLMetricCardWidth
                                                                         delegate:cardDel];
        }
    }
    return vm;
}

@interface ZFLRailListController : UITableViewController <UISearchBarDelegate>
@property(nonatomic,copy) NSArray<NSDictionary *> * (^loadRows)(void);
@property(nonatomic,copy) void (^openRow)(NSDictionary *);
@property(nonatomic,copy) NSString *emptyMessage;
@property(nonatomic,copy) NSString *emptySubtitle;
@property(nonatomic) ZFLPlaceholderKind emptyKind;
@property(nonatomic) BOOL searchable;
@end

@implementation ZFLRailListController {
    NSArray<NSDictionary *> *_rows;
    UISearchBar *_railSearch;
    ZFLStatePlaceholderView *_placeholder;
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.tableView.rowHeight=68;
    self.tableView.tableFooterView=[[UIView alloc] initWithFrame:CGRectZero];
    _placeholder=[[ZFLStatePlaceholderView alloc] initWithFrame:CGRectZero];
    if(self.searchable){
        _railSearch=[[UISearchBar alloc] initWithFrame:CGRectMake(0,0,320,44)];
        _railSearch.placeholder=@"Search by name";
        _railSearch.accessibilityLabel=@"Search chats by name";
        _railSearch.delegate=self;
        self.tableView.tableHeaderView=_railSearch;
    }
    self.refreshControl=[[UIRefreshControl alloc] init];
    [self.refreshControl addTarget:self action:@selector(reloadRows) forControlEvents:UIControlEventValueChanged];
    [self applyTheme];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(backendChanged:)
        name:Changed object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme)
        name:ZFLThemeDidChangeNotification object:nil];
}
- (void)dealloc { [[NSNotificationCenter defaultCenter] removeObserver:self]; }
- (void)applyTheme {
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor=p.panelColor;
    self.refreshControl.tintColor=p.accentColor;
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    [[ZFLThemeManager sharedManager] applyThemeToSearchBar:_railSearch];
    [[ZFLThemeManager sharedManager] applyThemeToTableView:self.tableView grouped:NO empty:(_rows.count==0)];
    [_placeholder applyTheme];
    [self.tableView reloadData];
}
- (void)backendChanged:(NSNotification*)note { if(self.view.window)[self reloadRows]; }
- (void)viewWillAppear:(BOOL)animated { [super viewWillAppear:animated]; [self applyTheme]; [self reloadRows]; }
- (void)reloadRows {
    _rows=self.loadRows ? self.loadRows() : @[];
    NSString *query=[_railSearch.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    if(query.length){
        _rows=[_rows filteredArrayUsingPredicate:[NSPredicate predicateWithBlock:^BOOL(NSDictionary *row,NSDictionary *bindings){
            return [row[@"title"] rangeOfString:query options:NSCaseInsensitiveSearch|NSDiacriticInsensitiveSearch].location!=NSNotFound;
        }]];
    }
    BOOL empty=(_rows.count==0);
    [_placeholder configureWithKind:self.emptyKind
                              title:self.emptyMessage.length?self.emptyMessage:@"Nothing here yet"
                           subtitle:self.emptySubtitle
                        actionTitle:nil
                           onAction:nil];
    self.tableView.backgroundView=empty?_placeholder:nil;
    [[ZFLThemeManager sharedManager] applyThemeToTableView:self.tableView grouped:NO empty:empty];
    [self.tableView reloadData];[self.refreshControl endRefreshing];
}
- (void)searchBar:(UISearchBar*)searchBar textDidChange:(NSString*)text { [self reloadRows]; }
- (void)searchBarSearchButtonClicked:(UISearchBar*)searchBar { [searchBar resignFirstResponder]; }
- (void)dismissList { [self.navigationController dismissViewControllerAnimated:YES completion:nil]; }
- (NSInteger)tableView:(UITableView*)table numberOfRowsInSection:(NSInteger)section { return (NSInteger)_rows.count; }
- (UITableViewCell*)tableView:(UITableView*)table cellForRowAtIndexPath:(NSIndexPath*)index {
    UITableViewCell *cell=[table dequeueReusableCellWithIdentifier:@"rail-row"];
    if(!cell)cell=[[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"rail-row"];
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:NO];
    NSDictionary *row=_rows[index.row];
    cell.textLabel.text=row[@"title"];
    cell.textLabel.textColor=p.textColor;
    cell.detailTextLabel.text=row[@"subtitle"];
    cell.detailTextLabel.textColor=p.secondaryColor;
    cell.tintColor=p.accentColor;
    cell.accessoryType=row[@"dialog"]&&self.openRow?UITableViewCellAccessoryDisclosureIndicator:UITableViewCellAccessoryNone;
    cell.selectionStyle=row[@"dialog"]&&self.openRow?UITableViewCellSelectionStyleDefault:UITableViewCellSelectionStyleNone;
    cell.accessibilityLabel=row[@"title"];
    cell.accessibilityValue=row[@"subtitle"];
    cell.accessibilityTraits=row[@"dialog"]&&self.openRow?UIAccessibilityTraitButton:UIAccessibilityTraitStaticText;
    return cell;
}
- (void)tableView:(UITableView*)table didSelectRowAtIndexPath:(NSIndexPath*)index {
    [table deselectRowAtIndexPath:index animated:YES];
    if(index.row<_rows.count&&_rows[index.row][@"dialog"]&&self.openRow)self.openRow(_rows[index.row]);
}
@end

@class ZFLCallViewController;
@class ZFLStickerViewController;
@class ZFLBatchComposerController;
@class ZFLControlsViewController;
@class ZFLSearchArchiveController;

@interface ZFLLiveBackend : NSObject <NGMessagingBackend,UIDocumentInteractionControllerDelegate,UIDocumentPickerDelegate,UIImagePickerControllerDelegate,UINavigationControllerDelegate,UIPopoverPresentationControllerDelegate,AVAudioRecorderDelegate,ZFLMediaPickerDelegate,ZFLAccountSwitcherDelegate,ZFLLoginLinkingDelegate,ZFLCallStageDelegate,ZFLNavigationRailDelegate,ZFLAccountDetailDelegate,ZFLCallsListDelegate,ZFLSettingsDetailDelegate>
@property(nonatomic,readonly) NSString *status;
@property(nonatomic,readonly) NSString *code;
@property(nonatomic,readonly) BOOL active;
@property(nonatomic,readonly) BOOL connected;
@property(nonatomic,readonly) BOOL hasSession;
@property(nonatomic,readonly) BOOL archiveReadOnly;
@property(nonatomic,assign) ZFLChatFilterChipKind activeFilterChip;
@property(nonatomic,copy,nullable) NSString *activeFilterLabelId;
@property(nonatomic,strong) NSMutableArray<NSDictionary*> *labelCatalog;
@property(nonatomic,strong) NSMutableDictionary<NSString*,NSMutableSet<NSString*>*> *chatLabelsByDialog;
@property(nonatomic,strong) NSMutableDictionary<NSString*,NSDictionary*> *pinStateByDialog;
@property(nonatomic,strong) NSMutableDictionary<NSString*,NSDictionary*> *groupMetaByDialog;
@property(nonatomic,strong) NSMutableDictionary<NSString*,NSDictionary*> *privacySnapshotDict;
@property(nonatomic,assign) BOOL privacyLoaded;
@property(nonatomic,assign) BOOL privacyFetchFailed;
@property(nonatomic,strong) NSMutableArray<NSDictionary*> *stagedAttachments;
@property(nonatomic,assign) float voiceSpeedRate;
@property(nonatomic,copy,nullable) NSString *activeVoiceDialogId;
@property(nonatomic,copy,nullable) NSString *activeVoiceMessageId;
@property(nonatomic,copy,nullable) NSString *activePinDialogId;
@property(nonatomic,strong,nullable) NSMutableDictionary<NSString*,NSString*> *clearedDraftsByDialog;
@property(nonatomic,strong,nullable) ZFLChatFilterBar *activeFilterBar;
@property(nonatomic,strong,nullable) ZFLPinBannerView *activePinBanner;
@property(nonatomic,strong,nullable) ZFLVoiceBarView *activeVoiceBar;
@property(nonatomic,strong,nullable) ZFLCallBannerView *activeCallBanner;
@property(nonatomic,strong,nullable) ZFLStagingStripView *activeStagingStrip;
@property(nonatomic,weak,nullable) UIViewController *activeEditPresenter;
@property(nonatomic,assign) NSUInteger activeEditStagedIndex;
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
- (void)handleMessageTap:(ZFLLiveMessage*)message presenter:(UIViewController*)presenter;
- (void)presentMessageMenu:(ZFLLiveMessage*)message dialog:(NSString*)dialog presenter:(UIViewController*)presenter;
- (void)presentDialogMenu:(NSString*)dialog presenter:(UIViewController*)presenter;
- (void)presentChatsMenuFrom:(UIViewController*)presenter;
- (void)presentNewChatFrom:(UIViewController*)presenter;
- (void)setReplyMessage:(ZFLLiveMessage*)message forDialog:(NSString*)dialog;
- (NSDictionary*)replyContextForDialog:(NSString*)dialog;
- (void)saveDraft:(NSString*)text forDialog:(NSString*)dialog;
- (void)loadDraftForDialog:(NSString*)dialog completion:(void(^)(NSString *draft))completion;
- (void)sendChatState:(uint32_t)state forDialog:(NSString*)dialog;
- (void)toggleVoiceRecordingForDialog:(NSString*)dialog presenter:(UIViewController*)presenter;
- (void)cancelVoiceRecordingForDialog:(NSString*)dialog;
- (BOOL)isVoiceRecordingForDialog:(NSString*)dialog;
- (void)openStickerPickerForDialog:(NSString*)dialog presenter:(UIViewController*)presenter;
- (void)openBatchComposerForDialog:(NSString*)dialog presenter:(UIViewController*)presenter;
- (void)presentControlsFrom:(UIViewController*)presenter;
- (void)presentSearchFrom:(UIViewController*)presenter dialog:(NSString*)dialog;
- (void)memoryWarning:(NSNotification*)note;
- (void)invalidateQueuedEngineActions;
- (void)searchArchiveQuery:(NSString*)query dialog:(NSString*)dialog completion:(void(^)(NSArray *rows))completion;
- (void)searchArchiveQuery:(NSString*)query dialog:(NSString*)dialog beforeTimestamp:(int64_t)beforeTimestamp beforeSeq:(int64_t)beforeSeq completion:(void(^)(NSDictionary *result))completion;
- (void)markDialogRead:(NSString*)dialog;
- (void)saveContactDialog:(NSString*)dialog name:(NSString*)name;
- (void)createGroupWithSubject:(NSString*)subject participants:(NSArray<NSString*>*)participants;
- (void)performGroupAction:(uint32_t)op dialog:(NSString*)dialog target:(NSString*)target text:(NSString*)text flag:(BOOL)flag;
- (void)performMessageOp:(uint32_t)op message:(ZFLLiveMessage*)message text:(NSString*)text;
- (void)forwardMessage:(ZFLLiveMessage*)message toDialog:(NSString*)dialog;
- (void)votePollMessage:(ZFLLiveMessage*)message optionHashes:(NSArray<NSString*>*)hashes;
- (void)performAppStateAction:(uint32_t)action dialog:(NSString*)dialog targetId:(NSString*)targetId fromMe:(BOOL)fromMe flag:(BOOL)flag text:(NSString*)text;
- (void)startCallToDialog:(NSString*)dialog video:(BOOL)video presenter:(UIViewController*)presenter;
- (int32_t)callAction:(uint32_t)op callId:(NSString*)callId flag:(BOOL)flag;
- (void)callLinkOp:(uint32_t)op link:(NSString*)link video:(BOOL)video presenter:(UIViewController*)presenter;
- (void)queryCallState:(uint32_t*)state muted:(uint32_t*)muted video:(uint32_t*)video;
- (uint64_t)currentCallGeneration;
- (NSArray<NSDictionary*>*)fetchCallHistory;
- (NSDictionary*)presencePreferences;
- (void)updatePresenceAlerts:(BOOL)alerts redacted:(BOOL)redacted typing:(BOOL)typing online:(BOOL)online readReceipts:(BOOL)readReceipts;
- (void)performAccountControl:(uint32_t)op text:(NSString*)text deviceId:(uint32_t)deviceId confirmed:(BOOL)confirmed;
- (NSDictionary*)accountProfileInfo;
- (NSArray<NSString*>*)activeDialogIdentifiers;
- (NSString*)supportDirectoryPath;
- (NSString*)archiveAccountKey;
- (void)openPersonalArchive:(id)account;
- (void)openPersonalArchiveReadOnly:(id)account;
- (zfl_live*)liveEngine;
- (uint32_t)ephemeralSecondsForDialog:(NSString*)dialog;
- (void)cancelActiveVoiceCapture;
- (NSString*)nextOpId;
- (void)flushDiagnostics;
- (NSArray<ZFLLiveMessage*>*)matchingMessagesDialog:(NSString*)dialog rawId:(NSString*)rawId participant:(NSString*)part;
- (NSString*)activeAccountSlotId;
- (NSArray<ZFLAccountSummaryItem*>*)accountSummaryItems;
- (BOOL)switchAccountToSlot:(NSString*)slotId;
- (NSString*)createNewAccountSlotWithLabel:(NSString*)label;
- (void)openAccountSwitcherFromBarItem:(UIBarButtonItem*)item presenter:(UIViewController*)presenter;
- (void)openLinkingWizardFrom:(UIViewController*)presenter;
- (void)applyProxyURL:(NSString*)proxyURL completion:(void(^)(BOOL ok, NSString *redactedOrError))completion;
- (void)fetchLinkPreviewForURL:(NSString*)url completion:(void(^)(NSDictionary *meta))completion;
- (NSString*)redactedDiagnosticSummary;
- (void)setProductSplitView:(ZFLSplitViewController*)splitView;
@end

@interface ZFLLiveBackend (ZFLParitySuite) <ZFLChatFilterBarDelegate,ZFLLabelsDelegate,ZFLPinBannerViewDelegate,ZFLConversationInfoDelegate,ZFLRichCardActionDelegate,ZFLVoiceBarDelegate,ZFLStagingStripDelegate,ZFLImageCropEditorDelegate,ZFLCallBannerDelegate>
- (void)createPollInDialog:(NSString*)dialog title:(NSString*)title options:(NSArray<NSString*>*)options selectableCount:(uint32_t)selectableCount;
- (void)presentCreatePollForDialog:(NSString*)dialog presenter:(UIViewController*)presenter;
- (void)presentLabelsManagerForDialog:(nullable NSString*)dialog presenter:(UIViewController*)presenter;
- (void)presentConversationInfoForDialog:(NSString*)dialog presenter:(UIViewController*)presenter;
- (void)lookupPictureForDialog:(NSString*)dialog fullSize:(BOOL)fullSize;
- (void)setChatEphemeralSeconds:(uint32_t)seconds forDialog:(NSString*)dialog;
- (void)refreshPrivacySettings;
- (void)openTargetURL:(NSString*)rawTarget presenter:(UIViewController*)presenter;
- (NSArray<NGDialog*>*)filteredDialogs:(NSArray<NGDialog*>*)dialogs;
- (ZFLChatFilterBar*)ensuredFilterBar;
- (ZFLPinBannerView*)ensuredPinBannerForDialog:(NSString*)dialog;
- (ZFLStagingStripView*)ensuredStagingStrip;
- (void)pinMessage:(ZFLLiveMessage*)message inDialog:(NSString*)dialog;
- (void)copyTranscriptForDialog:(NSString*)dialog;
- (nullable NSString*)restoreLastDraftForDialog:(NSString*)dialog;
- (void)showVoiceBarForDialog:(NSString*)dialog messageId:(NSString*)messageId title:(NSString*)title playing:(BOOL)playing progress:(float)progress;
- (NSMutableArray<NSDictionary*>*)parityLabelCatalog;
- (NSMutableDictionary<NSString*,NSMutableSet<NSString*>*>*)parityChatLabels;
- (NSMutableDictionary<NSString*,NSDictionary*>*)parityPinStates;
- (NSMutableDictionary<NSString*,NSDictionary*>*)parityGroupMeta;
- (NSMutableArray<NSDictionary*>*)parityStaged;
- (NSDictionary<NSString*,NSString*>*)pinPreviewsForDialog:(NSString*)dialog pinnedIds:(NSArray<NSString*>*)pinnedIds;
@end

@interface ZFLCallViewController : UIViewController
@property(nonatomic,weak) ZFLLiveBackend *backend;
@property(nonatomic,copy) NSString *peerDisplay;
@property(nonatomic,copy) NSString *callId;
@property(nonatomic,assign) BOOL isVideoCall;
@property(nonatomic,assign) BOOL isIncoming;
- (void)switchCamera;
- (void)toggleSpeaker;
@end

@implementation ZFLLiveBackend {
    zfl_live *_engine;
    NSLock *_engineLock;
    uint64_t _engineGen;
    NSUInteger _inFlightActions;
    ZFLLifecycle _lifecycle;
    NSTimeInterval _networkRetryAt;
    ZFLAppLock *_appLock;
    ZFLGiphyRequest *_gifCatalogRequest;
    ZFLGiphyRequest *_gifDownload;
    __weak ZFLGifPreview *_gifPreview;
    NSString *_gifQuery;
    NSMutableArray *_gifResults;
    NSNumber *_gifOffset;
    NSUInteger _gifGeneration;

    UIViewController *_railChats;
    UINavigationController *_railChatDetail;

    BOOL _appLockUnlinkPending;
    NSString *_exportDialog;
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
    dispatch_queue_t _actionQueue;
    dispatch_queue_t _diagQueue;
    BOOL _diagDirty;
    BOOL _diagFlushScheduled;
    zfl_personal_archive *_archive;
    NSString *_archiveAccount;
    NSString *_currentAccountKey;
    NSUInteger _archiveGeneration;
    uint64_t _queuedActionGeneration;
    NSUInteger _archivePending;
    BOOL _archiveAccepting;
    BOOL _archiveReadOnly;
    uint64_t _reconnectGen;
    uint64_t _pairCodeEpoch;
    BOOL _privacyShowAlerts;
    BOOL _privacyRedactedAlerts;
    BOOL _privacyTyping;
    BOOL _privacyOnline;
    BOOL _privacyReadReceipts;
    BOOL _presencePending;
    NSMutableDictionary<NSString*,NSDictionary*> *_replyContext;
    NSMutableDictionary<NSString*,NSNumber*> *_ephemeralSeconds;
    NSMutableSet<NSString*> *_lockedDialogs;
    NSMutableSet<NSString*> *_mutedDialogs;
    NSMutableSet<NSString*> *_pinnedDialogs;
    NSMutableSet<NSString*> *_archivedDialogs;
    NSMutableSet<NSString*> *_blockedDialogs;
    NSMutableSet<NSString*> *_unknownPrivacyDialogs;
    NSMutableDictionary<NSString*,NSNumber*> *_confirmedTimers;
    uint64_t _opSeq;
    NSMutableDictionary<NSString*,NSDictionary*> *_pendingSendOps;
    NSMutableDictionary<NSString*,NSDictionary*> *_pendingAppStateOps;
    NSMutableDictionary<NSString*,NSDictionary*> *_presenceByDialog;
    NSMutableArray<NSDictionary*> *_callHistory;
    NSString *_currentCallID;
    NSString *_currentCallPeer;
    uint32_t _currentCallState;
    uint64_t _currentCallGen;
    BOOL _currentCallVideo;
    __weak ZFLCallViewController *_activeCallVC;
    NSDictionary *_accountProfileInfo;
    __weak UIViewController *_callLinkPresenter;
    AVAudioRecorder *_voiceRecorder;
    NSString *_voiceRecordDir;
    NSString *_voiceRecordWav;
    NSString *_voiceRecordDialog;
    NSTimeInterval _voiceRecordStart;
    NSUInteger _voiceRecordGen;
    BOOL _voiceCancelled;
    BOOL _voiceEncoding;
    NSString *_mediaToken;
    NSString *_mediaDirectory;
    NSString *_mediaPath;
    NSString *_mediaConverted;
    NSString *_exportTempDir;
    NSString *_mediaDisplayName;
    uint64_t _mediaReservedBytes;
    BOOL _mediaConverting;
    ZFLAttachmentPlayer *_mediaPlayer;
    BOOL _mediaAnimated;
    NSNumber *_mediaLength;
    double _mediaDuration;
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
    NSString *_activeAccountSlot;
    NSMutableArray<NSMutableDictionary*> *_accountSlots;
    NSMutableDictionary *_stagedAccountSlot;
    NSString *_pendingSwitchSlotId;
    NSDictionary *_coldStartInfo;
    BOOL _coldStartBootstrapped;
    BOOL _autoReconnectAuthorized;
    BOOL _hadLinkedSession;
    BOOL _serverUnlinked;
    BOOL _compactDensity;
    NSString *_wallpaperName;
    NSMutableDictionary<NSString*,NSString*> *_serverPrivacy;
    __weak ZFLLoginLinkingViewController *_activeLinkingVC;
    __weak ZFLMediaPickerViewController *_activePickerVC;
    NSString *_activePickerDialog;
    __weak ZFLSplitViewController *_activeSplitVC;
    __weak ZFLCallsStageViewController *_activeStageVC;
    __weak ZFLAccountDetailViewController *_activeAccountDetailVC;
    __weak ZFLCallsListController *_activeCallsVC;
    __weak ZFLSettingsSplitViewController *_settingsMasterVC;
    __weak ZFLSettingsDetailViewController *_settingsDetailVC;
    __weak ZFLRailListController *_activeRailListVC;
    uint64_t _activeExportJobId;
    dispatch_source_t _activeExportTimer;
    NSString *_proxyURLRedacted;
    __weak UINavigationController *_activeControlsNav;
}
+ (instancetype)shared {
    static ZFLLiveBackend *b;
    static dispatch_once_t once;
    dispatch_once(&once,^{
        b=[[self alloc]init];
        ZFLPublishedRichCardDelegate=(id<ZFLRichCardActionDelegate>)b;
    });
    return b;
}
- (NSString*)sessionDirectoryForSlot:(NSString*)slotId {
    NSString *base=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
    if(!base||!slotId.length)return nil;
    return [slotId isEqualToString:@"primary"]
        ?[base stringByAppendingPathComponent:@"ZapFastSession"]
        :[[[base stringByAppendingPathComponent:@"ZapFastAccounts"] stringByAppendingPathComponent:slotId] stringByAppendingPathComponent:@"ZapFastSession"];
}
- (NSString*)prefsPathForSlot:(NSString*)slotId {
    NSString *dir=[self sessionDirectoryForSlot:slotId];
    return dir.length?[dir stringByAppendingPathComponent:@"zfl-slot-prefs.plist"]:nil;
}
- (NSMutableDictionary*)readPrefsForSlot:(NSString*)slotId {
    NSString *path=[self prefsPathForSlot:slotId];
    NSDictionary *raw=path.length?[NSDictionary dictionaryWithContentsOfFile:path]:nil;
    return [raw isKindOfClass:[NSDictionary class]]?[raw mutableCopy]:[NSMutableDictionary dictionary];
}
- (void)saveCurrentSlotPrefs {
    NSString *slotId=_stagedAccountSlot?[_stagedAccountSlot[@"slot"] copy]:[self activeAccountSlotId];
    NSString *path=[self prefsPathForSlot:slotId];
    if(!path.length)return;
    NSMutableDictionary *prefs=[self readPrefsForSlot:slotId];
    prefs[@"direct_consent"]=@(_allowDirect);
    prefs[@"auto_connect"]=@(_autoReconnectAuthorized);
    prefs[@"had_linked_session"]=@(_hadLinkedSession);
    prefs[@"server_unlinked"]=@(_serverUnlinked);
    prefs[@"compact_density"]=@(_compactDensity);
    prefs[@"wallpaper"]=_wallpaperName?:@"Default";
    prefs[@"notifications_enabled"]=@(_privacyShowAlerts);
    prefs[@"notifications_preview"]=@(!_privacyRedactedAlerts);
    prefs[@"privacy_typing"]=@(_privacyTyping);
    prefs[@"privacy_online"]=@(_privacyOnline);
    prefs[@"privacy_read_receipts"]=@(_privacyReadReceipts);
    if(_serverPrivacy.count)prefs[@"server_privacy"]=[_serverPrivacy copy];
    if(_proxyURLRedacted.length)prefs[@"proxy_redacted"]=_proxyURLRedacted;
    else [prefs removeObjectForKey:@"proxy_redacted"];
    [prefs writeToFile:path atomically:YES];
}
- (void)applyPrefsForSlot:(NSString*)slotId {
    NSDictionary *prefs=[self readPrefsForSlot:slotId];
    _allowDirect=[prefs[@"direct_consent"] boolValue];
    _autoReconnectAuthorized=[prefs[@"auto_connect"] boolValue];
    _hadLinkedSession=[prefs[@"had_linked_session"] boolValue];
    _serverUnlinked=[prefs[@"server_unlinked"] boolValue];
    _compactDensity=[prefs[@"compact_density"] boolValue];
    _wallpaperName=[prefs[@"wallpaper"] isKindOfClass:[NSString class]]?[prefs[@"wallpaper"] copy]:@"Default";
    _privacyShowAlerts=prefs[@"notifications_enabled"]?[prefs[@"notifications_enabled"] boolValue]:YES;
    _privacyRedactedAlerts=prefs[@"notifications_preview"]?(![prefs[@"notifications_preview"] boolValue]):YES;
    _privacyTyping=prefs[@"privacy_typing"]?[prefs[@"privacy_typing"] boolValue]:YES;
    _privacyOnline=[prefs[@"privacy_online"] boolValue];
    _privacyReadReceipts=[prefs[@"privacy_read_receipts"] boolValue];
    [_serverPrivacy removeAllObjects];
    if([prefs[@"server_privacy"] isKindOfClass:[NSDictionary class]]){
        [_serverPrivacy addEntriesFromDictionary:prefs[@"server_privacy"]];
    }
    _proxyURLRedacted=[prefs[@"proxy_redacted"] isKindOfClass:[NSString class]]?[prefs[@"proxy_redacted"] copy]:nil;
    [NGTheme setCurrentDensityName:_compactDensity?@"Compact":@"Comfortable"];
}
- (NSDictionary*)probeSessionAtPath:(NSString*)sessionPath {
    if(!sessionPath.length)return @{@"status":@0};
    NSData *pd=[sessionPath dataUsingEncoding:NSUTF8StringEncoding];
    if(!pd.length||pd.length>1024)return @{@"status":@(-1)};
    uint8_t outBuf[1024];uint32_t outLen=0;
    if(zfl_live_session_probe_json(pd.bytes,(uint32_t)pd.length,outBuf,sizeof(outBuf),&outLen)==0&&outLen>0&&outLen<=sizeof(outBuf)){
        id obj=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:outBuf length:outLen] options:0 error:nil];
        if([obj isKindOfClass:[NSDictionary class]])return obj;
    }
    return @{@"status":@(zfl_live_session_status(pd.bytes,(uint32_t)pd.length))};
}
- (void)loadAccountRosterAndConfigureSession {
    NSString *base=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
    if(!base){_status=@"Private session directory unavailable";return;}
    NSString *rosterPath=[base stringByAppendingPathComponent:@"zfl-accounts.plist"];
    NSArray *saved=[NSArray arrayWithContentsOfFile:rosterPath];
    _accountSlots=[NSMutableArray array];
    if([saved isKindOfClass:[NSArray class]]){
        for(id item in saved){
            if([item isKindOfClass:[NSDictionary class]]&&[item[@"slot"] isKindOfClass:[NSString class]]){
                [_accountSlots addObject:[item mutableCopy]];
            }
        }
    }
    if(!_accountSlots.count){
        [_accountSlots addObject:[@{@"slot":@"primary",@"label":@"Primary Account",@"active":@YES} mutableCopy]];
    }
    NSMutableArray *probeSlots=[NSMutableArray arrayWithCapacity:_accountSlots.count];
    for(NSMutableDictionary *d in _accountSlots){
        NSString *sid=d[@"slot"]?:@"primary";
        NSString *label=([d[@"label"] isKindOfClass:[NSString class]]&&[d[@"label"] length])?d[@"label"]:([sid isEqualToString:@"primary"]?@"Primary Account":@"Account");
        NSString *sdir=[self sessionDirectoryForSlot:sid];
        NSString *spath=[sdir stringByAppendingPathComponent:@"zfl-session.sqlite"];
        NSDictionary *probe=[self probeSessionAtPath:spath];
        int32_t st=[probe[@"status"] intValue];
        NSString *pn=[probe[@"account"] isKindOfClass:[NSString class]]?probe[@"account"]:([probe[@"pn"] isKindOfClass:[NSString class]]?probe[@"pn"]:nil);
        if(pn.length&&![d[@"subtitle"] isKindOfClass:[NSString class]]){
            d[@"subtitle"]=pn;
        }
        NSDictionary *prefs=[self readPrefsForSlot:sid];
        NSMutableDictionary *entry=[@{
            @"slot":sid,
            @"label":label,
            @"active":@([d[@"active"] boolValue]),
            @"session_status":@(st),
            @"direct_consent":@([prefs[@"direct_consent"] boolValue]),
            @"auto_connect_authorized":@([prefs[@"auto_connect"] boolValue]),
            @"unlinked_confirmed":@([prefs[@"server_unlinked"] boolValue])
        } mutableCopy];
        NSString *sub=pn.length?pn:([d[@"subtitle"] isKindOfClass:[NSString class]]&&[d[@"subtitle"] length]?d[@"subtitle"]:nil);
        if(sub.length)entry[@"subtitle"]=sub;
        [probeSlots addObject:entry];
    }
    NSString *selectedSlot=nil;
    NSData *inJson=[NSJSONSerialization dataWithJSONObject:probeSlots options:0 error:nil];
    uint8_t outBuf[8192];uint32_t outLen=0;
    int32_t recRc=inJson.length?zfl_core_reconcile_accounts_json(inJson.bytes,(uint32_t)inJson.length,outBuf,sizeof(outBuf),&outLen):-1;
    NSData *recData=nil;
    if(recRc==0&&outLen>0&&outLen<=sizeof(outBuf)){
        recData=[NSData dataWithBytes:outBuf length:outLen];
    }else if(recRc==2&&outLen>sizeof(outBuf)&&outLen<=65536){
        NSMutableData *dyn=[NSMutableData dataWithLength:outLen];uint32_t dlen=0;
        if(zfl_core_reconcile_accounts_json(inJson.bytes,(uint32_t)inJson.length,dyn.mutableBytes,(uint32_t)dyn.length,&dlen)==0&&dlen>0&&dlen<=dyn.length){
            recData=[NSData dataWithBytes:dyn.bytes length:dlen];
        }
    }
    if(recData.length){
        NSDictionary *rec=[NSJSONSerialization JSONObjectWithData:recData options:0 error:nil];
        if([rec isKindOfClass:[NSDictionary class]]&&[rec[@"active_slot"] isKindOfClass:[NSString class]]){
            selectedSlot=rec[@"active_slot"];
            BOOL fellBack=[rec[@"healed_from_empty_slot"] boolValue];
            BOOL changedActive=NO;
            for(NSMutableDictionary *d in _accountSlots){
                BOOL want=[d[@"slot"] isEqualToString:selectedSlot];
                if([d[@"active"] boolValue]!=want){changedActive=YES;}
                d[@"active"]=@(want);
            }
            if(changedActive||fellBack)[self saveAccountRoster];
            if(fellBack)_diagnostics[@"fallback_recovered_slot"]=@YES;
        }
    }
    if(!selectedSlot.length){
        for(NSDictionary *d in _accountSlots){if([d[@"active"] boolValue]){selectedSlot=d[@"slot"];break;}}
        if(!selectedSlot.length)selectedSlot=_accountSlots.firstObject[@"slot"]?:@"primary";
    }
    _activeAccountSlot=[selectedSlot copy];
    [self configurePathsForSlot:_activeAccountSlot];
    [self applyPrefsForSlot:_activeAccountSlot];
}
- (void)saveAccountRoster {
    NSString *base=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
    if(!base||!_accountSlots)return;
    NSString *rosterPath=[base stringByAppendingPathComponent:@"zfl-accounts.plist"];
    [_accountSlots writeToFile:rosterPath atomically:YES];
}
- (BOOL)configurePathsForSlot:(NSString*)slotId {
    NSString *dir=[self sessionDirectoryForSlot:slotId];
    if(!dir){_status=@"Private session directory unavailable";return NO;}
    NSError *err=nil;
    BOOL ok=[[NSFileManager defaultManager] createDirectoryAtPath:dir withIntermediateDirectories:YES
        attributes:@{NSFilePosixPermissions:@0700,NSFileProtectionKey:NSFileProtectionCompleteUntilFirstUserAuthentication} error:&err];
    if(ok){
        NSURL *url=[NSURL fileURLWithPath:dir isDirectory:YES];
        [url setResourceValue:@YES forKey:NSURLIsExcludedFromBackupKey error:nil];
        _session=[dir stringByAppendingPathComponent:@"zfl-session.sqlite"];
        return YES;
    }
    _status=@"Private session directory unavailable";
    return NO;
}
- (NSDictionary*)evaluateColdStartDecision {
    NSDictionary *probe=[self probeSessionAtPath:_session];
    int32_t st=[probe[@"status"] intValue];
    NSString *pn=[probe[@"account"] isKindOfClass:[NSString class]]?probe[@"account"]:([probe[@"pn"] isKindOfClass:[NSString class]]?probe[@"pn"]:nil);
    if(!pn.length){
        for(NSDictionary *slot in _accountSlots){
            if([slot[@"slot"] isEqualToString:_activeAccountSlot]&&[slot[@"subtitle"] isKindOfClass:[NSString class]]){
                pn=slot[@"subtitle"];break;
            }
        }
    }
    NSDictionary *req=@{
        @"app_locked":@(_appLock.isBlockingContent),
        @"session_status":@(st),
        @"server_unlinked":@(_serverUnlinked),
        @"network_unavailable":@NO,
        @"reconnecting":@(_engine!=NULL||_lifecycle.running),
        @"auto_connect_authorized":@(_autoReconnectAuthorized),
        @"direct_consent":@(_allowDirect)
    };
    NSData *inJson=[NSJSONSerialization dataWithJSONObject:req options:0 error:nil];
    uint8_t outBuf[2048];uint32_t outLen=0;
    if(inJson.length&&zfl_core_evaluate_cold_start_json(inJson.bytes,(uint32_t)inJson.length,outBuf,sizeof(outBuf),&outLen)==0&&outLen>0){
        NSDictionary *dec=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:outBuf length:outLen] options:0 error:nil];
        if([dec isKindOfClass:[NSDictionary class]]){
            NSMutableDictionary *res=[dec mutableCopy];
            if(pn.length)res[@"probed_identity"]=pn;
            res[@"session_status"]=@(st);
            return res;
        }
    }
    return @{@"state":@"unlinked",@"status_text":@"Ready to link",@"session_status":@(st)};
}
- (void)evaluateAndRestoreColdStartIfIdle {
    _coldStartBootstrapped=YES;
    NSDictionary *dec=[self evaluateColdStartDecision];
    _coldStartInfo=dec;
    if(_appLock.isBlockingContent){
        [self setStatus:dec[@"status_text"]?:@"Locked — unlock App Lock to access account"];
        return;
    }
    NSString *identity=[dec[@"probed_identity"] isKindOfClass:[NSString class]]?dec[@"probed_identity"]:nil;
    BOOL restoreHistory=[dec[@"restore_history"] boolValue];
    BOOL autoConnect=[dec[@"auto_connect"] boolValue];
    if(restoreHistory&&identity.length){
        _currentAccountKey=[identity copy];
        for(NSMutableDictionary *d in _accountSlots){
            if([d[@"slot"] isEqualToString:_activeAccountSlot]){d[@"subtitle"]=identity;break;}
        }
        [self saveAccountRoster];
        if(!_archiveAccepting&&!_archive){
            [self openPersonalArchive:identity readOnly:YES];
        }
    }
    if(!_engine&&!_lifecycle.running){
        [self setStatus:dec[@"status_text"]?:@"Ready to link"];
    }
    if(autoConnect&&!_engine&&!_lifecycle.running&&!_terminal&&!_stagedAccountSlot&&
       _lifecycle.active&&[UIApplication sharedApplication].applicationState==UIApplicationStateActive){
        BOOL direct=_allowDirect;
        dispatch_async(dispatch_get_main_queue(),^{
            if(!self->_engine&&!self->_lifecycle.running&&!self->_appLock.isBlockingContent&&!self->_stagedAccountSlot){
                [self start:nil direct:direct foregroundReconnect:YES];
            }
        });
    }
    [_activeAccountDetailVC reloadState];
    [self refreshCallsListController];
}
- (instancetype)init {
    if((self=[super init])){
        (void)zfl_core_abi_version();
        (void)zfl_live_retain_core_ffi(0);
        _engineLock=[[NSLock alloc]init];
        _engineGen=1;
        _archiveQueue=dispatch_queue_create("com.lmhdez.zapfast-legacy.history",DISPATCH_QUEUE_SERIAL);
        _actionQueue=dispatch_queue_create("com.lmhdez.zapfast-legacy.actions",DISPATCH_QUEUE_SERIAL);
        _diagQueue=dispatch_queue_create("com.lmhdez.zapfast-legacy.diagnostics",DISPATCH_QUEUE_SERIAL);
        _messages=[NSMutableArray array];_early=[NSMutableDictionary dictionary];
        _notificationSeen=[NSMutableSet set];_unread=[NSMutableDictionary dictionary];
        _historyNames=[NSMutableDictionary dictionary];_groupNames=[NSMutableDictionary dictionary];_senderNames=[NSMutableDictionary dictionary];_dialogSummaries=[NSMutableDictionary dictionary];
        _replyContext=[NSMutableDictionary dictionary];_ephemeralSeconds=[NSMutableDictionary dictionary];
        _lockedDialogs=[NSMutableSet set];_mutedDialogs=[NSMutableSet set];_pinnedDialogs=[NSMutableSet set];
        _archivedDialogs=[NSMutableSet set];_blockedDialogs=[NSMutableSet set];
        _unknownPrivacyDialogs=[NSMutableSet set];_confirmedTimers=[NSMutableDictionary dictionary];
        _pendingSendOps=[NSMutableDictionary dictionary];_pendingAppStateOps=[NSMutableDictionary dictionary];
        _presenceByDialog=[NSMutableDictionary dictionary];_callHistory=[NSMutableArray array];
        _serverPrivacy=[NSMutableDictionary dictionary];
        _privacyShowAlerts=YES;_privacyRedactedAlerts=YES;_privacyTyping=YES;_privacyOnline=NO;_privacyReadReceipts=NO;
        _wallpaperName=@"Default";
        _status=@"Checking session…";
        _backgroundTask=UIBackgroundTaskInvalid;
        _lifecycle.active=[UIApplication sharedApplication].applicationState==UIApplicationStateActive;
        _diagnostics=[@{@"presentation_contract":@(PresentationContract()&&ZFLArchiveKeyPolicyContract()&&ZFLArchivePageUIContract()&&[self offlineRoutingStoreContract]&&zfl_lifecycle_contract()),@"lifecycle_contract":@(zfl_lifecycle_contract()),@"startup_rss_bytes":ZFLDemoRSS(),@"launch_pid":@(getpid()),
            @"started_at":@([[NSDate date] timeIntervalSince1970]),@"active":@NO,@"engine_active":@NO,@"connected":@0,
            @"submitted":@0,@"inbound_text":@0,@"inbound_media":@0,@"server_ack":@0,
            @"server_nack":@0,@"receipt_events":@0,@"clean_shutdown":@0,
            @"uncertain_send":@0,@"errors":@0,@"timer_observed":@0,@"timer_unknown":@0,@"timer_conflict":@0} mutableCopy];
        [self loadAccountRosterAndConfigureSession];
        NSDictionary *initialDec=[self evaluateColdStartDecision];
        _coldStartInfo=initialDec;
        _status=initialDec[@"status_label"]?:@"Ready to link";
        NSString *docs=[NSSearchPathForDirectoriesInDomains(NSDocumentDirectory,NSUserDomainMask,YES) firstObject];
        _diagnosticPath=[docs stringByAppendingPathComponent:@"zfl-preview-report.plist"];
        [self flushDiagnostics];
        NSString *tmpDir=NSTemporaryDirectory();
        if(tmpDir.length){
            NSData *td=[tmpDir dataUsingEncoding:NSUTF8StringEncoding];
            if(td.length>0&&td.length<=1024) zfl_live_cleanup_temp(td.bytes,(uint32_t)td.length);
        }
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(becameActive:) name:UIApplicationDidBecomeActiveNotification object:nil];
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(background:)
            name:UIApplicationDidEnterBackgroundNotification object:nil];
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(memoryWarning:)
            name:UIApplicationDidReceiveMemoryWarningNotification object:nil];
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(voiceSessionInterrupted:)
            name:AVAudioSessionInterruptionNotification object:nil];
        __weak ZFLLiveBackend *weakSelf=self;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(int64_t)(0.15*NSEC_PER_SEC)),dispatch_get_main_queue(),^{
            ZFLLiveBackend *b=weakSelf;
            if(b&&!b->_coldStartBootstrapped)[b evaluateAndRestoreColdStartIfIdle];
        });
    }
    return self;
}
- (void)attachAppLockToWindow:(UIWindow*)window {
    if(_appLock)return;
    _appLock=[[ZFLAppLock alloc] init];
    __weak ZFLLiveBackend *weakSelf=self;
    _appLock.onLock=^{
        ZFLLiveBackend *backend=weakSelf;
        [backend invalidateQueuedEngineActions];
        [backend clearMedia];
        [backend cancelGifRequests];
        [backend cancelActiveVoiceCapture];
        [[UIApplication sharedApplication] cancelAllLocalNotifications];
    };
    _appLock.onUnlock=^{
        ZFLLiveBackend *backend=weakSelf;
        [backend evaluateAndRestoreColdStartIfIdle];
        [backend changed];
    };
    _appLock.requestConfirmedUnlink=^BOOL{
        ZFLLiveBackend *backend=weakSelf;
        if(!backend||!backend->_engine||!backend->_connected||backend->_appLockUnlinkPending)return NO;
        backend->_appLockUnlinkPending=YES;
        [backend enqueueEngineAction:^(zfl_live *engine){
            if(zfl_live_account_control(engine,4,NULL,0,1,1)!=0){
                dispatch_async(dispatch_get_main_queue(),^{
                    backend->_appLockUnlinkPending=NO;
                    [backend->_appLock confirmedUnlinkFinished:NO];
                });
            }
        }];
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,15*NSEC_PER_SEC),dispatch_get_main_queue(),^{
            if(backend->_appLockUnlinkPending){
                backend->_appLockUnlinkPending=NO;
                [backend->_appLock confirmedUnlinkFinished:NO];
            }
        });
        return YES;
    };
    [_appLock attachToWindow:window];
    [self evaluateAndRestoreColdStartIfIdle];
}
- (void)memoryWarning:(NSNotification*)note {
    (void)note;
    [PreviewCache() removeAllObjects];
    [ZFLCoreBridge purgeMemoryCaches];
    [ZFLCoreBridge memoryBudgetCheck:@{@"entries":@[],@"visible_keys":@[],@"memory_warning":@YES}];
    [_presenceByDialog removeAllObjects];
    [self cancelGifRequests];
    [_gifResults removeAllObjects];
    [_activePickerVC setGifResults:@[]];
    zfl_live_media_cache_op(3,NULL,0,0,0,0,NULL);
    [self flushDiagnostics];
}
- (void)writeDiagnosticsSnapshot:(NSDictionary*)snap {
    NSString *path=[_diagnosticPath copy];
    if(!path.length||!snap)return;
    dispatch_async(_diagQueue,^{
        @autoreleasepool { [snap writeToFile:path atomically:YES]; }
    });
}
- (void)flushDiagnostics {
    _diagDirty=NO;_diagFlushScheduled=NO;
    [self writeDiagnosticsSnapshot:[_diagnostics copy]];
}
- (void)saveDiagnostics {
    // No phone number, pairing code, identifiers, text, thumbnails or paths.
    if(!_diagnosticPath.length)return;
    _diagDirty=YES;
    if(_diagFlushScheduled)return;
    _diagFlushScheduled=YES;
    __weak ZFLLiveBackend *weakSelf=self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(int64_t)(0.5*NSEC_PER_SEC)),dispatch_get_main_queue(),^{
        ZFLLiveBackend *b=weakSelf;
        if(!b)return;
        b->_diagFlushScheduled=NO;
        if(b->_diagDirty){
            b->_diagDirty=NO;
            [b writeDiagnosticsSnapshot:[b->_diagnostics copy]];
        }
    });
}
- (void)count:(NSString*)key {
    _diagnostics[key]=@([_diagnostics[key] unsignedLongLongValue]+1);
    [self saveDiagnostics];
}
- (NSString*)status{return _status;}
- (NSString*)code{return _code;}
- (BOOL)connected{return _connected;}
- (BOOL)active{return _engine!=NULL;}
- (int32_t)sessionStatus {
    if(!_session) return 0;
    NSData *path=[_session dataUsingEncoding:NSUTF8StringEncoding];
    if(!path||path.length==0||path.length>1024) return -1;
    return zfl_live_session_status(path.bytes,(uint32_t)path.length);
}
- (BOOL)hasSession{return self.sessionStatus==1;}
- (BOOL)hasQuarantinableSession{
    int32_t st=self.sessionStatus;
    return st==1||st==2||st==-2;
}
- (NSString*)lastTerminalSummary {
    NSString *cause=[_diagnostics[@"last_terminal_cause"] isKindOfClass:[NSString class]]?_diagnostics[@"last_terminal_cause"]:nil;
    NSString *stage=[_diagnostics[@"last_terminal_stage"] isKindOfClass:[NSString class]]?_diagnostics[@"last_terminal_stage"]:nil;
    if(!cause.length) return nil;
    return stage.length?[NSString stringWithFormat:@"%@ (%@)",cause,stage]:cause;
}
- (void)resetPerAccountTransientState:(NSString*)newAccountKey {
    [self cancelActiveVoiceCapture];
    for(NSString *oid in _pendingSendOps){
        uint64_t rel=[_pendingSendOps[oid][@"reserved_bytes"] isKindOfClass:[NSNumber class]]?[_pendingSendOps[oid][@"reserved_bytes"] unsignedLongLongValue]:0;
        if(rel>0)zfl_live_media_cache_op(5,NULL,0,0,rel,0,NULL);
    }
    [self clearMedia];
    _currentAccountKey=newAccountKey.length?[newAccountKey copy]:nil;
    [_replyContext removeAllObjects];
    [_ephemeralSeconds removeAllObjects];
    [_lockedDialogs removeAllObjects];
    [_mutedDialogs removeAllObjects];
    [_pinnedDialogs removeAllObjects];
    [_archivedDialogs removeAllObjects];
    [_blockedDialogs removeAllObjects];
    [_unknownPrivacyDialogs removeAllObjects];
    [_confirmedTimers removeAllObjects];
    [_pendingSendOps removeAllObjects];
    [_pendingAppStateOps removeAllObjects];
    _pending=nil;_pendingDialog=nil;
    [_presenceByDialog removeAllObjects];
    [_callHistory removeAllObjects];
    _accountProfileInfo=nil;
    _visibleDialog=nil;
    [_notificationSeen removeAllObjects];
    [_unread removeAllObjects];
    [_historyNames removeAllObjects];
    [_groupNames removeAllObjects];
    [_senderNames removeAllObjects];
    [_dialogSummaries removeAllObjects];
    [_messages removeAllObjects];
    [_olderRows removeAllObjects];
    [_early removeAllObjects];
    _currentCallID=nil;_currentCallPeer=nil;_currentCallState=ZFL_VOIP_IDLE;_currentCallGen=0;_currentCallVideo=NO;_callLinkPresenter=nil;
    [self updateNotificationBadge];
    [self changed];
}
- (BOOL)quarantineAndResetSession {
    if(_engine||_lifecycle.running||!_session){
        [self setStatus:@"Disconnect before quarantining the session."];
        return NO;
    }
    if(!self.hasQuarantinableSession){
        [self setStatus:@"No saved session to quarantine."];
        return NO;
    }
    NSData *path=[_session dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t output[1100];uint32_t length=0;
    uint16_t random=0;
    uint64_t millis=(uint64_t)(NSDate.date.timeIntervalSince1970*1000.0);
    if(!path.length||path.length>1024||SecRandomCopyBytes(kSecRandomDefault,sizeof(random),(uint8_t*)&random)!=errSecSuccess||
       zfl_core_quarantine_session_atomic(path.bytes,(uint32_t)path.length,(millis<<16)|random,output,sizeof(output),&length)!=0||!length){
        [self setStatus:@"Session quarantine could not be completed. Existing files are retained."];
        [self count:@"session_quarantine_failed"];
        return NO;
    }
    zfl_lifecycle_disarm(&_lifecycle);
    if(_reconnectGen!=0){zfl_live_reconnect_gate(4,_reconnectGen,0,0,NULL);_reconnectGen=0;}
    _connected=NO;_stopping=NO;_terminal=NO;_code=nil;_codeExpiry=nil;_pairCodeEpoch=0;_presencePending=NO;
    [_diagnostics removeObjectForKey:@"last_terminal_cause"];
    [_diagnostics removeObjectForKey:@"last_terminal_stage"];
    [_diagnostics removeObjectForKey:@"last_backoff_secs"];
    _diagnostics[@"last_pairing_stage"]=@"quarantined_reset";
    _diagnostics[@"engine_active"]=@NO;
    [self count:@"session_quarantined"];
    [self resetPerAccountTransientState:nil];
    _serverUnlinked=NO;_hadLinkedSession=NO;_autoReconnectAuthorized=NO;
    [self saveCurrentSlotPrefs];
    _coldStartInfo=[self evaluateColdStartDecision];
    [self setStatus:@"Previous session quarantined — ready to link new device"];
    [_activeAccountDetailVC reloadState];
    [self changed];
    return YES;
}
- (BOOL)archiveReadOnly{return _archiveReadOnly;}
- (zfl_live*)liveEngine{return _engine;}
- (NSString*)supportDirectoryPath{return [_session stringByDeletingLastPathComponent];}
- (NSString*)archiveAccountKey{return _currentAccountKey.length?_currentAccountKey:(_archiveAccount.length?_archiveAccount:nil);}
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
        [self markDialogRead:dialog];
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
    BOOL muted=[_mutedDialogs containsObject:key[0]]||[_lockedDialogs containsObject:key[0]];
    if(!_appLock.isBlockingContent&&_privacyShowAlerts&&!muted&&zfl_notification_alert(foreground,(app.currentUserNotificationSettings.types&UIUserNotificationTypeAlert)!=0)){
        UILocalNotification *notice=[[UILocalNotification alloc]init];
        if(_privacyRedactedAlerts||[_lockedDialogs containsObject:key[0]]){
            notice.alertBody=@"New message in ZapFast";
        }else{
            NSString *title=[self dialogFor:key[0]].title?:@"ZapFast";
            notice.alertBody=[NSString stringWithFormat:@"%@: %@",title,message.text.length?message.text:@"New message"];
        }
        [app presentLocalNotificationNow:notice];
    }
}
- (void)observeLocalNotice:(NSDictionary*)event {
    NSString *dlg=[event[@"dialog"] isKindOfClass:[NSString class]]?event[@"dialog"]:nil;
    NSString *mid=[event[@"id"] isKindOfClass:[NSString class]]?event[@"id"]:nil;
    if(!ValidDialog(dlg)||!mid.length)return;
    NSArray *key=@[dlg,mid];
    NSNumber *stamp=[event[@"timestamp"] isKindOfClass:[NSNumber class]]?event[@"timestamp"]:nil;
    if(!zfl_notification_accept(_lifecycle.authenticated&&(_connected||_notificationDrain),
        ![dlg isEqual:DialogID],stamp&&zfl_notification_fresh(stamp.doubleValue,[[NSDate date] timeIntervalSince1970]),
        [_notificationSeen containsObject:key],_notificationSeen.count))return;
    [_notificationSeen addObject:key];
    UIApplication *app=[UIApplication sharedApplication];
    BOOL foreground=app.applicationState==UIApplicationStateActive;
    if(!zfl_notification_unread(foreground,[_visibleDialog isEqual:dlg]))return;
    _unread[dlg]=@([_unread[dlg] unsignedIntegerValue]+1);
    [self updateNotificationBadge];
    BOOL locked=[_lockedDialogs containsObject:dlg];
    BOOL muted=[_mutedDialogs containsObject:dlg]||locked;
    if(!_appLock.isBlockingContent&&_privacyShowAlerts&&!muted&&zfl_notification_alert(foreground,(app.currentUserNotificationSettings.types&UIUserNotificationTypeAlert)!=0)){
        UILocalNotification *notice=[[UILocalNotification alloc]init];
        NSString *ab=[event[@"alert_body"] isKindOfClass:[NSString class]]?event[@"alert_body"]:@"New message in ZapFast";
        notice.alertBody=(_privacyRedactedAlerts||locked)?@"New message in ZapFast":ab;
        [app presentLocalNotificationNow:notice];
    }
}
- (void)changedDialog:(NSString*)dialog kind:(NSString*)changeKind {
    NSMutableDictionary *info=[NSMutableDictionary dictionary];
    if(dialog.length)info[@"dialog"]=dialog;
    if(changeKind.length)info[@"kind"]=changeKind;
    [[NSNotificationCenter defaultCenter] postNotificationName:Changed object:self userInfo:info.count?[info copy]:nil];
}
- (void)changed {
    [self changedDialog:nil kind:@"general"];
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
    if(_activeExportTimer){
        dispatch_source_cancel(_activeExportTimer);
        _activeExportTimer=nil;
    }
    if(_activeExportJobId!=0){
        zfl_live_export_discard(_activeExportJobId);
        _activeExportJobId=0;
    }
    _mediaPlayer=nil;_mediaAnimated=NO;
    if(_mediaReservedBytes>0){
        zfl_live_media_cache_op(5,NULL,0,0,_mediaReservedBytes,0,NULL);
        _mediaReservedBytes=0;
    }
    if(_mediaConverted)unlink(_mediaConverted.fileSystemRepresentation);
    _mediaConverted=nil;_mediaConverting=NO;
    if(_mediaPath)unlink(_mediaPath.fileSystemRepresentation);
    if(_mediaDirectory)rmdir(_mediaDirectory.fileSystemRepresentation);
    if(_exportTempDir)rmdir(_exportTempDir.fileSystemRepresentation);
    _exportTempDir=nil;_exportDialog=nil;_mediaDisplayName=nil;
    _mediaToken=nil;_mediaPath=nil;_mediaDirectory=nil;_mediaLength=nil;_mediaDuration=0.0;_mediaPreview=nil;_mediaPresenter=nil;
}
- (void)openMedia:(ZFLLiveMessage*)message presenter:(UIViewController*)presenter {
    if(!message.mediaReference||!message.mediaKind)return;
    if(!_connected||!_engine||_stopping){[self mediaAlert:@"Connect to download this attachment." presenter:presenter];return;}
    if(_mediaToken||_mediaPreview||_exportTempDir){[self mediaAlert:@"An attachment is already open or downloading." presenter:presenter];return;}
    NSDictionary *r=message.mediaReference;
    uint64_t mlen=[r[@"length"] isKindOfClass:[NSNumber class]]?[r[@"length"] unsignedLongLongValue]:0;
    if(mlen==0||mlen>128ULL*1024*1024){
        [self mediaAlert:@"Attachment exceeds the 128 MiB streaming limit." presenter:presenter];return;
    }
    NSString *tmpRoot=NSTemporaryDirectory();
    struct statfs fs;uint64_t avail=0;
    if(tmpRoot.length&&statfs(tmpRoot.fileSystemRepresentation,&fs)==0&&fs.f_bavail>0&&fs.f_bsize>0){
        avail=(uint64_t)fs.f_bavail*(uint64_t)fs.f_bsize;
    }
    uint64_t reserved=0;
    if(zfl_live_media_cache_op(4,NULL,0,0,mlen,avail,&reserved)!=0){
        [self mediaAlert:@"Insufficient device disk headroom or media cache budget for this attachment." presenter:presenter];return;
    }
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
    if(token.length!=32){
        zfl_live_media_cache_op(5,NULL,0,0,mlen,0,NULL);return;
    }
    NSString *dir=[tmpRoot stringByAppendingPathComponent:[@"zfl-media-" stringByAppendingString:token]];
    NSString *path=[dir stringByAppendingPathComponent:[@"media." stringByAppendingString:ext]];
    if(mkdir(dir.fileSystemRepresentation,0700)!=0){
        zfl_live_media_cache_op(5,NULL,0,0,mlen,0,NULL);
        [self mediaAlert:@"Temporary storage unavailable." presenter:presenter];return;
    }
    _mediaReservedBytes=mlen;
    NSString *planName=[message.exportPlan[@"filename"] isKindOfClass:[NSString class]]?message.exportPlan[@"filename"]:nil;
    _mediaDisplayName=planName.length?[planName.lastPathComponent copy]:nil;
    _mediaToken=token;_mediaDirectory=dir;_mediaPath=path;_mediaPresenter=presenter;_mediaLength=r[@"length"];
    _mediaDuration=[message.exportPlan[@"duration"] isKindOfClass:[NSNumber class]]?[message.exportPlan[@"duration"] doubleValue]:0.0;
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
        BOOL audio=[ext isEqual:@"ogg"];
        uint64_t expandEst=0;
        if(audio){
            double dur=_mediaDuration;
            expandEst=(dur>0.0&&dur<=600.0)?MIN(16ULL*1024*1024,(uint64_t)ceil(dur*48000.0*2.0)):MIN(16ULL*1024*1024,(uint64_t)s.st_size*16ULL);
        }else{
            expandEst=MIN(8ULL*1024*1024,(uint64_t)s.st_size*4ULL+1024ULL*1024ULL);
        }
        struct statfs fs;uint64_t avail=0;
        if(_mediaDirectory.length&&statfs(_mediaDirectory.fileSystemRepresentation,&fs)==0&&fs.f_bavail>0&&fs.f_bsize>0){
            avail=(uint64_t)fs.f_bavail*(uint64_t)fs.f_bsize;
        }
        uint64_t reserved=0;
        if(expandEst>0&&zfl_live_media_cache_op(4,NULL,0,0,expandEst,avail,&reserved)!=0){
            [self clearMedia];
            [self mediaAlert:@"Insufficient disk headroom to decode this attachment." presenter:presenter];return;
        }
        _mediaReservedBytes+=expandEst;
        // Keep the original until the background conversion has finished.
        // On shutdown, the callback owns cleanup; do not race the decoder.
        _mediaConverting=YES;
        NSString *token=[_mediaToken copy],*input=[_mediaPath copy];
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
    if(_mediaDisplayName.length)_mediaPreview.name=_mediaDisplayName;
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
- (void)documentInteractionControllerDidDismissOpenInMenu:(UIDocumentInteractionController*)controller {
    if(zfl_media_menu_owner((__bridge const void *)controller,(__bridge const void *)_mediaPreview))[self clearMedia];
}
- (void)documentInteractionController:(UIDocumentInteractionController*)controller didEndSendingToApplication:(NSString*)application {
    (void)application;
    if(controller==_mediaPreview)[self clearMedia];
}
- (void)closePersonalArchive {
    _archiveAccepting=NO;
    _archiveReadOnly=NO;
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
    [self openPersonalArchive:account readOnly:NO];
}
- (void)openPersonalArchiveReadOnly:(id)account {
    [self openPersonalArchive:account readOnly:YES];
}
- (void)openPersonalArchive:(id)account readOnly:(BOOL)forceReadOnly {
    if((_archiveAccepting&&!forceReadOnly)||![account isKindOfClass:[NSString class]]||!ValidDialog(account)||ValidGroup(account)||[account isEqual:DialogID]){
        [self setStatus:forceReadOnly?@"Saved history unavailable in read-only mode":@"Connected — local history unavailable"];
        return;
    }
    if(forceReadOnly)_archiveGeneration++;
    _archiveAccepting=YES;
    _archiveReadOnly=forceReadOnly;
    _archiveAccount=[account copy];
    NSUInteger generation=_archiveGeneration;
    NSString *owner=[account copy];
    NSString *slotId=[_activeAccountSlot copy]?:@"primary";
    NSString *dialog=_allowDirect?nil:DialogID;
    dispatch_async(_archiveQueue,^{
        @autoreleasepool {
            if(self->_archive)zfl_personal_archive_close(&self->_archive);
            BOOL openedReadOnly=forceReadOnly;
            self->_archive=ZFLPersonalOpenForSlot(owner,slotId,forceReadOnly,&openedReadOnly);
            NSArray *recent=self->_archive?ZFLPersonalRecent(self->_archive,dialog):nil;
            if(!recent&&self->_archive)zfl_personal_archive_close(&self->_archive);
            dispatch_async(dispatch_get_main_queue(),^{
                if(self->_archiveGeneration!=generation)return;
                if(!recent){
                    self->_archiveAccepting=NO;
                    self->_archiveReadOnly=NO;
                    if(forceReadOnly){
                        [self setStatus:@"Saved history unavailable in read-only mode; existing files preserved"];
                    }else if(self->_connected){
                        [self setStatus:@"Connected — local history unavailable; existing files preserved"];
                    }
                    return;
                }
                self->_archiveReadOnly=openedReadOnly;
                if(openedReadOnly){
                    [self setStatus:self->_connected
                        ?@"Connected — saved history opened read-only; new messages will not be saved to old archive"
                        :@"Saved history opened read-only"];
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
- (NSDictionary*)cleanArchiveContextFrom:(id)src {
    if(![src isKindOfClass:[NSDictionary class]])return nil;
    NSMutableDictionary *cclean=[NSMutableDictionary dictionary];
    NSDictionary *csrc=src;
    for(NSString *ck in @[@"reply_to_id",@"reply_participant",@"quoted_text",@"mentions"]){
        if(csrc[ck])cclean[ck]=csrc[ck];
    }
    return cclean.count?[cclean copy]:nil;
}
- (NSDictionary*)cleanArchiveRichFrom:(id)src {
    if(![src isKindOfClass:[NSDictionary class]])return nil;
    NSMutableDictionary *rclean=[NSMutableDictionary dictionary];
    NSDictionary *rsrc=src;
    for(NSString *rk in rsrc){
        if([rk isEqual:@"message_secret"]||[rk isEqual:@"secret"]||[rk isEqual:@"enc_key"]||[rk isEqual:@"raw_secret"])continue;
        rclean[rk]=rsrc[rk];
    }
    return rclean.count?[rclean copy]:nil;
}
- (NSDictionary*)cleanArchiveMediaFrom:(id)src {
    if(![src isKindOfClass:[NSDictionary class]])return nil;
    NSMutableDictionary *mclean=[NSMutableDictionary dictionary];
    NSDictionary *msrc=src;
    for(NSString *mk in @[@"type",@"thumb",@"caption",@"duration",@"waveform",@"filename",@"animated",@"download",
        @"gif_playback",@"ptv",@"lottie",@"width",@"height",@"page_count",@"mime",@"render_route",@"export_plan"]){
        if(msrc[mk])mclean[mk]=msrc[mk];
    }
    return mclean.count?[mclean copy]:nil;
}
- (void)archiveMessage:(NSDictionary*)event {
    [self archiveMessage:event historical:NO];
}
- (void)archiveMessage:(NSDictionary*)event historical:(BOOL)historical {
    if(!_archiveAccepting||_archiveReadOnly||![event[@"archive_eligible"] isEqual:@YES])return;
    if(_archivePending>=32){
        [self setStatus:@"Connected — local history busy; a message was not saved"];
        return;
    }
    _archivePending++;
    NSUInteger generation=_archiveGeneration;
    NSMutableDictionary *copy=[NSMutableDictionary dictionary];
    for(NSString *k in @[@"kind",@"dialog",@"id",@"outgoing",@"timestamp",@"text",@"participant",@"unsupported",@"archive_eligible",@"forwarded"]){
        if(event[k])copy[k]=event[k];
    }
    NSDictionary *cclean=[self cleanArchiveContextFrom:event[@"context"]];
    if(cclean)copy[@"context"]=cclean;
    NSDictionary *rclean=[self cleanArchiveRichFrom:event[@"rich"]];
    if(rclean)copy[@"rich"]=rclean;
    NSDictionary *mclean=[self cleanArchiveMediaFrom:event[@"media"]];
    if(mclean)copy[@"media"]=mclean;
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
- (void)persistArchiveMutation:(NSDictionary*)payload {
    if(!_archiveAccepting||!_archive||_archiveReadOnly||![payload isKindOfClass:[NSDictionary class]])return;
    NSMutableDictionary *clean=[payload mutableCopy];
    if(!clean[@"timestamp"])clean[@"timestamp"]=@((int64_t)[[NSDate date] timeIntervalSince1970]);
    NSUInteger gen=_archiveGeneration;
    dispatch_async(_archiveQueue,^{
        @autoreleasepool {
            if(self->_archiveGeneration!=gen||!self->_archive)return;
            uint8_t nonce[12]={0};
            NSData *body=[NSJSONSerialization dataWithJSONObject:clean options:0 error:nil];
            zfl_archive_persist_prepared_mutation(self->_archive,body.bytes,body.length,nonce,
                                                  ZFLSystemRandom,zfl_personal_archive_mutate);
            ZFLWipe(nonce,sizeof(nonce));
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
    int32_t st=self.sessionStatus;
    if(phone.length>0 && st!=0){
        [self setStatus:(st==1)?@"Session already linked — quarantine before linking another device":@"Incomplete or corrupt session found — tap Quarantine & Reset Session first"];
        return;
    }
    if(phone.length==0 && st!=1){
        [self setStatus:@"No linked session — tap Link new device or Quarantine & Reset incomplete session"];
        return;
    }
    _allowDirect=direct;
    if(reconnect&&phone.length==0){
        _autoReconnectAuthorized=YES;
    }
    [self saveCurrentSlotPrefs];
    NSData *path=[_session dataUsingEncoding:NSUTF8StringEncoding];
    NSData *number=[phone dataUsingEncoding:NSUTF8StringEncoding];
    if(path.length>1024||number.length>15){[self setStatus:@"Invalid input"];return;}
    [_engineLock lock];
    zfl_live *newEng=NULL;
    int32_t rc=zfl_live_open(path.bytes,(uint32_t)path.length,number.bytes,(uint32_t)number.length,direct?1:0,&newEng);
    if(rc==0&&newEng){
        _engine=newEng;
        _engineGen++;
    }
    [_engineLock unlock];
    if(rc!=0){
        zfl_lifecycle_disarm(&_lifecycle);
        _reconnectGen=0;
        _diagnostics[@"engine_active"]=@NO;
        _diagnostics[@"last_terminal_stage"]=phone.length?@"pairing":@"session_connect";
        _diagnostics[@"last_terminal_cause"]=@"open_failed";
        [self saveDiagnostics];
        [self setStatus:@"Could not open private session"];
        return;
    }
    uint64_t nextGen=0;
    zfl_live_reconnect_gate(0,0,(reconnect&&phone.length==0)?1:0,self.hasSession?1:0,&nextGen);
    _reconnectGen=nextGen;
    // Pairing is never automatically resumed. Only an explicit resume of an existing session opts in.
    BOOL started=zfl_lifecycle_start(&_lifecycle,reconnect&&phone.length==0,direct);
    NSAssert(started,@"single main-thread engine owner");(void)started;
    _diagnostics[@"engine_active"]=@YES;
    _diagnostics[@"last_pairing_stage"]=phone.length?@"starting":@"resuming";
    [_diagnostics removeObjectForKey:@"last_terminal_cause"];
    [_diagnostics removeObjectForKey:@"last_terminal_stage"];
    [_diagnostics removeObjectForKey:@"last_backoff_secs"];
    [self saveDiagnostics];
    _archiveGeneration++;[self finishAttachmentSelection];_archivePending=0;_historyImported=0;_historyPartial=NO;_historyUIChanged=NO;[self closePersonalArchive];
    _historyGeneration++;_historyCursor=nil;_historyAnchor=nil;[_olderRows removeAllObjects];_historyLoading=NO;_historyFailed=NO;
    _phoneHistoryDialog=nil;_phoneHistoryDeadline=nil;_phoneHistoryNotice=nil;
    _stopping=NO;_terminal=NO;_connected=NO;_code=nil;_codeExpiry=nil;_pairCodeEpoch=0;_presencePending=NO;
    _allowDirect=direct;_notificationDrain=NO;
    if(phone.length){[_notificationSeen removeAllObjects];[_unread removeAllObjects];[self updateNotificationBadge];}
    [_presenceByDialog removeAllObjects];
    [_messages removeAllObjects];[_historyNames removeAllObjects];[_groupNames removeAllObjects];[_senderNames removeAllObjects];[_dialogSummaries removeAllObjects];[self changed];
    [_early removeAllObjects];
    [self setStatus:@"Connecting…"];
    _timer=[NSTimer timerWithTimeInterval:0.10 target:self selector:@selector(tick:) userInfo:nil repeats:YES];
    [[NSRunLoop mainRunLoop] addTimer:_timer forMode:NSRunLoopCommonModes];
}
- (void)requestEngineStop {
    [self invalidateQueuedEngineActions];
    [self cancelActiveVoiceCapture];
    if(!_engine||_stopping)return;
    _stopping=YES;_connected=NO;_code=nil;_codeExpiry=nil;
    [self finishAttachmentSelection];
    [_engineLock lock];
    if(_engine)zfl_live_stop(_engine);
    [_engineLock unlock];
    [self setStatus:@"Disconnecting…"];
}
- (void)stop {
    _notificationDrain=NO;
    zfl_lifecycle_stop(&_lifecycle);
    if(_reconnectGen!=0){
        zfl_live_reconnect_gate(4,_reconnectGen,0,0,NULL);
        _reconnectGen=0;
    }
    [self requestEngineStop];
}
- (BOOL)uncertainLifecycleWork {
    BOOL inFlight=NO;
    @synchronized(_engineLock){inFlight=(_inFlightActions>0);}
    if(inFlight||_pending||_phoneHistoryDialog||_attachmentPicking||_mediaToken||_mediaConverting||_mediaPreview||_mediaPlayer||_voiceRecorder.recording||_voiceEncoding||_exportTempDir)return YES;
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
    if(_reconnectGen==0){zfl_lifecycle_disarm(&_lifecycle);return;}
    if(network&&zfl_live_reconnect_gate(2,_reconnectGen,1,self.hasSession?1:0,NULL)!=0){
        zfl_lifecycle_disarm(&_lifecycle);_reconnectGen=0;return;
    }
    if(zfl_live_reconnect_gate(3,_reconnectGen,1,self.hasSession?1:0,NULL)!=0){
        zfl_lifecycle_disarm(&_lifecycle);_reconnectGen=0;return;
    }
    if([self uncertainLifecycleWork]){
        zfl_lifecycle_disarm(&_lifecycle);
        zfl_live_reconnect_gate(4,_reconnectGen,0,0,NULL);
        _reconnectGen=0;
        return;
    }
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
    if(_engine&&_connected){
        int32_t prc=zfl_live_set_presence_prefs(_engine,1,_privacyShowAlerts?1:0,_privacyRedactedAlerts?1:0,_privacyTyping?1:0,_privacyOnline?1:0);
        _presencePending=(prc==0);
    }
    _diagnostics[@"active"]=@YES;_diagnostics[@"foreground_rss_bytes"]=ZFLDemoRSS();
    [self count:@"foreground_events"];
    [self tryForegroundResume];
}
- (void)background:(NSNotification*)n {
    [self invalidateQueuedEngineActions];
    [self cancelGifRequests];
    [self cancelActiveVoiceCapture];
    [_presenceByDialog removeAllObjects];
    _diagnostics[@"active"]=@NO;_diagnostics[@"background_rss_bytes"]=ZFLDemoRSS();
    [self count:@"background_events"];
    [self flushDiagnostics];
    [PreviewCache() removeAllObjects];
    zfl_live_media_cache_op(3,NULL,0,0,0,0,NULL);
    _notificationDrain=_connected&&!_stopping&&_lifecycle.authenticated;
    if(_engine&&_connected){
        int32_t prc=zfl_live_set_presence_prefs(_engine,0,_privacyShowAlerts?1:0,_privacyRedactedAlerts?1:0,_privacyTyping?1:0,_privacyOnline?1:0);
        _presencePending=(prc==0);
    }
    BOOL stop=zfl_lifecycle_background(&_lifecycle,self.hasSession,[self uncertainLifecycleWork]);
    if(!_engine)return;
    UIApplication *app=[UIApplication sharedApplication];
    if(_backgroundTask==UIBackgroundTaskInvalid)
        _backgroundTask=[app beginBackgroundTaskWithExpirationHandler:^{
            // Never reopen a session after the OS withdraws shutdown time.
            self->_notificationDrain=NO;
            zfl_lifecycle_disarm(&self->_lifecycle);
            if(self->_reconnectGen!=0){
                zfl_live_reconnect_gate(4,self->_reconnectGen,0,0,NULL);
                self->_reconnectGen=0;
            }
            [self->_engineLock lock];
            if(self->_engine)zfl_live_stop(self->_engine);
            [self->_engineLock unlock];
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
        NSDictionary *labels=@{@"photo":@"Photo",@"video":@"Video",@"ptv":@"Video note",@"gif":@"GIF",
            @"voice":@"Voice message",@"audio":@"Audio",@"sticker":@"Sticker",@"document":@"Document"};
        NSString *mtype=[media[@"type"] isKindOfClass:[NSString class]]?media[@"type"]:nil;
        NSString *label=mtype?labels[mtype]:nil;
        if(!label)return nil;
        if([mtype isEqual:@"video"]&&[media[@"ptv"] boolValue])label=@"Video note";
        else if([mtype isEqual:@"video"]&&[media[@"gif_playback"] boolValue])label=@"GIF";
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
    if(!thumb&&[event[@"rich"] isKindOfClass:[NSDictionary class]]&&[event[@"rich"][@"kind"] isEqual:@"link_preview"]){
        thumb=DecodeBounded(event[@"rich"][@"thumb"],12*1024);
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
        if([media[@"export_plan"] isKindOfClass:[NSDictionary class]])m.exportPlan=media[@"export_plan"];
        if([media[@"render_route"] isKindOfClass:[NSString class]])m.renderRoute=media[@"render_route"];
        if([event[@"rich"] isKindOfClass:[NSDictionary class]])m.rich=event[@"rich"];
        if([event[@"context"] isKindOfClass:[NSDictionary class]])m.context=event[@"context"];
        if([m.rich[@"kind"] isEqual:@"protected_view_once"]||[event[@"view_once"] boolValue])m.viewOnce=YES;
        if([event[@"edited"] boolValue])m.edited=YES;
        if([event[@"revoked"] boolValue])m.revoked=YES;
        if([event[@"pinned"] boolValue])m.pinned=YES;
        if([event[@"forwarded"] boolValue])m.isForwarded=YES;
        if([event[@"reaction_actors"] isKindOfClass:[NSDictionary class]])m.reactionActors=[event[@"reaction_actors"] mutableCopy];
        if([event[@"reactions"] isKindOfClass:[NSDictionary class]])m.reactions=[event[@"reactions"] mutableCopy];
        if([event[@"poll_voter_choices"] isKindOfClass:[NSDictionary class]])m.pollVoterChoices=[event[@"poll_voter_choices"] mutableCopy];
        if([event[@"poll_tallies"] isKindOfClass:[NSDictionary class]])m.pollTallies=[event[@"poll_tallies"] mutableCopy];
        if([event[@"poll_unknown_count"] isKindOfClass:[NSNumber class]])m.pollUnknownCount=[event[@"poll_unknown_count"] unsignedIntegerValue];
        m.delivery=submitted?@"Submitted — awaiting server":(outgoing?(target==_messages?@"Synced from phone":@"Saved message · status unknown"):nil);
        [target addObject:m];
        [target sortUsingComparator:^NSComparisonResult(ZFLLiveMessage *a,ZFLLiveMessage *b){NSComparisonResult order=[a.date compare:b.date];return order==NSOrderedSame?[a.identifier compare:b.identifier]:order;}];
        if(target==_messages&&target.count>Limit)[target removeObjectAtIndex:0];
    }else{
        if(submitted && [m.delivery isEqual:@"Synced from phone"])m.delivery=@"Submitted — awaiting server";
        if(!m.revoked&&!m.edited){
            if(!m.thumbnail&&thumb)m.thumbnail=thumb;
            if(!m.waveform&&wave)m.waveform=wave;
            if(!m.mediaReference&&[media[@"download"] isKindOfClass:[NSDictionary class]]){
                m.mediaReference=media[@"download"];m.mediaKind=media[@"type"];m.mediaAnimated=[media[@"animated"] boolValue];
            }
            if(!m.exportPlan&&[media[@"export_plan"] isKindOfClass:[NSDictionary class]])m.exportPlan=media[@"export_plan"];
            if(!m.renderRoute&&[media[@"render_route"] isKindOfClass:[NSString class]])m.renderRoute=media[@"render_route"];
            if(media&&text.length&&(!m.text.length||[m.text isEqual:@"Message"]||[m.text isEqual:@"Video"]||[m.text isEqual:@"Audio"]||[m.text isEqual:@"Sticker"])&&![text isEqual:m.text])
                m.enrichedText=text;
        }
    }
    if([event[@"revoked"] boolValue])m.revoked=YES;
    if([event[@"pinned"] boolValue])m.pinned=YES;
    if([event[@"forwarded"] boolValue])m.isForwarded=YES;
    if([event[@"rich"] isKindOfClass:[NSDictionary class]]&&!m.rich)m.rich=event[@"rich"];
    if([event[@"context"] isKindOfClass:[NSDictionary class]]&&!m.context)m.context=event[@"context"];
    if([media[@"render_route"] isKindOfClass:[NSString class]]&&!m.renderRoute)m.renderRoute=media[@"render_route"];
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
    // ZFL-RECONNECT-01: mutation lookup with the real live store and optional
    // history buffer. Synthetic fixtures only; no session/archive writes.
    NSMutableArray<ZFLLiveMessage*> *savedOlderRows=_olderRows;
    _olderRows=nil;
    NSArray *liveHits=[self matchingMessagesDialog:g rawId:@"same" participant:@"123@lid"];
    BOOL mutationOK=gma&&gmb&&liveHits.count==1&&liveHits.firstObject==gma&&
        [self matchingMessagesDialog:g rawId:@"missing" participant:nil].count==0&&
        [self matchingMessagesDialog:g rawId:@"same" participant:@"999@lid"].count==0;
    ZFLLiveMessage *olderFixture=[[ZFLLiveMessage alloc]initWithIdentifier:@"older-fixture" dialogIdentifier:g text:@"Older fixture" date:[NSDate date] outgoing:NO];
    olderFixture.participant=@"126@lid";
    olderFixture.routeKey=@[g,@"same",@"126@lid"];
    _olderRows=[NSMutableArray arrayWithObject:olderFixture];
    NSArray *olderHits=[self matchingMessagesDialog:g rawId:@"same" participant:@"126@lid"];
    NSArray *allHits=[self matchingMessagesDialog:g rawId:@"same" participant:nil];
    mutationOK=mutationOK&&olderHits.count==1&&olderHits.firstObject==olderFixture&&
        allHits.count==3&&[allHits containsObject:gma]&&[allHits containsObject:gmb]&&[allHits containsObject:olderFixture];
    _olderRows=nil;
    NSArray *closedHits=[self matchingMessagesDialog:g rawId:@"same" participant:@"123@lid"];
    mutationOK=mutationOK&&closedHits.count==1&&closedHits.firstObject==gma&&
        [self matchingMessagesDialog:g rawId:@"same" participant:@"126@lid"].count==0;
    _olderRows=savedOlderRows;
    ok=ok&&mutationOK;
    [_historyNames removeAllObjects];[_groupNames removeAllObjects];[_senderNames removeAllObjects];[_dialogSummaries removeAllObjects];
    [_messages removeAllObjects];[_early removeAllObjects];_allowDirect=saved;
    return ok;
}
- (void)event:(NSDictionary*)event {
    NSString *kind=event[@"kind"];
    if([kind isEqual:@"connecting"]){
        [self setStatus:@"Connecting…"];
    }else if([kind isEqual:@"pairing_stage"]){
        NSString *stage=ZFLSanitizedTelemetryToken(event[@"stage"]);
        if(stage.length){
            _diagnostics[@"last_pairing_stage"]=stage;
            [self saveDiagnostics];
        }
        if([stage isEqual:@"pair_success_awaiting_515"]||[stage isEqual:@"reconnecting_after_515"]||[stage isEqual:@"stream_515_restart"]){
            _code=nil;_codeExpiry=nil;
            [self setStatus:@"Link confirmed — finishing secure sign-in…"];
        }else if([stage isEqual:@"pair_code_refresh"]){
            uint64_t evEpoch=[event[@"code_epoch"] isKindOfClass:[NSNumber class]]?[event[@"code_epoch"] unsignedLongLongValue]:0;
            if(evEpoch>_pairCodeEpoch)_pairCodeEpoch=evEpoch;
            _code=nil;_codeExpiry=nil;
            [self setStatus:[event[@"force_manual"] isEqual:@YES]
                ? @"Pairing code expired — tap Disconnect and request a new code"
                : @"Pairing code withdrawn — requesting a fresh code…"];
        }
        [self changed];
    }else if([kind isEqual:@"pairing_error"]||[kind isEqual:@"terminal_fault"]){
        NSString *stage=ZFLSanitizedTelemetryToken(event[@"stage"])?:@"pairing";
        NSString *cause=ZFLSanitizedTelemetryToken(event[@"cause"]?:event[@"reason"])?:@"unknown";
        NSNumber *backoff=[event[@"backoff_secs"] isKindOfClass:[NSNumber class]]?event[@"backoff_secs"]:nil;
        _diagnostics[@"last_terminal_stage"]=stage;
        _diagnostics[@"last_terminal_cause"]=cause;
        if(backoff)_diagnostics[@"last_backoff_secs"]=backoff;
        [self saveDiagnostics];
        [self count:@"errors"];
        _connected=NO;_code=nil;_codeExpiry=nil;_terminal=YES;
        [self setStatus:ZFLUserFriendlyFaultMessage(stage,cause,backoff)];
        [self changed];
    }else if([kind isEqual:@"code"]){
        uint64_t evEpoch=[event[@"code_epoch"] isKindOfClass:[NSNumber class]]?[event[@"code_epoch"] unsignedLongLongValue]:0;
        if(!_stopping && !_terminal && [event[@"code"] isKindOfClass:[NSString class]] && (evEpoch==0 || evEpoch>=_pairCodeEpoch)){
            if(evEpoch>_pairCodeEpoch)_pairCodeEpoch=evEpoch;
            _code=[event[@"code"] copy];
            _codeExpiry=[NSDate dateWithTimeIntervalSinceNow:MIN(240,MAX(0,[event[@"ttl"] doubleValue]))];
            _diagnostics[@"last_pairing_stage"]=@"pair_code_issued";
            [self saveDiagnostics];
            [self setStatus:@"Enter code in WhatsApp on your phone"];
            [_activeLinkingVC displayPhonePairingCode:_code statusText:@"Enter code in WhatsApp on your phone"];
        }
    }else if([kind isEqual:@"qr"]){
        BOOL qrLive=!(_stopping||_terminal);
        if(qrLive && [event[@"matrix"] isKindOfClass:[NSArray class]]){
            [_activeLinkingVC displayQRMatrix:event[@"matrix"] statusText:@"Scan QR code in WhatsApp Linked Devices"];
        }
    }else if([kind isEqual:@"history_progress"]){
        float frac=[event[@"progress"] isKindOfClass:[NSNumber class]]?[event[@"progress"] floatValue]/100.0f:0.5f;
        NSUInteger elig=[event[@"eligible_rows"] unsignedIntegerValue];
        NSString *lbl=[NSString stringWithFormat:@"Syncing history… %lu msgs",(unsigned long)elig];
        [_activeLinkingVC displaySyncProgress:MAX(0.0f,MIN(1.0f,frac)) label:lbl];
    }else if([kind isEqual:@"connected"]){
        if(!_stopping && !_terminal){
            NSString *acct=[event[@"archive_account"] isKindOfClass:[NSString class]]?event[@"archive_account"]:nil;
            if(_stagedAccountSlot){
                for(NSMutableDictionary *slot in _accountSlots){slot[@"active"]=@NO;}
                _stagedAccountSlot[@"active"]=@YES;
                if(acct.length)_stagedAccountSlot[@"subtitle"]=acct;
                [_accountSlots addObject:_stagedAccountSlot];
                _activeAccountSlot=[_stagedAccountSlot[@"slot"] copy];
                _stagedAccountSlot=nil;
                [self saveAccountRoster];
                [self resetPerAccountTransientState:acct];
            }else if(acct.length&&_currentAccountKey.length&&![acct isEqual:_currentAccountKey]){
                [self resetPerAccountTransientState:acct];
            }else if(acct.length){
                _currentAccountKey=[acct copy];
            }
            for(NSMutableDictionary *slot in _accountSlots){
                if([slot[@"slot"] isEqualToString:_activeAccountSlot]&&acct.length){
                    slot[@"subtitle"]=acct;
                }
            }
            [self saveAccountRoster];
            _hadLinkedSession=YES;_serverUnlinked=NO;
            [self saveCurrentSlotPrefs];
            [_activeLinkingVC displaySyncProgress:1.0f label:@"Connected"];
            if(_activeLinkingVC){
                ZFLLoginLinkingViewController *wiz=_activeLinkingVC;
                dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(int64_t)(0.35*NSEC_PER_SEC)),dispatch_get_main_queue(),^{
                    if(wiz.presentingViewController||wiz.navigationController.presentingViewController){
                        [wiz.navigationController dismissViewControllerAnimated:YES completion:nil];
                    }
                });
            }
            zfl_lifecycle_connected(&_lifecycle);_connected=YES;_code=nil;_codeExpiry=nil;
            _diagnostics[@"last_pairing_stage"]=@"connected";
            [self count:@"connected"];
            [self setStatus:_allowDirect?@"Connected — chats and groups":@"Connected — self-chat only"];
            [self openPersonalArchive:event[@"archive_account"]];
            int32_t prc=zfl_live_set_presence_prefs(_engine,_lifecycle.active?1:0,_privacyShowAlerts?1:0,_privacyRedactedAlerts?1:0,_privacyTyping?1:0,_privacyOnline?1:0);
            _presencePending=(prc==0);
            [_activeAccountDetailVC reloadState];
            [self refreshCallsListController];
            [self changed];
        }
    }else if([kind isEqual:@"group_names"]){
        if(_connected&&!_stopping&&[self mergeGroupNames:event[@"rows"]])[self changed];
    }else if([kind isEqual:@"message"]){
        BOOL duplicate=[self find:EventKey(event)]!=nil;
        ZFLLiveMessage *message=[self record:event submitted:NO];
        if(message){
            [self observeIncomingNotification:event message:message duplicate:duplicate];
            if(!duplicate){
                [self archiveMessage:event];
                [self count:event[@"media"]?@"inbound_media":@"inbound_text"];
            }else if(!message.revoked&&[event[@"archive_eligible"] isEqual:@YES]){
                NSDictionary *cleanMedia=[self cleanArchiveMediaFrom:event[@"media"]];
                NSDictionary *cleanRich=[self cleanArchiveRichFrom:event[@"rich"]];
                NSDictionary *cleanCtx=[self cleanArchiveContextFrom:event[@"context"]];
                if(cleanMedia||cleanRich||cleanCtx||[event[@"forwarded"] boolValue]){
                    NSMutableDictionary *en=[@{@"op":@"enrich",@"dialog":message.dialogIdentifier,@"id":EventKey(event)[1]} mutableCopy];
                    if(message.participant.length)en[@"participant"]=message.participant;
                    if(cleanMedia)en[@"media"]=cleanMedia;
                    if(cleanRich)en[@"rich"]=cleanRich;
                    if(cleanCtx)en[@"context"]=cleanCtx;
                    if([event[@"forwarded"] boolValue])en[@"forwarded"]=@YES;
                    [self persistArchiveMutation:en];
                }
            }
            [self changedDialog:message.dialogIdentifier kind:@"message"];
        }
    }else if([kind isEqual:@"message_mutation"]||[kind isEqual:@"message_edited"]||[kind isEqual:@"message_revoked"]||[kind isEqual:@"message_deleted_local"]||[kind isEqual:@"reaction_sent"]||[kind isEqual:@"poll_voted"]){
        [self handleMutationEvent:event];
    }else if([kind isEqual:@"marked_read"]){
        NSString *dlg=[event[@"dialog"] isKindOfClass:[NSString class]]?event[@"dialog"]:nil;
        if(dlg){[_unread removeObjectForKey:dlg];[self updateNotificationBadge];[self changed];}
    }else if([kind isEqual:@"contact_saved"]){
        NSString *dlg=[event[@"dialog"] isKindOfClass:[NSString class]]?event[@"dialog"]:nil;
        NSString *nm=[event[@"name"] isKindOfClass:[NSString class]]?event[@"name"]:nil;
        if(dlg&&nm.length){
            _historyNames[dlg]=[nm copy];
            [self setStatus:[NSString stringWithFormat:@"Saved contact %@",nm]];
            [self changed];
        }
    }else if([kind isEqual:@"group_updated"]||[kind isEqual:@"group_created"]||[kind isEqual:@"group_action_result"]){
        NSString *dlg=[event[@"dialog"] isKindOfClass:[NSString class]]?event[@"dialog"]:nil;
        NSString *subj=[event[@"subject"] isKindOfClass:[NSString class]]?event[@"subject"]:nil;
        if([kind isEqual:@"group_created"]){
            if(dlg.length&&subj.length){
                _groupNames[dlg]=[subj copy];
                [self mergeDialogSummary:@{@"dialog":dlg,@"id":@"group-created",@"timestamp":@([[NSDate date] timeIntervalSince1970]),@"text":[NSString stringWithFormat:@"Group created: %@",subj]}];
            }
            [self setStatus:subj.length?[NSString stringWithFormat:@"Created group %@",subj]:[NSString stringWithFormat:@"Created group %@",dlg?:@""]];
        }else if([kind isEqual:@"group_action_result"]){
            NSString *st=[event[@"status"] isKindOfClass:[NSString class]]?event[@"status"]:@"updated";
            if([st isEqual:@"invite_required"]){
                [self setStatus:@"Group member requires private invite (privacy setting)"];
            }else if([st isEqual:@"partial"]){
                [self setStatus:[NSString stringWithFormat:@"Group update partial (%lu applied, %lu rejected)",
                    (unsigned long)[event[@"applied_count"] unsignedIntegerValue],
                    (unsigned long)[event[@"rejected_count"] unsignedIntegerValue]]];
            }else if([st isEqual:@"rejected"]){
                [self setStatus:@"Group update rejected by server"];
            }else if([st isEqual:@"uncertain"]){
                [self setStatus:@"Group update uncertain — refresh group info before retrying"];
            }else{
                [self setStatus:@"Group updated"];
            }
        }else{
            [self setStatus:@"Group updated"];
        }
        [self changed];
    }else if([kind isEqual:@"app_state_ack"]){
        [self handleAppStateAck:event ack:YES];
    }else if([kind isEqual:@"app_state_nack"]){
        [self handleAppStateAck:event ack:NO];
    }else if([kind isEqual:@"action_refused"]){
        NSString *reason=[event[@"reason"] isKindOfClass:[NSString class]]?event[@"reason"]:@"unknown";
        [self setStatus:[NSString stringWithFormat:@"Action refused: %@",reason]];
    }else if([kind isEqual:@"presence_updated"]){
        _presencePending=NO;
        BOOL sent=[event[@"sent"] boolValue];
        [self setStatus:sent?[NSString stringWithFormat:@"Presence: %@",event[@"status"]?:@"updated"]:@"Presence update not sent — offline or retry needed"];
    }else if([kind isEqual:@"chat_presence"]||[kind isEqual:@"contact_presence"]){
        NSString *dlg=[event[@"dialog"] isKindOfClass:[NSString class]]?event[@"dialog"]:nil;
        if(dlg){
            NSTimeInterval nowUptime=[NSProcessInfo processInfo].systemUptime;
            for(NSString *k in [_presenceByDialog.allKeys copy]){
                if(zfl_presence_expired(nowUptime,[_presenceByDialog[k][@"at"] doubleValue]))
                    [_presenceByDialog removeObjectForKey:k];
            }
            NSDictionary *prev=_presenceByDialog[dlg];
            NSMutableDictionary *st=[(prev?:@{}) mutableCopy];
            if([kind isEqual:@"chat_presence"])st[@"chatstate"]=event[@"state"]?:@"paused";
            else st[@"online"]=event[@"status"]?:@"unavailable";
            NSString *cs=st[@"chatstate"];
            NSString *on=st[@"online"];
            BOOL active=(cs.length&&![cs isEqual:@"paused"])||(on.length&&![on isEqual:@"unavailable"]);
            BOOL sameState=[(cs?:@"paused") isEqual:(prev[@"chatstate"]?:@"paused")]&&[(on?:@"unavailable") isEqual:(prev[@"online"]?:@"unavailable")];
            if(!active){
                [_presenceByDialog removeObjectForKey:dlg];
            }else{
                if(!prev&&_presenceByDialog.count>=64){
                    NSString *oldestKey=nil;double oldestAt=DBL_MAX;
                    for(NSString *k in _presenceByDialog){
                        double t=[_presenceByDialog[k][@"at"] doubleValue];
                        if(zfl_presence_evict_candidate([k isEqual:_visibleDialog],oldestKey!=nil,t,oldestAt)){
                            oldestAt=t;oldestKey=k;
                        }
                    }
                    if(oldestKey)[_presenceByDialog removeObjectForKey:oldestKey];
                }
                if(prev||_presenceByDialog.count<64){
                    st[@"at"]=@(nowUptime);
                    _presenceByDialog[dlg]=st;
                }
            }
            if(!sameState&&[_visibleDialog isEqual:dlg]){
                [self changedDialog:dlg kind:@"presence"];
            }
        }
    }else if([kind isEqual:@"local_notice"]){
        [self observeLocalNotice:event];
    }else if([kind isEqual:@"account_control_result"]){
        if(_appLockUnlinkPending&&[event[@"action"] isEqual:@"logout"]){
            _appLockUnlinkPending=NO;
            [_appLock confirmedUnlinkFinished:[event[@"logged_out"] boolValue]&&[event[@"ok"] boolValue]];
        }
        _accountProfileInfo=[event copy];
        [self setStatus:[NSString stringWithFormat:@"Account: %@",event[@"status"]?:@"done"]];
        [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLAccountControlUpdated" object:self userInfo:event];
        if([event[@"logged_out"] boolValue]){
            [self resetPerAccountTransientState:nil];
            [self requestEngineStop];
        }else if([event[@"wipe_allowed"] isEqual:@YES]&&_session){
            unlink(_session.fileSystemRepresentation);
            [self resetPerAccountTransientState:nil];
        }
        [self changed];
    }else if([kind hasPrefix:@"incoming_call"]||[kind hasPrefix:@"call_"]||[kind isEqual:@"missed_call"]){
        [self handleVoipEvent:event];
    }else if([kind isEqual:@"submitted"]){
        NSString *oid=[event[@"op_id"] isKindOfClass:[NSString class]]?event[@"op_id"]:nil;
        NSDictionary *opInfo=oid?_pendingSendOps[oid]:nil;
        if(oid)[_pendingSendOps removeObjectForKey:oid];
        uint64_t relBytes=[opInfo[@"reserved_bytes"] isKindOfClass:[NSNumber class]]?[opInfo[@"reserved_bytes"] unsignedLongLongValue]:0;
        if(relBytes>0)zfl_live_media_cache_op(5,NULL,0,0,relBytes,0,NULL);
        BOOL isForward=[opInfo[@"kind"] isEqual:@"forward"]||[event[@"forwarded"] boolValue];
        BOOL isBatch=[oid hasPrefix:@"batch-"];
        BOOL isSendPending=!isForward&&!isBatch&&_pending&&([opInfo[@"kind"] isEqual:@"send"]||[_pendingDialog isEqual:event[@"dialog"]]);
        ZFLLiveMessage *m=(isForward||isSendPending||isBatch)?[self record:event submitted:YES]:nil;
        if(m){
            [self archiveMessage:event];
            [self count:@"submitted"];
            if((isSendPending||isBatch)&&[event[@"dialog"] isKindOfClass:[NSString class]])[self saveDraft:@"" forDialog:event[@"dialog"]];
        }
        if(isBatch){
            NSMutableDictionary *ui=[@{@"kind":@"submitted",@"op_id":oid} mutableCopy];
            if([event[@"id"] isKindOfClass:[NSString class]])ui[@"id"]=event[@"id"];
            [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLBatchUploadTerminalNotification" object:self userInfo:ui];
        }
        if(isSendPending){
            NGMessageCompletion completion=_pending;_pending=nil;_pendingDialog=nil;[self clearLocalEarly];
            if(completion)completion(m);
        }
        NSString *sdlg=[event[@"dialog"] isKindOfClass:[NSString class]]?event[@"dialog"]:nil;
        [self changedDialog:sdlg kind:@"message"];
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
        NSString *oid=[event[@"op_id"] isKindOfClass:[NSString class]]?event[@"op_id"]:nil;
        NSDictionary *opInfo=oid?_pendingSendOps[oid]:nil;
        if(oid)[_pendingSendOps removeObjectForKey:oid];
        uint64_t relBytes=[opInfo[@"reserved_bytes"] isKindOfClass:[NSNumber class]]?[opInfo[@"reserved_bytes"] unsignedLongLongValue]:0;
        if(relBytes>0)zfl_live_media_cache_op(5,NULL,0,0,relBytes,0,NULL);
        BOOL isForward=[opInfo[@"kind"] isEqual:@"forward"];
        BOOL isBatch=[oid hasPrefix:@"batch-"];
        if(isBatch){
            NSMutableDictionary *ui=[@{@"kind":@"send_refused",@"op_id":oid} mutableCopy];
            if([event[@"reason"] isKindOfClass:[NSString class]])ui[@"reason"]=event[@"reason"];
            [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLBatchUploadTerminalNotification" object:self userInfo:ui];
        }
        if(!isForward&&!isBatch&&_pending&&([opInfo[@"kind"] isEqual:@"send"]||!oid)){
            NGMessageCompletion completion=_pending;_pending=nil;_pendingDialog=nil;[self clearLocalEarly];
            if(completion)completion(nil);
        }
        if([event[@"reason"] isEqual:@"media_upload"]||[event[@"reason"] isEqual:@"media_busy"]){[self setStatus:@"Attachment upload unavailable — not submitted"];[self changed];return;}
        [self setStatus:[event[@"reason"] isEqual:@"group_policy"]?@"Send refused — group membership or settings unsupported":([event[@"reason"] isEqual:@"route_or_timer"]?@"Send refused — conversation or timer unsupported":([event[@"reason"] isEqual:@"forward_protected"]?@"Forward refused — protected or view-once payload":@"Send refused before transmission — correlation capacity"))];
    }else if([kind isEqual:@"send_uncertain"]){
        zfl_lifecycle_disarm(&_lifecycle);
        [self count:@"uncertain_send"];
        NSString *oid=[event[@"op_id"] isKindOfClass:[NSString class]]?event[@"op_id"]:nil;
        NSDictionary *opInfo=oid?_pendingSendOps[oid]:nil;
        if(oid)[_pendingSendOps removeObjectForKey:oid];
        uint64_t relBytes=[opInfo[@"reserved_bytes"] isKindOfClass:[NSNumber class]]?[opInfo[@"reserved_bytes"] unsignedLongLongValue]:0;
        if(relBytes>0)zfl_live_media_cache_op(5,NULL,0,0,relBytes,0,NULL);
        BOOL isForward=[opInfo[@"kind"] isEqual:@"forward"];
        BOOL isBatch=[oid hasPrefix:@"batch-"];
        if(isBatch){
            [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLBatchUploadTerminalNotification" object:self userInfo:@{@"kind":@"send_uncertain",@"op_id":oid}];
        }
        if(!isForward&&!isBatch&&_pending&&([opInfo[@"kind"] isEqual:@"send"]||!oid)){
            NGMessageCompletion completion=_pending;_pending=nil;_pendingDialog=nil;[self clearLocalEarly];
            if(completion)completion(nil);
        }
        [self setStatus:isForward?@"Forward outcome uncertain — no automatic retry":@"Send outcome uncertain — no automatic retry"];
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
        // expected; a spontaneous disconnect still requires joined teardown before
        // network recovery budget is consumed on resume.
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
        NSString *stage=ZFLSanitizedTelemetryToken(event[@"stage"])?:@"session";
        NSString *cause=ZFLSanitizedTelemetryToken(event[@"cause"]?:event[@"reason"])?:@"authentication";
        NSNumber *backoff=[event[@"backoff_secs"] isKindOfClass:[NSNumber class]]?event[@"backoff_secs"]:nil;
        _diagnostics[@"last_terminal_stage"]=stage;
        _diagnostics[@"last_terminal_cause"]=cause;
        if(backoff)_diagnostics[@"last_backoff_secs"]=backoff;
        NSString *lc=[cause lowercaseString];
        if([lc containsString:@"logged_out"]||[lc containsString:@"unlink"]||[lc containsString:@"device_removed"]||[lc isEqual:@"401"]){
            _serverUnlinked=YES;_autoReconnectAuthorized=NO;
            [self saveCurrentSlotPrefs];
        }
        [self saveDiagnostics];
        [self count:@"errors"];
        _connected=NO;_code=nil;_codeExpiry=nil;_terminal=YES;
        NSString *friendly=ZFLUserFriendlyFaultMessage(stage,cause,backoff);
        [self setStatus:friendly];
        [_activeLinkingVC displayErrorMessage:friendly];
        [_activeAccountDetailVC reloadState];
    }else if([kind isEqual:@"stopped"]){
        _notificationDrain=NO;
        BOOL recovered=_lifecycle.network_pending&&[event[@"transport_recovery"] isEqual:@YES];
        // A transport recovery requires its own final supervisor verdict,
        // not an ordinary shutdown report that lacks the cause.
        zfl_lifecycle_terminal(&_lifecycle,_lifecycle.network_pending?recovered:[event[@"clean"] isEqual:@YES]);
        if(recovered)[self count:@"transport_cleanup_confirmed"];
        if([event[@"clean"] boolValue])[self count:@"clean_shutdown"];
        _connected=NO;_code=nil;_codeExpiry=nil;_terminal=YES;
        NSString *existingFault=[self lastTerminalSummary];
        if(existingFault.length){
            [self setStatus:[NSString stringWithFormat:@"Stopped after fault: %@",existingFault]];
        }else if(!_pendingSwitchSlotId.length&&!_stagedAccountSlot){
            [self setStatus:recovered?@"Transport closed — recovering…":([event[@"clean"] boolValue]?@"Disconnected — safe to reconnect":@"Shutdown uncertain — inspect linked devices")];
        }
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
    if(_connected&&_allowDirect&&_archiveAccepting&&!_archiveReadOnly&&!_stopping){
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
    [_engineLock lock];
    int32_t rc=zfl_live_destroy(&_engine);
    if(rc!=2&&!_engine)_engineGen++;
    [_engineLock unlock];
    if(rc==2)return;
    if(_engine)return;
    BOOL uncertain=[self uncertainLifecycleWork];
    if(uncertain)zfl_lifecycle_disarm(&_lifecycle);
    zfl_lifecycle_destroyed(&_lifecycle,rc==0);
    if(rc==0&&!uncertain&&_lifecycle.clean&&_reconnectGen!=0){
        zfl_live_reconnect_gate(1,_reconnectGen,1,self.hasSession?1:0,NULL);
    }else if(_reconnectGen!=0){
        zfl_live_reconnect_gate(4,_reconnectGen,0,0,NULL);
        _reconnectGen=0;
    }
    if(_attachmentPicking)[self finishAttachmentSelection];
    [self closePersonalArchive];
    _archiveGeneration++;_archivePending=0;_historyGeneration++;_historyLoading=NO;
    if(!_mediaPreview&&!_mediaConverting&&!_mediaPlayer)[self clearMedia];
    for(NSString *oid in [_pendingSendOps.allKeys copy]){
        NSDictionary *opInfo=_pendingSendOps[oid];
        uint64_t rel=[opInfo[@"reserved_bytes"] isKindOfClass:[NSNumber class]]?[opInfo[@"reserved_bytes"] unsignedLongLongValue]:0;
        if(rel>0)zfl_live_media_cache_op(5,NULL,0,0,rel,0,NULL);
        if([oid hasPrefix:@"batch-"]){
            [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLBatchUploadTerminalNotification" object:self userInfo:@{@"kind":@"send_uncertain",@"op_id":oid}];
        }
    }
    [_pendingSendOps removeAllObjects];
    [_presenceByDialog removeAllObjects];
    _phoneHistoryDialog=nil;_phoneHistoryDeadline=nil;_phoneHistoryNotice=nil;
    [_timer invalidate];_timer=nil;_connected=NO;_code=nil;_codeExpiry=nil;_stopping=NO;_presencePending=NO;
    NGMessageCompletion completion=_pending;_pending=nil;_pendingDialog=nil;[self clearLocalEarly];if(completion)completion(nil);
    if(!_terminal||rc!=0)[self setStatus:@"Engine stopped — outcome uncertain"];
    _diagnostics[@"engine_active"]=@NO;_diagnostics[@"stopped_rss_bytes"]=ZFLDemoRSS();[self count:@"engine_teardowns"];
    [self flushDiagnostics];
    [self endBackground];[self changed];
    if(_stagedAccountSlot){
        NSString *stagedSlot=_stagedAccountSlot[@"slot"];
        if(stagedSlot.length){
            NSString *sdir=[self sessionDirectoryForSlot:stagedSlot];
            if(sdir.length)[[NSFileManager defaultManager] removeItemAtPath:sdir.stringByDeletingLastPathComponent error:nil];
        }
        _stagedAccountSlot=nil;
        [self configurePathsForSlot:_activeAccountSlot];
        [self applyPrefsForSlot:_activeAccountSlot];
        _coldStartBootstrapped=NO;
        [self evaluateAndRestoreColdStartIfIdle];
    }
    if(_pendingSwitchSlotId.length){
        NSString *nextSlot=[_pendingSwitchSlotId copy];
        _pendingSwitchSlotId=nil;
        [self finalizeSwitchToSlot:nextSlot];
        return;
    }
    // Ensure account UI observes the handle becoming available.
    [self setStatus:_status];
    [_activeAccountDetailVC reloadState];
    [self refreshCallsListController];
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
- (NGDialog*)dialogFor:(NSString*)identifier lastMessage:(ZFLLiveMessage*)last {
    if(!ValidDialog(identifier))return nil;
    BOOL own=[identifier isEqual:DialogID];
    NSDictionary *summary=_dialogSummaries[identifier];
    if(!own&&(!_allowDirect||(!last&&!summary)))return nil;
    BOOL summaryNewer=summary&&(!last||[summary[@"timestamp"] doubleValue]>=[last.date timeIntervalSince1970]);
    NSString *routeName=[[identifier componentsSeparatedByString:@"@"] firstObject];
    NSString *push=_senderNames[@[identifier]][@"name"];
    NSString *fallback=[(ValidGroup(identifier)?@"Group ":@"+" ) stringByAppendingString:routeName];
    NSString *name=own?@"Message yourself":(_groupNames[identifier]?:_historyNames[identifier]?:(push?[NSString stringWithFormat:@"%@ · %@",push,fallback]:fallback));
    NSDate *dialogDate = nil;
    if (summaryNewer) {
        double ts = [summary[@"timestamp"] doubleValue];
        if (ts > 0.0) dialogDate = [NSDate dateWithTimeIntervalSince1970:ts];
    } else if (last.date && [last.date timeIntervalSince1970] > 0.0) {
        dialogDate = last.date;
    }
    return [[NGDialog alloc]initWithIdentifier:identifier title:name avatarLetters:own?@"ME":@"WA" accentColorHex:@"128C7E"
        lastMessageText:summaryNewer?summary[@"text"]:(last?last.text:@"Self-chat · connect in Account") lastMessageDate:dialogDate unreadCount:[_unread[identifier] unsignedIntegerValue]];
}
- (NGDialog*)dialogFor:(NSString*)identifier {
    if(!ValidDialog(identifier))return nil;
    ZFLLiveMessage *last=nil;
    for(ZFLLiveMessage *m in [_messages reverseObjectEnumerator])
        if([m.routeKey[0] isEqual:identifier]){last=m;break;}
    return [self dialogFor:identifier lastMessage:last];
}
- (NSArray<NGDialog *>*)allRailDialogs {
    NSMutableArray *dialogs=[NSMutableArray array];
    NSMutableDictionary<NSString*,ZFLLiveMessage*> *latestByDialog=[NSMutableDictionary dictionary];
    NSMutableArray<NSString*> *ordered=[NSMutableArray array];
    for(ZFLLiveMessage *m in [_messages reverseObjectEnumerator]){
        NSString *identifier=m.routeKey[0];
        if(!identifier||latestByDialog[identifier])continue;
        latestByDialog[identifier]=m;
        [ordered addObject:identifier];
    }
    for(NSString *identifier in ordered){
        NGDialog *dialog=[self dialogFor:identifier lastMessage:latestByDialog[identifier]];
        if(dialog)[dialogs addObject:dialog];
    }
    for(NSString *identifier in _dialogSummaries){
        if(latestByDialog[identifier]||[identifier isEqual:DialogID])continue;
        NGDialog *dialog=[self dialogFor:identifier lastMessage:nil];
        if(dialog)[dialogs addObject:dialog];
    }
    if(!latestByDialog[DialogID]){
        NGDialog *selfDlg=[self dialogFor:DialogID lastMessage:nil];
        if(selfDlg)[dialogs addObject:selfDlg];
    }
    [dialogs sortUsingComparator:^NSComparisonResult(NGDialog *a,NGDialog *b){
        double ta = a.lastMessageDate ? [a.lastMessageDate timeIntervalSince1970] : -1.0;
        double tb = b.lastMessageDate ? [b.lastMessageDate timeIntervalSince1970] : -1.0;
        if (tb > ta) return NSOrderedDescending;
        if (tb < ta) return NSOrderedAscending;
        return [a.identifier compare:b.identifier];
    }];
    return [dialogs copy];
}
- (BOOL)mayDisplayRailDialog:(NSString*)dialog {
    return !_appLock.isBlockingContent && ValidDialog(dialog)
        && ![_lockedDialogs containsObject:dialog] && ![_unknownPrivacyDialogs containsObject:dialog];
}
- (void)fetchDialogsWithCompletion:(NGDialogsCompletion)completion {
    NSMutableArray *active=[NSMutableArray array];
    for(NGDialog *dialog in [self allRailDialogs]){
        if([self mayDisplayRailDialog:dialog.identifier]&&![_archivedDialogs containsObject:dialog.identifier])[active addObject:dialog];
    }
    completion(active);
}
- (void)fetchDialogWithIdentifier:(NSString*)identifier completion:(NGDialogCompletion)completion {
    completion([self dialogFor:identifier]);
}
- (void)fetchMessagesForDialogIdentifier:(NSString*)identifier completion:(NGMessagesCompletion)completion {
    if(![self mayDisplayRailDialog:identifier]){completion(@[]);return;}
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
    if(![self mayDisplayRailDialog:dialog]||(![dialog isEqual:DialogID]&&!_allowDirect))return;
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
- (uint32_t)ephemeralSecondsForDialog:(NSString*)dialog {
    return ValidDialog(dialog)?[_ephemeralSeconds[dialog] unsignedIntValue]:0;
}
- (void)submitAttachmentFile:(ZFLAttachmentFile*)file filename:(NSString*)filename meta:(NSDictionary*)meta mode:(uint32_t)mode generation:(NSUInteger)generation {
    if(![self attachmentCurrent:generation]){[self finishAttachmentSelection];return;}
    ZFLAttachmentFile *spool=[ZFLAttachmentFile scratch];
    if(!ZFLSpoolRoom(spool,file.length,0)){
        UIViewController *p=_attachmentPresenter;[self finishAttachmentSelection];
        [self attachmentAlert:p text:@"Insufficient storage for encrypted upload."];return;
    }
    struct statfs fs;uint64_t avail=0;
    if(fstatfs(spool.fd,&fs)==0&&fs.f_bavail>0&&fs.f_bsize>0)avail=(uint64_t)fs.f_bavail*(uint64_t)fs.f_bsize;
    uint64_t reserved=0;
    if(zfl_live_media_cache_op(4,NULL,0,0,file.length,avail,&reserved)!=0){
        UIViewController *p=_attachmentPresenter;[self finishAttachmentSelection];
        [self attachmentAlert:p text:@"Attachment exceeds media receive/expand safety budget."];return;
    }
    NSData *route=[_attachmentDialog dataUsingEncoding:NSUTF8StringEncoding],*name=[filename dataUsingEncoding:NSUTF8StringEncoding];
    NSData *metadata=[NSJSONSerialization dataWithJSONObject:meta?:@{} options:0 error:NULL];
    NSDictionary *replyCtx=_replyContext[_attachmentDialog];
    uint32_t eph=[_ephemeralSeconds[_attachmentDialog] unsignedIntValue];
    NSString *opId=[self nextOpId];
    NSMutableDictionary *spec=[NSMutableDictionary dictionary];
    spec[@"op_id"]=opId;
    NSString *stanzaId=[replyCtx[@"stanza_id"] isKindOfClass:[NSString class]]?replyCtx[@"stanza_id"]:@"";
    if(stanzaId.length)spec[@"reply_to_id"]=stanzaId;
    if(replyCtx[@"participant"])spec[@"reply_participant"]=replyCtx[@"participant"];
    if(replyCtx[@"snippet"])spec[@"quoted_text"]=replyCtx[@"snippet"];
    NSData *ctxJson=[NSJSONSerialization dataWithJSONObject:spec options:0 error:nil];
    NSData *ridData=stanzaId.length?[stanzaId dataUsingEncoding:NSUTF8StringEncoding]:nil;
    int32_t rc=zfl_live_send_file_with_context(_engine,route.bytes,(uint32_t)route.length,mode,name.bytes,(uint32_t)name.length,
        file.fd,spool.fd,metadata.bytes,(uint32_t)metadata.length,ridData.length?ridData.bytes:NULL,(uint32_t)ridData.length,
        ctxJson.length?ctxJson.bytes:NULL,(uint32_t)ctxJson.length,eph);
    if(rc==0){
        _pendingSendOps[opId]=@{@"kind":@"send",@"dialog":[_attachmentDialog copy],@"reserved_bytes":@(file.length)};
        if(replyCtx)[_replyContext removeObjectForKey:_attachmentDialog];
        _pendingDialog=[_attachmentDialog copy];
        __weak ZFLLiveBackend *weakBackend=self;
        _pending=[^(NGMessage *m){if(!m)[weakBackend setStatus:@"Attachment not confirmed — check phone before retrying"];} copy];
        [self setStatus:@"Uploading attachment…"];
    }else{
        zfl_live_media_cache_op(5,NULL,0,0,file.length,avail,NULL);
        [self setStatus:@"Attachment not queued — format or storage unsupported"];
    }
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
            uint8_t headBuf[512]={0},tailBuf[16]={0};
            uint32_t hLen=0,tLen=0;
            if(file&&file.length>0){
                size_t got=ZFLReadImageBytes((__bridge void*)file,headBuf,0,(size_t)MIN((uint64_t)sizeof(headBuf),file.length));
                hLen=(uint32_t)got;
                if(file.length>=2){
                    off_t off=(off_t)(file.length>sizeof(tailBuf)?file.length-sizeof(tailBuf):0);
                    tLen=(uint32_t)ZFLReadImageBytes((__bridge void*)file,tailBuf,off,(size_t)MIN((uint64_t)sizeof(tailBuf),file.length));
                }
            }
            NSData *nameData=[filename dataUsingEncoding:NSUTF8StringEncoding];
            NSDictionary *routeInfo=nil;
            if(nameData.length>0&&nameData.length<=128&&hLen>0){
                uint8_t outBuf[1024];uint32_t outLen=0;
                uint32_t w=[meta[@"width"] unsignedIntValue],h=[meta[@"height"] unsignedIntValue];
                if(zfl_live_classify_image_route(nameData.bytes,(uint32_t)nameData.length,0,0,headBuf,hLen,tailBuf,tLen,
                    w,h,meta[@"thumb"]!=nil?1:0,0,outBuf,sizeof(outBuf),&outLen)==0&&outLen>0){
                    id obj=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:outBuf length:outLen] options:0 error:nil];
                    if([obj isKindOfClass:[NSDictionary class]])routeInfo=obj;
                }
                uint8_t mBuf[256];uint32_t mLen=0;
                zfl_live_motion_photo_route(nameData.bytes,(uint32_t)nameData.length,NULL,0,0,mBuf,sizeof(mBuf),&mLen);
            }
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
                    NSString *routeNote=routeInfo[@"route"]?[NSString stringWithFormat:@"\nRoute: %@%@",routeInfo[@"route"],[routeInfo[@"exif_warning"] boolValue]?@" (EXIF preserved)":@""]:@"";
                    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Send attachment?"
                        message:[NSString stringWithFormat:@"%@ (%llu KiB)\nTo: %@%@\nUnsupported inline formats are sent as original documents.",filename,(unsigned long long)((file.length+1023)/1024),title,routeNote]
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
    if(d.length==0||d.length>4096||route.length==0||route.length>256){completion(nil);return;}
    NSDictionary *replyCtx=_replyContext[identifier];
    uint32_t eph=[_ephemeralSeconds[identifier] unsignedIntValue];
    NSMutableArray *mentions=[NSMutableArray array];
    NSRange scan=NSMakeRange(0,text.length);
    while(scan.length>0){
        NSRange at=[text rangeOfString:@"@" options:0 range:scan];
        if(at.location==NSNotFound)break;
        NSUInteger start=at.location+1,end=start;
        while(end<text.length){
            unichar c=[text characterAtIndex:end];
            if((c>='0'&&c<='9'))end++;else break;
        }
        if(end-start>=6&&end-start<=20){
            [mentions addObject:[[text substringWithRange:NSMakeRange(start,end-start)] stringByAppendingString:@"@s.whatsapp.net"]];
        }
        scan=NSMakeRange(end,text.length-end);
    }
    NSString *opId=[self nextOpId];
    NSMutableDictionary *spec=[NSMutableDictionary dictionary];
    spec[@"op_id"]=opId;
    NSString *stanzaId=[replyCtx[@"stanza_id"] isKindOfClass:[NSString class]]?replyCtx[@"stanza_id"]:@"";
    if(stanzaId.length)spec[@"reply_to_id"]=stanzaId;
    if(replyCtx[@"participant"])spec[@"reply_participant"]=replyCtx[@"participant"];
    if(replyCtx[@"snippet"])spec[@"quoted_text"]=replyCtx[@"snippet"];
    if(mentions.count>0)spec[@"mentions"]=mentions;
    NSData *ctxJson=[NSJSONSerialization dataWithJSONObject:spec options:0 error:nil];
    NSData *ridData=stanzaId.length?[stanzaId dataUsingEncoding:NSUTF8StringEncoding]:nil;
    int32_t rc=zfl_live_send_with_context(_engine,route.bytes,(uint32_t)route.length,d.bytes,(uint32_t)d.length,
        ridData.length?ridData.bytes:NULL,(uint32_t)ridData.length,ctxJson.length?ctxJson.bytes:NULL,(uint32_t)ctxJson.length,eph);
    if(rc!=0){completion(nil);return;}
    if(replyCtx)[_replyContext removeObjectForKey:identifier];
    _pendingSendOps[opId]=@{@"kind":@"send",@"dialog":[identifier copy]};
    _pendingDialog=[identifier copy];_pending=[completion copy];
}
- (ZFLLiveMessage*)findByDialog:(NSString*)dialog rawId:(NSString*)rawId {
    return [self findByDialog:dialog rawId:rawId participant:nil];
}
- (NSArray<ZFLLiveMessage*>*)matchingMessagesDialog:(NSString*)dialog rawId:(NSString*)rawId participant:(NSString*)part {
    if(!dialog.length||!rawId.length)return @[];
    NSMutableArray<ZFLLiveMessage*> *hits=[NSMutableArray array];
    // History is optional until openHistory: and becomes nil again on close.
    // Never construct an NSArray literal containing a nil history buffer.
    for(NSArray *list in @[_messages ?: @[],_olderRows ?: @[]]){
        for(ZFLLiveMessage *m in list){
            if([m.dialogIdentifier isEqual:dialog]&&m.routeKey.count>=2&&[m.routeKey[1] isEqual:rawId]){
                if(!part.length||[m.participant isEqual:part]||(!m.participant.length&&m.isOutgoing)){
                    [hits addObject:m];
                }
            }
        }
    }
    return hits;
}
- (ZFLLiveMessage*)findByDialog:(NSString*)dialog rawId:(NSString*)rawId participant:(NSString*)part {
    return [[self matchingMessagesDialog:dialog rawId:rawId participant:part] firstObject];
}
- (void)handleMutationEvent:(NSDictionary*)event {
    NSString *kind=event[@"kind"];
    NSString *dialog=[event[@"dialog"] isKindOfClass:[NSString class]]?event[@"dialog"]:nil;
    NSString *mid=[event[@"id"] isKindOfClass:[NSString class]]?event[@"id"]:nil;
    NSString *part=[event[@"target_participant"] isKindOfClass:[NSString class]]?event[@"target_participant"]:
        ([event[@"participant"] isKindOfClass:[NSString class]]?event[@"participant"]:nil);
    NSString *actor=[event[@"actor"] isKindOfClass:[NSString class]]?event[@"actor"]:nil;
    NSArray<ZFLLiveMessage*> *hits=[self matchingMessagesDialog:dialog rawId:mid participant:part];
    if([kind isEqual:@"message_edited"]||([kind isEqual:@"message_mutation"]&&[event[@"op"] isEqual:@"edit"])){
        NSString *nt=[event[@"text"] isKindOfClass:[NSString class]]?event[@"text"]:nil;
        if(nt){
            for(ZFLLiveMessage *m in hits){
                m.edited=YES;
                if(!m.revoked){
                    ZFLLiveMessage *rep=[[ZFLLiveMessage alloc]initWithIdentifier:m.identifier dialogIdentifier:m.dialogIdentifier text:nt date:m.date outgoing:m.isOutgoing];
                    rep.routeKey=m.routeKey;rep.participant=m.participant;rep.senderName=m.senderName;rep.delivery=m.delivery;
                    rep.localSubmitted=m.localSubmitted;rep.thumbnail=m.thumbnail;rep.waveform=m.waveform;
                    rep.mediaReference=m.mediaReference;rep.mediaKind=m.mediaKind;rep.mediaAnimated=m.mediaAnimated;
                    rep.rich=m.rich;rep.context=m.context;rep.reactions=m.reactions;rep.reactionActors=m.reactionActors;
                    rep.exportPlan=m.exportPlan;rep.renderRoute=m.renderRoute;rep.edited=YES;rep.starred=m.starred;
                    rep.pinned=m.pinned;rep.viewOnce=m.viewOnce;rep.isForwarded=m.isForwarded;rep.myPollVotes=m.myPollVotes;
                    rep.pollTallies=m.pollTallies;rep.pollVoterChoices=m.pollVoterChoices;rep.pollUnknownCount=m.pollUnknownCount;
                    NSUInteger i1=_messages?[_messages indexOfObjectIdenticalTo:m]:NSNotFound;if(i1!=NSNotFound)_messages[i1]=rep;
                    NSUInteger i2=_olderRows?[_olderRows indexOfObjectIdenticalTo:m]:NSNotFound;if(i2!=NSNotFound)_olderRows[i2]=rep;
                }
            }
            if(dialog.length&&mid.length){
                NSMutableDictionary *mut=[@{@"dialog":dialog,@"id":mid,@"op":@"edit",@"text":nt} mutableCopy];
                if(part.length)mut[@"target_participant"]=part;
                if(actor.length)mut[@"actor"]=actor;
                [self persistArchiveMutation:mut];
            }
        }
    }else if([kind isEqual:@"message_revoked"]||([kind isEqual:@"message_mutation"]&&[event[@"op"] isEqual:@"revoke"])){
        for(ZFLLiveMessage *m in hits){m.revoked=YES;}
        if(dialog.length&&mid.length){
            NSMutableDictionary *mut=[@{@"dialog":dialog,@"id":mid,@"op":@"revoke"} mutableCopy];
            if(part.length)mut[@"target_participant"]=part;
            if(actor.length)mut[@"actor"]=actor;
            [self persistArchiveMutation:mut];
        }
    }else if([kind isEqual:@"message_deleted_local"]){
        for(ZFLLiveMessage *m in hits){[_messages removeObjectIdenticalTo:m];[_olderRows removeObjectIdenticalTo:m];}
        if(dialog.length&&mid.length){
            NSMutableDictionary *mut=[@{@"dialog":dialog,@"id":mid,@"op":@"delete_local"} mutableCopy];
            if(part.length)mut[@"target_participant"]=part;
            [self persistArchiveMutation:mut];
        }
    }else if([kind isEqual:@"reaction_sent"]||([kind isEqual:@"message_mutation"]&&[event[@"op"] isEqual:@"react"])){
        NSString *em=[event[@"emoji"] isKindOfClass:[NSString class]]?event[@"emoji"]:@"";
        NSString *rActor=actor.length?actor:([event[@"target_from_me"] boolValue]?@"self":@"");
        for(ZFLLiveMessage *m in hits){
            if(!m.reactions)m.reactions=[NSMutableDictionary dictionary];
            if(!m.reactionActors)m.reactionActors=[NSMutableDictionary dictionary];
            if(rActor.length){
                if(em.length)m.reactionActors[rActor]=em;else [m.reactionActors removeObjectForKey:rActor];
                [m.reactions removeAllObjects];
                for(NSString *e in m.reactionActors.allValues)m.reactions[e]=@([m.reactions[e] unsignedIntegerValue]+1);
            }else if(em.length){
                m.reactions[em]=@([m.reactions[em] unsignedIntegerValue]+1);
            }
        }
        if(dialog.length&&mid.length){
            NSMutableDictionary *mut=[@{@"dialog":dialog,@"id":mid,@"op":@"react",@"emoji":em} mutableCopy];
            if(part.length)mut[@"target_participant"]=part;
            if(rActor.length)mut[@"actor"]=rActor;
            [self persistArchiveMutation:mut];
        }
    }else if([kind isEqual:@"message_mutation"]&&[event[@"op"] isEqual:@"pin"]){
        BOOL pinVal=[event[@"pinned"] boolValue];
        for(ZFLLiveMessage *m in hits){m.pinned=pinVal;}
        if(dialog.length&&mid.length){
            NSMutableDictionary *mut=[@{@"dialog":dialog,@"id":mid,@"op":@"pin",@"pinned":@(pinVal)} mutableCopy];
            if(part.length)mut[@"target_participant"]=part;
            [self persistArchiveMutation:mut];
        }
    }else if([kind isEqual:@"poll_voted"]){
        NSString *voteStatus=[event[@"vote_status"] isKindOfClass:[NSString class]]?event[@"vote_status"]:@"decrypted";
        NSArray *hashes=[event[@"option_hashes"] isKindOfClass:[NSArray class]]?event[@"option_hashes"]:
            ([event[@"options"] isKindOfClass:[NSArray class]]?event[@"options"]:nil);
        if([voteStatus isEqual:@"unknown"]){
            for(ZFLLiveMessage *m in hits){m.pollUnknownCount++;}
            if(dialog.length&&mid.length){
                NSMutableDictionary *mut=[@{@"dialog":dialog,@"id":mid,@"op":@"poll_vote",@"vote_status":@"unknown"} mutableCopy];
                if(actor.length)mut[@"actor"]=actor;
                [self persistArchiveMutation:mut];
            }
            [self setStatus:@"Encrypted poll vote received (counts remain partial until decoded)"];
        }else if(hashes){
            for(ZFLLiveMessage *m in hits){
                if(!m.pollTallies)m.pollTallies=[NSMutableDictionary dictionary];
                if(!m.pollVoterChoices)m.pollVoterChoices=[NSMutableDictionary dictionary];
                if(actor.length){
                    m.pollVoterChoices[actor]=[hashes copy];
                    [m.pollTallies removeAllObjects];
                    for(NSArray *sel in m.pollVoterChoices.allValues){
                        for(NSString *h in sel)m.pollTallies[h]=@([m.pollTallies[h] unsignedIntegerValue]+1);
                    }
                }else{
                    for(NSString *h in hashes)m.pollTallies[h]=@([m.pollTallies[h] unsignedIntegerValue]+1);
                }
            }
            if(dialog.length&&mid.length){
                NSMutableDictionary *mut=[@{@"dialog":dialog,@"id":mid,@"op":@"poll_vote",@"vote_status":@"decrypted",@"option_hashes":hashes} mutableCopy];
                if(actor.length)mut[@"actor"]=actor;
                [self persistArchiveMutation:mut];
            }
            [self setStatus:@"Poll vote recorded"];
        }
    }else if([kind isEqual:@"poll_created"]){
        NSMutableDictionary *msgEvent=[event mutableCopy];
        msgEvent[@"kind"]=@"message";
        if(![msgEvent[@"id"] isKindOfClass:[NSString class]]||![msgEvent[@"id"] length])msgEvent[@"id"]=[self nextOpId];
        if(!msgEvent[@"from_me"])msgEvent[@"from_me"]=@YES;
        if(!msgEvent[@"timestamp"])msgEvent[@"timestamp"]=@((int64_t)[[NSDate date] timeIntervalSince1970]);
        msgEvent[@"rich"]=[event[@"dto"] isKindOfClass:[NSDictionary class]]?event[@"dto"]:@{@"kind":@"poll",@"title":event[@"title"]?:@"Poll",@"options":event[@"options"]?:@[]};
        if(![msgEvent[@"text"] isKindOfClass:[NSString class]]||![msgEvent[@"text"] length])msgEvent[@"text"]=msgEvent[@"rich"][@"title"]?:@"Poll";
        ZFLLiveMessage *pollMsg=[self record:msgEvent submitted:NO];
        if(pollMsg){
            [self archiveMessage:msgEvent];
            [self changedDialog:pollMsg.dialogIdentifier kind:@"message"];
        }
        [self setStatus:@"Poll sent"];
    }else if([kind isEqual:@"privacy_snapshot"]){
        BOOL ok=[event[@"ok"] boolValue];
        NSDictionary *settings=[event[@"settings"] isKindOfClass:[NSDictionary class]]?event[@"settings"]:@{};
        self.privacyLoaded=ok;
        self.privacyFetchFailed=!ok;
        NSDictionary *resp=[ZFLCoreBridge privacySnapshotOp:@{@"op":@"apply_fetch",@"snapshot":(self.privacySnapshotDict[@"state"]?:@{}),@"fetched":settings,@"failed":@(!ok)}];
        if([resp[@"snapshot"] isKindOfClass:[NSDictionary class]]){
            self.privacySnapshotDict=[@{@"state":resp[@"snapshot"],@"values":settings} mutableCopy];
        }
        if(_settingsDetailVC&&[_settingsDetailVC.selectedSettingId isEqualToString:@"privacy"]){
            NSMutableDictionary *snap=[(_settingsDetailVC.snapshotState ?: @{}) mutableCopy];
            if(self.privacySnapshotDict[@"state"])snap[@"privacySnapshot"]=self.privacySnapshotDict[@"state"];
            snap[@"privacy"]=settings;
            snap[@"privacyLoaded"]=@(self.privacyLoaded);
            snap[@"privacyFetchFailed"]=@(self.privacyFetchFailed);
            [_settingsDetailVC showSettingId:@"privacy" snapshotState:snap];
        }
    }else if([kind isEqual:@"privacy_updated"]||[kind isEqual:@"privacy_failed"]){
        BOOL ok=[kind isEqual:@"privacy_updated"];
        NSString *cat=[event[@"category"] isKindOfClass:[NSString class]]?event[@"category"]:@"";
        if(cat.length){
            NSString *op=ok?@"finish_set":@"fail_set";
            NSDictionary *resp=[ZFLCoreBridge privacySnapshotOp:@{@"op":op,@"snapshot":(self.privacySnapshotDict[@"state"]?:@{}),@"kind":cat}];
            if([resp[@"snapshot"] isKindOfClass:[NSDictionary class]]){
                NSMutableDictionary *md=[self.privacySnapshotDict?:@{} mutableCopy];
                md[@"state"]=resp[@"snapshot"];
                self.privacySnapshotDict=md;
            }
            if(!ok)[self setStatus:[NSString stringWithFormat:@"Privacy update failed for %@ — rolled back",cat]];
            if(_settingsDetailVC&&[_settingsDetailVC.selectedSettingId isEqualToString:@"privacy"]){
                NSMutableDictionary *snap=[(_settingsDetailVC.snapshotState ?: @{}) mutableCopy];
                if(self.privacySnapshotDict[@"state"])snap[@"privacySnapshot"]=self.privacySnapshotDict[@"state"];
                [_settingsDetailVC showSettingId:@"privacy" snapshotState:snap];
            }
        }
    }else if([kind isEqual:@"picture_lookup"]){
        NSString *url=[event[@"url"] isKindOfClass:[NSString class]]?event[@"url"]:nil;
        if(url.length&&dialog.length){
            [ZFLCoreBridge loadAvatarForURLString:url completion:^(UIImage *img){
                (void)img;
                [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLAvatarDidUpdateNotification" object:nil userInfo:@{@"dialog":dialog,@"url":url}];
            }];
        }
    }else if([kind isEqual:@"group_metadata"]||[kind isEqual:@"group_invite_link"]){
        if(dialog.length){
            NSMutableDictionary *cur=[self.groupMetaByDialog[dialog] mutableCopy] ?: [NSMutableDictionary dictionary];
            if([kind isEqual:@"group_metadata"]){
                [cur addEntriesFromDictionary:event];
                if(event[@"ephemeral_seconds"])_ephemeralSeconds[dialog]=event[@"ephemeral_seconds"];
            }else if([event[@"link"] isKindOfClass:[NSString class]]){
                cur[@"invite_link"]=event[@"link"];
                [self setStatus:@"Group invite link ready"];
            }
            self.groupMetaByDialog[dialog]=cur;
            [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLGroupMetadataDidUpdateNotification" object:nil userInfo:@{@"dialog":dialog,@"meta":cur}];
        }
    }else if([kind isEqual:@"ephemeral_updated"]){
        if(dialog.length&&event[@"seconds"]){
            _ephemeralSeconds[dialog]=event[@"seconds"];
        }
    }
    [self changed];
}
- (void)handleAppStateAck:(NSDictionary*)event ack:(BOOL)ack {
    NSString *dlg=[event[@"dialog"] isKindOfClass:[NSString class]]?event[@"dialog"]:nil;
    NSString *op=[event[@"op"] isKindOfClass:[NSString class]]?event[@"op"]:nil;
    NSString *oid=[event[@"op_id"] isKindOfClass:[NSString class]]?event[@"op_id"]:nil;
    NSString *reason=[event[@"reason"] isKindOfClass:[NSString class]]?event[@"reason"]:@"nack";
    NSDictionary *snap=oid?_pendingAppStateOps[oid]:nil;
    if(oid)[_pendingAppStateOps removeObjectForKey:oid];
    BOOL rollback=[event[@"rollback"] boolValue];
    if(ack){
        if(dlg&&([op isEqual:@"lock_chat"]||[op isEqual:@"lock"]))[_unknownPrivacyDialogs removeObject:dlg];
        [self setStatus:[NSString stringWithFormat:@"Synced %@",op?:@"state"]];
    }else{
        if(rollback&&dlg){
            if(snap){
                uint32_t act=[snap[@"action"] unsignedIntValue];
                BOOL prev=[snap[@"prev"] boolValue];
                if(act==1){if(prev)[_archivedDialogs addObject:dlg];else [_archivedDialogs removeObject:dlg];}
                else if(act==2){if(prev)[_pinnedDialogs addObject:dlg];else [_pinnedDialogs removeObject:dlg];}
                else if(act==3){if(prev)[_mutedDialogs addObject:dlg];else [_mutedDialogs removeObject:dlg];}
                else if(act==4){
                    if(prev)[_lockedDialogs addObject:dlg];else [_lockedDialogs removeObject:dlg];
                    if([reason isEqual:@"timeout"]||[reason isEqual:@"uncertain"])[_unknownPrivacyDialogs addObject:dlg];
                }
                else if(act==5){
                    ZFLLiveMessage *sm=[self findByDialog:dlg rawId:snap[@"target_id"] participant:nil];
                    if(sm)sm.starred=prev;
                }
                else if(act==7){if(prev)[_blockedDialogs addObject:dlg];else [_blockedDialogs removeObject:dlg];}
            }else if(op){
                if([op isEqual:@"pin_chat"]||[op isEqual:@"pin"]){if([_pinnedDialogs containsObject:dlg])[_pinnedDialogs removeObject:dlg];else [_pinnedDialogs addObject:dlg];}
                else if([op isEqual:@"mute_chat"]||[op isEqual:@"mute"]){if([_mutedDialogs containsObject:dlg])[_mutedDialogs removeObject:dlg];else [_mutedDialogs addObject:dlg];}
                else if([op isEqual:@"archive_chat"]||[op isEqual:@"archive"]){if([_archivedDialogs containsObject:dlg])[_archivedDialogs removeObject:dlg];else [_archivedDialogs addObject:dlg];}
                else if([op isEqual:@"lock_chat"]||[op isEqual:@"lock"]){
                    if([_lockedDialogs containsObject:dlg])[_lockedDialogs removeObject:dlg];else [_lockedDialogs addObject:dlg];
                    if([reason isEqual:@"timeout"]||[reason isEqual:@"uncertain"])[_unknownPrivacyDialogs addObject:dlg];
                }
                else if([op isEqual:@"block_contact"]||[op isEqual:@"block"]){if([_blockedDialogs containsObject:dlg])[_blockedDialogs removeObject:dlg];else [_blockedDialogs addObject:dlg];}
            }
        }
        [self setStatus:[NSString stringWithFormat:@"Sync %@ rolled back: %@",op?:@"action",reason]];
    }
    [self changed];
}
- (void)handleVoipEvent:(NSDictionary*)event {
    NSString *kind=event[@"kind"];
    if([kind isEqual:@"incoming_call"]){
        _currentCallID=[event[@"call_id"] isKindOfClass:[NSString class]]?[event[@"call_id"] copy]:@"incoming";
        _currentCallPeer=[event[@"from"] isKindOfClass:[NSString class]]?[event[@"from"] copy]:@"Peer";
        if([event[@"generation"] isKindOfClass:[NSNumber class]])_currentCallGen=[event[@"generation"] unsignedLongLongValue];
        if(zfl_voip_transition_valid(_currentCallState,ZFL_VOIP_RINGING))_currentCallState=ZFL_VOIP_RINGING;
        _currentCallVideo=[event[@"is_video"] boolValue];
        NSString *cname=[event[@"caller_name"] isKindOfClass:[NSString class]]?event[@"caller_name"]:_currentCallPeer;
        if([UIApplication sharedApplication].applicationState!=UIApplicationStateActive){
            UILocalNotification *n=[[UILocalNotification alloc]init];
            n.alertBody=[NSString stringWithFormat:@"Incoming %@ call from %@",_currentCallVideo?@"video":@"voice",cname];
            if(!_appLock.isBlockingContent)[[UIApplication sharedApplication] presentLocalNotificationNow:n];
        }
        UIViewController *root=[UIApplication sharedApplication].keyWindow.rootViewController;
        if(root&&!_activeCallVC)[self presentCallUIWithPeer:cname callId:_currentCallID video:_currentCallVideo incoming:YES presenter:root];
    }else if([kind isEqual:@"call_dialing"]){
        _currentCallPeer=[event[@"peer"] isKindOfClass:[NSString class]]?[event[@"peer"] copy]:_currentCallPeer;
        if([event[@"generation"] isKindOfClass:[NSNumber class]])_currentCallGen=[event[@"generation"] unsignedLongLongValue];
        uint32_t nextSt=[event[@"state"] isKindOfClass:[NSNumber class]]?[event[@"state"] unsignedIntValue]:ZFL_VOIP_DIALING;
        if(zfl_voip_transition_valid(_currentCallState,nextSt))_currentCallState=nextSt;
        _currentCallVideo=[event[@"is_video"] boolValue];
        if(_callLinkPresenter&&!_activeCallVC){
            [self presentCallUIWithPeer:_currentCallPeer?:@"Call Link" callId:_currentCallID video:_currentCallVideo incoming:NO presenter:_callLinkPresenter];
            _callLinkPresenter=nil;
        }
    }else if([kind isEqual:@"call_setup_ready"]){
        _currentCallID=[event[@"call_id"] isKindOfClass:[NSString class]]?[event[@"call_id"] copy]:_currentCallID;
        if([event[@"generation"] isKindOfClass:[NSNumber class]])_currentCallGen=[event[@"generation"] unsignedLongLongValue];
        if(_currentCallState!=ZFL_VOIP_ACTIVE&&zfl_voip_transition_valid(_currentCallState,ZFL_VOIP_CONNECTING))_currentCallState=ZFL_VOIP_CONNECTING;
    }else if([kind isEqual:@"call_connected"]){
        uint64_t evGen=[event[@"generation"] isKindOfClass:[NSNumber class]]?[event[@"generation"] unsignedLongLongValue]:0;
        if(evGen==0||_currentCallGen==0||evGen==_currentCallGen){
            if(evGen!=0)_currentCallGen=evGen;
            if(zfl_voip_transition_valid(_currentCallState,ZFL_VOIP_ACTIVE))_currentCallState=ZFL_VOIP_ACTIVE;
        }
    }else if([kind isEqual:@"call_ended"]||[kind isEqual:@"call_failed"]){
        uint64_t evGen=[event[@"generation"] isKindOfClass:[NSNumber class]]?[event[@"generation"] unsignedLongLongValue]:0;
        NSString *evCid=[event[@"call_id"] isKindOfClass:[NSString class]]?event[@"call_id"]:@"";
        BOOL genOk=(evGen==0||_currentCallGen==0||evGen==_currentCallGen);
        BOOL cidOk=(evCid.length==0||_currentCallID.length==0||[evCid isEqual:_currentCallID]);
        if(genOk&&cidOk){
            _currentCallState=ZFL_VOIP_IDLE;_currentCallID=nil;_currentCallGen=0;_callLinkPresenter=nil;
        }
        if([kind isEqual:@"call_failed"])[self setStatus:[NSString stringWithFormat:@"Call failed: %@",event[@"reason"]?:@"error"]];
    }else if([kind isEqual:@"call_offer_terminated"]){
        NSString *evCid=[event[@"call_id"] isKindOfClass:[NSString class]]?event[@"call_id"]:@"";
        if(evCid.length>0){
            [self upsertCallHistoryEntry:@{@"call_id":evCid,@"direction":@"incoming",@"status":event[@"reason"]?:@"ended",@"duration":event[@"duration"]?:@0}];
        }
    }else if([kind isEqual:@"call_keyframe_needed"]){
        [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLVoipKeyframeNeeded" object:self userInfo:event];
    }else if([kind isEqual:@"call_video_state"]){
        if([event[@"is_upgrade_request"] boolValue]&&[event[@"has_upgrade_token"] boolValue]&&_activeCallVC){
            UIAlertController *up=[UIAlertController alertControllerWithTitle:@"Video Upgrade" message:@"Peer requested switching to video call." preferredStyle:UIAlertControllerStyleAlert];
            [up addAction:[UIAlertAction actionWithTitle:@"Decline" style:UIAlertActionStyleCancel handler:^(UIAlertAction *a){[self callAction:7 callId:self->_currentCallID flag:NO];}]];
            [up addAction:[UIAlertAction actionWithTitle:@"Accept Video" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self callAction:7 callId:self->_currentCallID flag:YES];}]];
            UIViewController *top=_activeCallVC;while(top.presentedViewController)top=top.presentedViewController;
            [top presentViewController:up animated:YES completion:nil];
        }
    }else if([kind isEqual:@"call_link_created"]){
        NSString *urlStr=[event[@"url"] isKindOfClass:[NSString class]]?event[@"url"]:(event[@"token"]?:@"");
        [UIPasteboard generalPasteboard].string=urlStr;
        [self setStatus:[NSString stringWithFormat:@"Call link copied: %@",urlStr]];
        [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLCallLinkEvent" object:self userInfo:event];
    }else if([kind isEqual:@"call_link_preview"]){
        [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLCallLinkEvent" object:self userInfo:event];
    }else if([kind isEqual:@"call_log_entry"]&&[event[@"entry"] isKindOfClass:[NSDictionary class]]){
        [self upsertCallHistoryEntry:event[@"entry"]];
    }else if([kind isEqual:@"missed_call"]||[kind isEqual:@"call_busy_offer"]){
        NSDictionary *entry=@{@"call_id":event[@"call_id"]?:@"",@"peer":event[@"from"]?:@"",@"direction":@"incoming",@"status":[kind isEqual:@"call_busy_offer"]?@"busy":@"missed",@"duration":@0,@"timestamp":event[@"timestamp"]?:@0};
        [self upsertCallHistoryEntry:entry];
        if([kind isEqual:@"call_busy_offer"])[self setStatus:[NSString stringWithFormat:@"Busy — missed call from %@",event[@"caller_name"]?:event[@"from"]?:@"peer"]];
    }else if([kind isEqual:@"call_audio_codec_switched"]){
        [self setStatus:[NSString stringWithFormat:@"Audio codec switched: %@ → %@",event[@"from"]?:@"?",event[@"to"]?:@"?"]];
    }else if([kind isEqual:@"call_audio_codec_fixed"]){
        [self setStatus:[NSString stringWithFormat:@"Audio codec fixed: %@ (peer: %@)",event[@"sending"]?:@"?",event[@"peer_expects"]?:@"?"]];
    }else if([kind isEqual:@"call_audio_stalled"]){
        [self setStatus:@"Call audio stalled — waiting for peer frames…"];
    }else if([kind isEqual:@"call_audio_silent"]){
        [self setStatus:[NSString stringWithFormat:@"Call audio quiet (%@)",event[@"reason"]?:@"silence"]];
    }else if([kind isEqual:@"call_group_updated"]){
        [self setStatus:[NSString stringWithFormat:@"Group call active (%u participants)",[event[@"participant_count"] unsignedIntValue]]];
    }
    [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLVoipStateChanged" object:self userInfo:event];
}
- (void)invalidateQueuedEngineActions {
    @synchronized(_engineLock){_queuedActionGeneration++;}
}
- (void)enqueueEngineAction:(void(^)(zfl_live *eng))block {
    if(!_engine||!block||!_lifecycle.active)return;
    uint64_t expectedGen=_engineGen;
    uint64_t queuedGeneration;
    @synchronized(_engineLock){queuedGeneration=_queuedActionGeneration;_inFlightActions++;}
    dispatch_async(_actionQueue,^{
        [self->_engineLock lock];
        zfl_live *eng=self->_engine;
        BOOL valid=NO;
        @synchronized(self->_engineLock){
            valid=eng!=NULL&&self->_engineGen==expectedGen&&self->_queuedActionGeneration==queuedGeneration&&!self->_stopping;
        }
        if(valid)block(eng);
        [self->_engineLock unlock];
        @synchronized(self->_engineLock){if(self->_inFlightActions>0)self->_inFlightActions--;}
    });
}
- (void)presentCallUIWithPeer:(NSString*)peer callId:(NSString*)callId video:(BOOL)video incoming:(BOOL)incoming presenter:(UIViewController*)presenter {
    Class cls=NSClassFromString(@"ZFLCallViewController");
    if(!cls)return;
    UIViewController *top=presenter;
    while(top.presentedViewController)top=top.presentedViewController;
    ZFLCallViewController *vc=[[cls alloc]init];
    [vc setValue:self forKey:@"backend"];
    [vc setValue:peer?:@"Unknown" forKey:@"peerDisplay"];
    [vc setValue:callId?:@"" forKey:@"callId"];
    [vc setValue:@(video) forKey:@"isVideoCall"];
    [vc setValue:@(incoming) forKey:@"isIncoming"];
    ZFLCallsStageViewController *stageVC=[[ZFLCallsStageViewController alloc]init];
    stageVC.delegate=self;
    stageVC.muted=NO;
    stageVC.cameraOn=video;
    [stageVC updateCallTitle:peer?:@"Call" subtitle:incoming?@"Incoming call…":@"Connecting…" participantNames:peer.length?@[peer]:@[]];
    [stageVC setBitrateTierLabel:video?@"540p · 25fps":@"Opus · 24kbps"];
    _activeStageVC=stageVC;
    _activeCallVC=vc;
    UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:vc];
    vc.navigationItem.leftBarButtonItem=[[UIBarButtonItem alloc]initWithTitle:@"Stage" style:UIBarButtonItemStylePlain target:self action:@selector(openActiveCallStageFromNav)];
    [top presentViewController:nav animated:YES completion:nil];
}
- (void)openActiveCallStageFromNav {
    ZFLCallViewController *vc=_activeCallVC;
    ZFLCallsStageViewController *stageVC=_activeStageVC;
    if(!vc||!stageVC)return;
    if([vc.navigationController.viewControllers containsObject:stageVC]){
        [vc.navigationController popToViewController:stageVC animated:YES];
    }else{
        [vc.navigationController pushViewController:stageVC animated:YES];
    }
}
- (void)markDialogRead:(NSString*)dialog {
    if(!_engine||!_connected||!ValidDialog(dialog))return;
    NSMutableArray *ids=[NSMutableArray array];
    for(ZFLLiveMessage *m in _messages){
        if(!m.isOutgoing&&[m.dialogIdentifier isEqual:dialog]&&m.routeKey.count>=2)[ids addObject:m.routeKey[1]];
    }
    NSData *dlg=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    NSData *csvData=[[ids componentsJoinedByString:@","] dataUsingEncoding:NSUTF8StringEncoding];
    uint32_t sendReceipt=_privacyReadReceipts?1:0;
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_mark_read(eng,dlg.bytes,(uint32_t)dlg.length,sendReceipt,csvData.bytes,(uint32_t)csvData.length);
    }];
}
- (void)saveContactDialog:(NSString*)dialog name:(NSString*)name {
    if(!_engine||!_connected||!ValidDialog(dialog)||!name.length)return;
    NSData *dlg=[dialog dataUsingEncoding:NSUTF8StringEncoding],*nm=[name dataUsingEncoding:NSUTF8StringEncoding];
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_save_contact(eng,dlg.bytes,(uint32_t)dlg.length,nm.bytes,(uint32_t)nm.length);
    }];
}
- (void)createGroupWithSubject:(NSString*)subject participants:(NSArray<NSString*>*)participants {
    if(!_engine||!_connected||!subject.length||!participants.count)return;
    NSData *sj=[subject dataUsingEncoding:NSUTF8StringEncoding];
    NSData *csv=[[participants componentsJoinedByString:@","] dataUsingEncoding:NSUTF8StringEncoding];
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_create_group(eng,sj.bytes,(uint32_t)sj.length,csv.bytes,(uint32_t)csv.length,1);
    }];
}
- (void)performGroupAction:(uint32_t)op dialog:(NSString*)dialog target:(NSString*)target text:(NSString*)text flag:(BOOL)flag {
    if(!_engine||!_connected||!ValidGroup(dialog))return;
    NSData *dlg=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    NSString *arg=text.length?text:(target?:@"");
    NSData *argData=[arg dataUsingEncoding:NSUTF8StringEncoding];
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_group_action(eng,dlg.bytes,(uint32_t)dlg.length,op,argData.bytes,(uint32_t)argData.length,flag?1:0,1);
    }];
}
- (NSString*)nextOpId {
    _opSeq++;
    return [NSString stringWithFormat:@"op-%lu-%llu",(unsigned long)_archiveGeneration,(unsigned long long)_opSeq];
}
- (void)performMessageOp:(uint32_t)op message:(ZFLLiveMessage*)message text:(NSString*)text {
    if(!_engine||!_connected||!message||message.routeKey.count<2)return;
    if((op==1||op==2)&&(!message.isOutgoing||message.revoked)){
        [self setStatus:@"Only your own unrevoked messages can be edited or deleted for everyone"];
        return;
    }
    NSString *part=message.participant;
    if((op==3||op==4)&&ValidGroup(message.dialogIdentifier)&&!message.isOutgoing&&!part.length){
        [self setStatus:@"Group message action unavailable — missing sender JID"];
        return;
    }
    NSData *dlg=[message.dialogIdentifier dataUsingEncoding:NSUTF8StringEncoding];
    NSData *mid=[message.routeKey[1] dataUsingEncoding:NSUTF8StringEncoding];
    NSData *tp=part.length?[part dataUsingEncoding:NSUTF8StringEncoding]:nil;
    NSData *txt=[text?:@"" dataUsingEncoding:NSUTF8StringEncoding];
    uint32_t fromMe=message.isOutgoing?1:0;
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_message_action_ex(eng,dlg.bytes,(uint32_t)dlg.length,op,mid.bytes,(uint32_t)mid.length,
            tp.length?tp.bytes:NULL,(uint32_t)tp.length,txt.bytes,(uint32_t)txt.length,fromMe);
    }];
}
- (void)forwardMessage:(ZFLLiveMessage*)message toDialog:(NSString*)dialog {
    if(!_engine||!_connected||!message||!ValidDialog(dialog))return;
    if(message.viewOnce||message.revoked||[message.rich[@"unsupported"] boolValue]||!message.text.length){
        [self setStatus:@"Message cannot be forwarded"];
        return;
    }
    uint32_t eph=[_ephemeralSeconds[dialog] unsignedIntValue];
    NSString *opId=[self nextOpId];
    _pendingSendOps[opId]=@{@"kind":@"forward",@"dialog":[dialog copy]};
    NSData *dlg=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    NSData *txt=[message.text dataUsingEncoding:NSUTF8StringEncoding];
    NSData *opData=[opId dataUsingEncoding:NSUTF8StringEncoding];
    __weak ZFLLiveBackend *weakSelf=self;
    [self enqueueEngineAction:^(zfl_live *eng){
        int32_t rc=zfl_live_forward_text_ex(eng,dlg.bytes,(uint32_t)dlg.length,txt.bytes,(uint32_t)txt.length,eph,opData.bytes,(uint32_t)opData.length);
        if(rc!=0){
            dispatch_async(dispatch_get_main_queue(),^{
                ZFLLiveBackend *strongSelf=weakSelf;
                if(!strongSelf)return;
                [strongSelf->_pendingSendOps removeObjectForKey:opId];
                [strongSelf setStatus:@"Forward refused — timer or route unavailable"];
            });
        }
    }];
}
- (void)votePollMessage:(ZFLLiveMessage*)message optionHashes:(NSArray<NSString*>*)hashes {
    if(!_engine||!_connected||!message||message.routeKey.count<2||!hashes.count)return;
    NSData *dlg=[message.dialogIdentifier dataUsingEncoding:NSUTF8StringEncoding];
    NSData *mid=[message.routeKey[1] dataUsingEncoding:NSUTF8StringEncoding];
    NSData *csv=[[hashes componentsJoinedByString:@"\n"] dataUsingEncoding:NSUTF8StringEncoding];
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_vote_poll(eng,dlg.bytes,(uint32_t)dlg.length,mid.bytes,(uint32_t)mid.length,csv.bytes,(uint32_t)csv.length);
    }];
}
- (void)performAppStateAction:(uint32_t)action dialog:(NSString*)dialog targetId:(NSString*)targetId fromMe:(BOOL)fromMe flag:(BOOL)flag text:(NSString*)text {
    if(!_engine||!_connected||!ValidDialog(dialog))return;
    BOOL prev=NO;
    ZFLLiveMessage *starMsg=nil;
    if(action==1){prev=[_archivedDialogs containsObject:dialog];if(flag)[_archivedDialogs addObject:dialog];else [_archivedDialogs removeObject:dialog];}
    else if(action==2){prev=[_pinnedDialogs containsObject:dialog];if(flag)[_pinnedDialogs addObject:dialog];else [_pinnedDialogs removeObject:dialog];}
    else if(action==3){prev=[_mutedDialogs containsObject:dialog];if(flag)[_mutedDialogs addObject:dialog];else [_mutedDialogs removeObject:dialog];}
    else if(action==4){prev=[_lockedDialogs containsObject:dialog];if(flag){[_lockedDialogs addObject:dialog];if([_exportDialog isEqual:dialog])[self clearMedia];}else [_lockedDialogs removeObject:dialog];}
    else if(action==5&&targetId.length){
        starMsg=[self findByDialog:dialog rawId:targetId participant:nil];
        prev=starMsg?starMsg.starred:!flag;
        if(starMsg)starMsg.starred=flag;
    }
    else if(action==7){prev=[_blockedDialogs containsObject:dialog];if(flag)[_blockedDialogs addObject:dialog];else [_blockedDialogs removeObject:dialog];}
    NSString *opId=[self nextOpId];
    _pendingAppStateOps[opId]=@{@"action":@(action),@"dialog":[dialog copy],@"prev":@(prev),@"target_id":targetId?:@""};
    [self changed];
    NSData *dlg=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    NSData *opData=[opId dataUsingEncoding:NSUTF8StringEncoding];
    NSData *auxData=nil;
    if(action==5&&targetId.length){
        NSMutableDictionary *starSpec=[@{@"id":targetId,@"from_me":@(fromMe)} mutableCopy];
        if(starMsg.participant.length)starSpec[@"participant"]=starMsg.participant;
        auxData=[NSJSONSerialization dataWithJSONObject:starSpec options:0 error:nil];
        if(auxData.length>256)auxData=[targetId dataUsingEncoding:NSUTF8StringEncoding];
    }else if(action==6&&text.length){
        auxData=[text dataUsingEncoding:NSUTF8StringEncoding];
    }
    __weak ZFLLiveBackend *weakSelf=self;
    [self enqueueEngineAction:^(zfl_live *eng){
        int32_t rc=zfl_live_app_state_action_ex(eng,dlg.bytes,(uint32_t)dlg.length,action,flag?1:0,
            auxData.length?auxData.bytes:NULL,(uint32_t)auxData.length,opData.bytes,(uint32_t)opData.length,1);
        if(rc!=0){
            dispatch_async(dispatch_get_main_queue(),^{
                [weakSelf handleAppStateAck:@{@"dialog":dialog,@"op_id":opId,@"rollback":@YES,@"reason":@"queue"} ack:NO];
            });
        }
    }];
}
- (void)setReplyMessage:(ZFLLiveMessage*)message forDialog:(NSString*)dialog {
    if(!dialog.length)return;
    if(!message){[_replyContext removeObjectForKey:dialog];[self changed];return;}
    if(message.revoked||message.viewOnce||[message.rich[@"unsupported"] boolValue]){
        [self setStatus:@"Cannot reply to deleted or protected message"];
        return;
    }
    NSMutableDictionary *ctx=[NSMutableDictionary dictionary];
    if(message.routeKey.count>=2)ctx[@"stanza_id"]=message.routeKey[1];
    if(message.participant.length)ctx[@"participant"]=message.participant;
    if(message.text.length)ctx[@"snippet"]=[message.text substringToIndex:MIN(message.text.length,(NSUInteger)80)];
    _replyContext[dialog]=ctx;
    [self changed];
}
- (NSDictionary*)replyContextForDialog:(NSString*)dialog{return dialog?_replyContext[dialog]:nil;}
- (void)saveDraft:(NSString*)text forDialog:(NSString*)dialog {
    NSString *dir=[self supportDirectoryPath],*acct=[self archiveAccountKey];
    if(!dir.length||!acct.length||!dialog.length)return;
    NSData *dData=[dir dataUsingEncoding:NSUTF8StringEncoding],*aData=[acct dataUsingEncoding:NSUTF8StringEncoding],*gData=[dialog dataUsingEncoding:NSUTF8StringEncoding],*tData=[(text?:@"") dataUsingEncoding:NSUTF8StringEncoding];
    dispatch_async(_actionQueue,^{
        zfl_live_draft_set(dData.bytes,(uint32_t)dData.length,aData.bytes,(uint32_t)aData.length,gData.bytes,(uint32_t)gData.length,tData.bytes,(uint32_t)tData.length);
    });
}
- (void)loadDraftForDialog:(NSString*)dialog completion:(void(^)(NSString*))completion {
    NSString *dir=[self supportDirectoryPath],*acct=[self archiveAccountKey];
    if(!dir.length||!acct.length||!dialog.length){if(completion)completion(@"");return;}
    NSData *dData=[dir dataUsingEncoding:NSUTF8StringEncoding],*aData=[acct dataUsingEncoding:NSUTF8StringEncoding],*gData=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    NSUInteger gen=_archiveGeneration;
    dispatch_async(_actionQueue,^{
        uint8_t buf[4096];uint32_t n=0;NSString *out=@"";
        int32_t rc=zfl_live_draft_get(dData.bytes,(uint32_t)dData.length,aData.bytes,(uint32_t)aData.length,gData.bytes,(uint32_t)gData.length,buf,sizeof(buf),&n);
        if(rc==0&&n>0&&n<=sizeof(buf)){
            out=[[NSString alloc]initWithBytes:buf length:n encoding:NSUTF8StringEncoding]?:@"";
        }
        dispatch_async(dispatch_get_main_queue(),^{
            if(self->_archiveGeneration!=gen)return;
            if(rc<0)[self setStatus:@"Saved draft file unreadable — preserved on disk"];
            if(completion)completion(out);
        });
    });
}
- (void)sendChatState:(uint32_t)state forDialog:(NSString*)dialog {
    if(!_engine||!_connected||!_privacyTyping||!ValidDialog(dialog))return;
    NSData *dlg=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_send_chatstate(eng,dlg.bytes,(uint32_t)dlg.length,state);
    }];
}
- (BOOL)isVoiceRecordingForDialog:(NSString*)dialog {
    return _voiceRecorder.recording&&[_voiceRecordDialog isEqual:dialog];
}
static BOOL ZFLParseWavPcm16(NSData *data, const int16_t **outPcm, size_t *outSamples, uint32_t *outRate) {
    if (!data || data.length < 44 || !outPcm || !outSamples || !outRate) return NO;
    const uint8_t *b = (const uint8_t *)data.bytes;
    size_t len = (size_t)data.length;
    if (memcmp(b, "RIFF", 4) != 0 || memcmp(b + 8, "WAVE", 4) != 0) return NO;
    BOOL haveFmt = NO, haveData = NO;
    uint16_t audioFmt = 0, channels = 0, bits = 0;
    uint32_t rate = 0;
    const uint8_t *pcmPtr = NULL;
    size_t pcmBytes = 0;
    size_t pos = 12;
    while (pos + 8 <= len) {
        uint32_t clen = (uint32_t)b[pos+4] | ((uint32_t)b[pos+5]<<8) | ((uint32_t)b[pos+6]<<16) | ((uint32_t)b[pos+7]<<24);
        size_t pay = pos + 8;
        if ((size_t)clen > len - pay) break;
        if (memcmp(b + pos, "fmt ", 4) == 0 && clen >= 16) {
            audioFmt = (uint16_t)(b[pay] | (b[pay+1]<<8));
            channels = (uint16_t)(b[pay+2] | (b[pay+3]<<8));
            rate = (uint32_t)b[pay+4] | ((uint32_t)b[pay+5]<<8) | ((uint32_t)b[pay+6]<<16) | ((uint32_t)b[pay+7]<<24);
            bits = (uint16_t)(b[pay+14] | (b[pay+15]<<8));
            haveFmt = YES;
        } else if (memcmp(b + pos, "data", 4) == 0 && clen > 0) {
            pcmPtr = b + pay;
            pcmBytes = (size_t)clen;
            haveData = YES;
            break;
        }
        size_t padded = (size_t)clen + ((size_t)clen & 1u);
        if (padded > len - pay) break;
        pos = pay + padded;
    }
    if (!haveFmt || !haveData || audioFmt != 1 || channels != 1 || bits != 16 || (rate != 16000 && rate != 48000)) return NO;
    if ((pcmBytes / sizeof(int16_t)) == 0) return NO;
    *outPcm = (const int16_t *)pcmPtr;
    *outSamples = pcmBytes / sizeof(int16_t);
    *outRate = rate;
    return YES;
}
- (void)cancelActiveVoiceCapture {
    _voiceRecordGen++;
    _voiceCancelled=YES;
    AVAudioRecorder *rec=_voiceRecorder;
    NSString *wav=_voiceRecordWav,*dir=_voiceRecordDir;
    _voiceRecorder=nil;_voiceRecordWav=nil;_voiceRecordDir=nil;_voiceRecordDialog=nil;
    if(rec){
        rec.delegate=nil;
        if(rec.recording)[rec stop];
        zfl_live_voice_recorder_op(3,1,0,NULL,0,NULL,0,NULL);
    }
    if(wav)unlink(wav.fileSystemRepresentation);
    if(dir)rmdir(dir.fileSystemRepresentation);
}
- (void)voiceSessionInterrupted:(NSNotification*)note {
    NSNumber *ty=[note.userInfo[AVAudioSessionInterruptionTypeKey] isKindOfClass:[NSNumber class]]?note.userInfo[AVAudioSessionInterruptionTypeKey]:nil;
    if([ty unsignedIntegerValue]==AVAudioSessionInterruptionTypeBegan && _voiceRecorder.recording){
        [self cancelActiveVoiceCapture];
        [self setStatus:@"Voice recording interrupted by system audio"];
        [self changed];
    }
}
- (void)audioRecorderEncodeErrorDidOccur:(AVAudioRecorder*)recorder error:(NSError*)error {
    (void)error;
    if(recorder==_voiceRecorder){
        [self cancelActiveVoiceCapture];
        [self setStatus:@"Voice recording failed"];
        [self changed];
    }
}
- (void)audioRecorderDidFinishRecording:(AVAudioRecorder*)recorder successfully:(BOOL)flag {
    if(recorder==_voiceRecorder&&!flag){
        [self cancelActiveVoiceCapture];
        [self setStatus:@"Voice recording ended without usable audio"];
        [self changed];
    }
}
- (void)toggleVoiceRecordingForDialog:(NSString*)dialog presenter:(UIViewController*)presenter {
    if(![self canAttachTo:dialog]){[self mediaAlert:@"Connect to record a voice note." presenter:presenter];return;}
    if(_voiceRecorder.recording){
        _voiceRecorder.delegate=nil;
        [_voiceRecorder stop];
        NSString *wav=_voiceRecordWav,*dir=_voiceRecordDir,*targetDialog=_voiceRecordDialog;
        NSUInteger archGen=_archiveGeneration,recGen=_voiceRecordGen;
        _voiceCancelled=NO;
        _voiceEncoding=YES;
        _voiceRecorder=nil;_voiceRecordWav=nil;_voiceRecordDir=nil;_voiceRecordDialog=nil;
        [self changed];
        dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT,0),^{
            @autoreleasepool{
                NSData *wavData=[NSData dataWithContentsOfFile:wav options:NSDataReadingMappedIfSafe error:nil];
                NSString *oggPath=[dir stringByAppendingPathComponent:@"voice.ogg"];
                BOOL ok=NO;NSDictionary *meta=@{@"seconds":@1};
                const int16_t *pcm=NULL;size_t samples=0;uint32_t sampleRate=16000;
                if(ZFLParseWavPcm16(wavData,&pcm,&samples,&sampleRate)){
                    uint32_t durSecs=(uint32_t)MAX(1.0,ceil((double)samples/(double)sampleRate));
                    if(samples>=sampleRate/10 && samples<=(size_t)sampleRate*300u){
                        uint8_t waveOut[1024];uint32_t wn=0;
                        NSMutableDictionary *mergedMeta=[@{@"seconds":@(durSecs)} mutableCopy];
                        if(zfl_live_voice_recorder_op(2,1,durSecs,pcm,(uint32_t)samples,waveOut,sizeof(waveOut),&wn)==0&&wn>0){
                            id recMeta=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:waveOut length:wn] options:0 error:nil];
                            if([recMeta isKindOfClass:[NSDictionary class]])[mergedMeta addEntriesFromDictionary:recMeta];
                        }
                        if(!mergedMeta[@"waveform"]){
                            uint8_t barsBuf[64];uint32_t barsLen=0;
                            if(zfl_live_pcm16_waveform(pcm,(uint32_t)samples,32,barsBuf,sizeof(barsBuf),&barsLen)==0&&barsLen>0){
                                mergedMeta[@"waveform"]=[[NSData dataWithBytes:barsBuf length:barsLen] base64EncodedStringWithOptions:0];
                            }
                        }
                        meta=[mergedMeta copy];
                        if(zfl_pcm16_to_ogg_opus(pcm,samples,(int)sampleRate,oggPath.fileSystemRepresentation)){
                            ok=YES;
                        }
                    }
                }
                dispatch_async(dispatch_get_main_queue(),^{
                    self->_voiceEncoding=NO;
                    ZFLAttachmentFile *file=ok?[ZFLAttachmentFile openURL:[NSURL fileURLWithPath:oggPath]]:nil;
                    if(wav)unlink(wav.fileSystemRepresentation);
                    if(oggPath)unlink(oggPath.fileSystemRepresentation);
                    if(dir)rmdir(dir.fileSystemRepresentation);
                    if(!zfl_voice_record_current(self->_archiveGeneration,self->_voiceRecordGen,archGen,recGen,self->_voiceCancelled)){
                        [self changed];
                        return;
                    }
                    if(!ok||!file){[self attachmentAlert:presenter text:@"Voice recording was empty or encoding failed."];return;}
                    if(![self canAttachTo:targetDialog]){[self attachmentAlert:presenter text:@"Session state changed before voice send."];return;}
                    self->_attachmentPicking=YES;self->_attachmentDialog=[targetDialog copy];self->_attachmentPresenter=presenter;
                    self->_attachmentSession=self->_archiveGeneration;NSUInteger gen=++self->_attachmentGeneration;
                    [self submitAttachmentFile:file filename:@"voice.ogg" meta:meta mode:3 generation:gen];
                });
            }
        });
        return;
    }
    NSUInteger startArchGen=_archiveGeneration;
    AVAudioSession *session=[AVAudioSession sharedInstance];
    [session requestRecordPermission:^(BOOL granted){
        dispatch_async(dispatch_get_main_queue(),^{
            if(self->_archiveGeneration!=startArchGen||![self canAttachTo:dialog])return;
            if(!granted){
                zfl_live_voice_recorder_op(1,0,0,NULL,0,NULL,0,NULL);
                [self attachmentAlert:presenter text:@"Microphone permission is required for voice notes."];
                return;
            }
            NSError *sessErr=nil;
            if(![session setCategory:AVAudioSessionCategoryPlayAndRecord error:&sessErr]||![session setActive:YES error:&sessErr]){
                [self attachmentAlert:presenter text:@"Audio session unavailable for microphone capture."];
                return;
            }
            if(zfl_live_voice_recorder_op(1,1,0,NULL,0,NULL,0,NULL)!=0){
                [self attachmentAlert:presenter text:@"Voice recorder unavailable."];return;
            }
            NSString *tok=[[[NSUUID UUID] UUIDString] stringByReplacingOccurrencesOfString:@"-" withString:@""];
            NSString *dir=[NSTemporaryDirectory() stringByAppendingPathComponent:[@"zfl-voice-" stringByAppendingString:tok]];
            if(mkdir(dir.fileSystemRepresentation,0700)!=0){
                zfl_live_voice_recorder_op(3,1,0,NULL,0,NULL,0,NULL);
                [self attachmentAlert:presenter text:@"Temporary storage unavailable for voice note."];return;
            }
            NSString *wav=[dir stringByAppendingPathComponent:@"rec.wav"];
            NSDictionary *settings=@{AVFormatIDKey:@(kAudioFormatLinearPCM),AVSampleRateKey:@16000.0,AVNumberOfChannelsKey:@1,AVLinearPCMBitDepthKey:@16,AVLinearPCMIsBigEndianKey:@NO,AVLinearPCMIsFloatKey:@NO};
            NSError *err=nil;
            AVAudioRecorder *rec=[[AVAudioRecorder alloc]initWithURL:[NSURL fileURLWithPath:wav] settings:settings error:&err];
            if(rec)rec.delegate=self;
            if(!rec||![rec recordForDuration:zfl_voice_record_duration_seconds()]){
                zfl_live_voice_recorder_op(3,1,0,NULL,0,NULL,0,NULL);rmdir(dir.fileSystemRepresentation);
                [self attachmentAlert:presenter text:@"Unable to start microphone capture."];return;
            }
            self->_voiceRecordGen++;self->_voiceCancelled=NO;
            self->_voiceRecorder=rec;self->_voiceRecordDir=dir;self->_voiceRecordWav=wav;
            self->_voiceRecordDialog=[dialog copy];self->_voiceRecordStart=[NSProcessInfo processInfo].systemUptime;
            [self setStatus:@"Recording voice note — tap Voice again to send"];
            [self changed];
        });
    }];
}
- (void)cancelVoiceRecordingForDialog:(NSString*)dialog {
    if(!_voiceRecorder||![_voiceRecordDialog isEqual:dialog])return;
    [self cancelActiveVoiceCapture];
    [self setStatus:@"Voice recording cancelled"];
    [self changed];
}
- (void)openStickerPickerForDialog:(NSString*)dialog presenter:(UIViewController*)presenter {
    if(![self canAttachTo:dialog])return;
    ZFLMediaPickerViewController *picker=[[ZFLMediaPickerViewController alloc]init];
    picker.delegate=self;
    _activePickerVC=picker;
    _activePickerDialog=[dialog copy];
    NSString *dir=[self supportDirectoryPath],*acct=[self archiveAccountKey];
    if(dir.length&&acct.length){
        NSData *dD=[dir dataUsingEncoding:NSUTF8StringEncoding],*aD=[acct dataUsingEncoding:NSUTF8StringEncoding];
        uint8_t buf[16384];uint32_t n=0;
        if(zfl_live_sticker_collection_op(dD.bytes,(uint32_t)dD.length,aD.bytes,(uint32_t)aD.length,0,
            NULL,0,NULL,0,0,buf,sizeof(buf),&n)==0&&n>0&&n<=sizeof(buf)){
            id obj=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buf length:n] options:0 error:nil];
            if([obj isKindOfClass:[NSDictionary class]]){
                NSMutableArray *entries=[NSMutableArray array];
                NSArray *favs=[obj[@"favorites"] isKindOfClass:[NSArray class]]?obj[@"favorites"]:@[];
                NSArray *recs=[obj[@"recents"] isKindOfClass:[NSArray class]]?obj[@"recents"]:@[];
                for(id e in favs)if([e isKindOfClass:[NSDictionary class]])[entries addObject:e];
                for(id e in recs)if([e isKindOfClass:[NSDictionary class]])[entries addObject:e];
                [picker setStickerEntries:entries];
            }
        }
    }
    picker.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(dismissPresentedMediaPicker)];
    UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:picker];
    [presenter presentViewController:nav animated:YES completion:nil];
}
- (void)dismissPresentedMediaPicker {
    [self cancelGifRequests];
    [_activePickerVC.navigationController dismissViewControllerAnimated:YES completion:nil];
}
- (void)openBatchComposerForDialog:(NSString*)dialog presenter:(UIViewController*)presenter {
    Class cls=NSClassFromString(@"ZFLBatchComposerController");
    if(!cls||![self canAttachTo:dialog])return;
    id vc=[[cls alloc]init];
    [vc setValue:self forKey:@"backend"];
    [vc setValue:dialog forKey:@"dialogIdentifier"];
    UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:vc];
    [presenter presentViewController:nav animated:YES completion:nil];
}
- (NSDictionary*)buildSettingsDetailSnapshot {
    NSDictionary *info=[self accountProfileInfo];
    NSMutableDictionary *snap=[@{
        @"accountName": info[@"display_name"] ?: ([self activeAccountSlotId] ?: @"Primary Account"),
        @"accountJid": _currentAccountKey ?: (_coldStartInfo[@"probed_identity"] ?: @"Not linked"),
        @"connectionState": _status ?: @"Disconnected",
        @"compact": @(_compactDensity),
        @"wallpaper": _wallpaperName ?: @"Default",
        @"notificationsEnabled": @(_privacyShowAlerts),
        @"notificationsPreview": @(!_privacyRedactedAlerts),
        @"autoReconnect": @(_autoReconnectAuthorized),
        @"privacy": [_serverPrivacy copy] ?: @{},
        @"blockedSummary": [NSString stringWithFormat:@"%lu blocked", (unsigned long)_blockedDialogs.count],
        @"appLockSummary": _appLock.isConfigured ? @"Passcode enabled" : @"Off — tap to set passcode",
        @"cacheSummary": @"Bounded 48 MiB decode / 16 MiB thumb",
        @"giphyConfigured": @(ZFLReadGiphyKey().length > 0),
        @"proxySummary": _proxyURLRedacted.length ? _proxyURLRedacted : @"Direct connection"
    } mutableCopy];
    return snap;
}
- (void)refreshSettingsDetailIfVisible {
    if(_settingsDetailVC){
        [_settingsDetailVC showSettingId:_settingsDetailVC.selectedSettingId ?: @"themes" snapshotState:[self buildSettingsDetailSnapshot]];
    }
}
- (void)settingsDetail:(ZFLSettingsDetailViewController*)vc didSelectBuiltInTheme:(ZFLBuiltInTheme)theme {
    NSArray<ZFLThemePalette *> *builtins=[ZFLThemePalette allBuiltInPalettes];
    if((NSUInteger)theme<builtins.count){
        [NGTheme setCurrentThemeName:builtins[(NSUInteger)theme].name];
    }
    [[ZFLThemeManager sharedManager] applyBuiltInTheme:theme];
    [_settingsMasterVC reloadCatalog];
    [vc showSettingId:vc.selectedSettingId snapshotState:[self buildSettingsDetailSnapshot]];
}
- (void)settingsDetail:(ZFLSettingsDetailViewController*)vc didApplyCustomThemeJSON:(NSString*)customJSON {
    NSData *d=[customJSON dataUsingEncoding:NSUTF8StringEncoding];
    NSError *err=nil;
    if(!d.length||![[ZFLThemeManager sharedManager] applyCustomThemeJSON:d error:&err]){
        [self mediaAlert:err.localizedDescription?:@"Invalid custom theme JSON." presenter:vc];
        return;
    }
    [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLAppearanceDidChangeNotification" object:nil];
    [_settingsMasterVC reloadCatalog];
    [vc showSettingId:vc.selectedSettingId snapshotState:[self buildSettingsDetailSnapshot]];
}
- (void)settingsDetail:(ZFLSettingsDetailViewController*)vc didSetCompactDensity:(BOOL)compact {
    _compactDensity=compact;
    [NGTheme setCurrentDensityName:compact?@"Compact":@"Comfortable"];
    [self saveCurrentSlotPrefs];
    [vc showSettingId:vc.selectedSettingId snapshotState:[self buildSettingsDetailSnapshot]];
}
- (void)settingsDetail:(ZFLSettingsDetailViewController*)vc didSelectWallpaperName:(NSString*)wallpaperName {
    _wallpaperName=wallpaperName.length?[wallpaperName copy]:@"Default";
    [self saveCurrentSlotPrefs];
    [vc showSettingId:vc.selectedSettingId snapshotState:[self buildSettingsDetailSnapshot]];
}
- (void)settingsDetail:(ZFLSettingsDetailViewController*)vc didSetNotificationsEnabled:(BOOL)enabled preview:(BOOL)preview {
    [self updatePresenceAlerts:enabled redacted:!preview typing:_privacyTyping online:_privacyOnline readReceipts:_privacyReadReceipts];
    [self saveCurrentSlotPrefs];
    [vc showSettingId:vc.selectedSettingId snapshotState:[self buildSettingsDetailSnapshot]];
}
- (void)settingsDetail:(ZFLSettingsDetailViewController*)vc didSetAutoReconnect:(BOOL)autoReconnect {
    _autoReconnectAuthorized=autoReconnect;
    [self saveCurrentSlotPrefs];
    [_activeAccountDetailVC reloadState];
    [vc showSettingId:vc.selectedSettingId snapshotState:[self buildSettingsDetailSnapshot]];
}
- (void)settingsDetail:(ZFLSettingsDetailViewController*)vc didUpdatePrivacyCategory:(NSString*)category value:(NSString*)value {
    if(!category.length||!value.length)return;
    NSDictionary *snapState=self.privacySnapshotDict[@"state"];
    NSDictionary *res=[ZFLCoreBridge privacySnapshotOp:@{
        @"op":@"begin_set",
        @"snapshot":(snapState?:@{}),
        @"kind":category,
        @"choice":value,
    }];
    if([res[@"ok"] boolValue]&&[res[@"snapshot"] isKindOfClass:[NSDictionary class]]){
        NSMutableDictionary *md=[self.privacySnapshotDict?:@{} mutableCopy];
        md[@"state"]=res[@"snapshot"];
        self.privacySnapshotDict=md;
    }
    _serverPrivacy[category]=value;
    if([category isEqualToString:@"online"]){
        _privacyOnline=[value isEqualToString:@"all"];
    }else if([category isEqualToString:@"readreceipts"]||[category isEqualToString:@"read_receipts"]){
        _privacyReadReceipts=[value isEqualToString:@"all"];
    }
    [self saveCurrentSlotPrefs];
    if(_engine&&_connected){
        NSData *opD=[@"set" dataUsingEncoding:NSUTF8StringEncoding];
        NSData *cD=[category dataUsingEncoding:NSUTF8StringEncoding];
        NSData *vD=[value dataUsingEncoding:NSUTF8StringEncoding];
        [self enqueueEngineAction:^(zfl_live *eng){
            zfl_live_privacy_op(eng,opD.bytes,(uint32_t)opD.length,cD.bytes,(uint32_t)cD.length,vD.bytes,(uint32_t)vD.length);
        }];
        [self updatePresenceAlerts:_privacyShowAlerts redacted:_privacyRedactedAlerts typing:_privacyTyping online:_privacyOnline readReceipts:_privacyReadReceipts];
    }else{
        [self changed];
    }
    NSMutableDictionary *snap=[[self buildSettingsDetailSnapshot] mutableCopy];
    if(self.privacySnapshotDict[@"state"])snap[@"privacySnapshot"]=self.privacySnapshotDict[@"state"];
    snap[@"privacyLoaded"]=@(self.privacyLoaded);
    snap[@"privacyFetchFailed"]=@(self.privacyFetchFailed);
    [vc showSettingId:vc.selectedSettingId snapshotState:snap];
}
- (void)settingsDetailDidRequestBlockedContacts:(ZFLSettingsDetailViewController*)vc {
    ZFLRailListController *blocked=[[ZFLRailListController alloc] initWithStyle:UITableViewStylePlain];
    blocked.title=@"Blocked Contacts";
    blocked.emptyKind=ZFLPlaceholderKindEmpty;
    blocked.emptyMessage=@"No blocked contacts";
    blocked.emptySubtitle=@"Blocked contacts will appear here.";
    __weak ZFLLiveBackend *weakSelf=self;
    blocked.loadRows=^NSArray*{
        ZFLLiveBackend *b=weakSelf;
        if(!b)return @[];
        NSMutableArray *rows=[NSMutableArray array];
        for(NSString *jid in b->_blockedDialogs){
            [rows addObject:@{@"title":jid,@"subtitle":@"Blocked"}];
        }
        return rows;
    };
    [vc.navigationController pushViewController:blocked animated:YES];
}
- (void)settingsDetailDidRequestAppLockSettings:(ZFLSettingsDetailViewController*)vc {
    [_appLock presentSettingsFrom:vc];
}
- (void)settingsDetailDidRequestExportChatsZip:(ZFLSettingsDetailViewController*)vc {
    [self exportChatDialog:DialogID presenter:vc];
}
- (void)settingsDetailDidRequestExportSettingsJson:(ZFLSettingsDetailViewController*)vc {
    NSData *json=[NSJSONSerialization dataWithJSONObject:[self buildSettingsDetailSnapshot] options:NSJSONWritingPrettyPrinted error:nil];
    NSString *msg=json.length?[[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding]:@"Settings export unavailable";
    [self mediaAlert:msg presenter:vc];
}
- (void)settingsDetailDidRequestClearCache:(ZFLSettingsDetailViewController*)vc {
    [self memoryWarning:nil];
    [self mediaAlert:@"Media cache evicted." presenter:vc];
}
- (void)settingsDetailDidRequestEditGiphyKey:(ZFLSettingsDetailViewController*)vc {
    [self presentGiphySettingsFrom:vc];
}
- (void)settingsDetailDidRequestConfigureProxy:(ZFLSettingsDetailViewController*)vc {
    UIAlertController *in=[UIAlertController alertControllerWithTitle:@"Configure Network Proxy" message:@"https:// or socks5:// (credentials redacted in UI)" preferredStyle:UIAlertControllerStyleAlert];
    [in addTextFieldWithConfigurationHandler:^(UITextField *t){t.placeholder=@"socks5://127.0.0.1:9050";}];
    __weak ZFLLiveBackend *b=self;
    [in addAction:[UIAlertAction actionWithTitle:@"Clear Proxy" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *a){
        [b applyProxyURL:@"" completion:^(BOOL ok, NSString *msg){
            [b saveCurrentSlotPrefs];
            [b refreshSettingsDetailIfVisible];
            [b mediaAlert:msg presenter:vc];
        }];
    }]];
    [in addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [in addAction:[UIAlertAction actionWithTitle:@"Save" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
        [b applyProxyURL:in.textFields.firstObject.text completion:^(BOOL ok, NSString *msg){
            [b saveCurrentSlotPrefs];
            [b refreshSettingsDetailIfVisible];
            [b mediaAlert:msg presenter:vc];
        }];
    }]];
    [vc presentViewController:in animated:YES completion:nil];
}
- (void)settingsDetailDidRequestAccountManagement:(ZFLSettingsDetailViewController*)vc {
    if(_activeSplitVC){
        [_activeSplitVC selectDestination:ZFLRailDestinationAccount];
    }else{
        [self openAccountSwitcherFromBarItem:nil presenter:vc];
    }
}
- (void)settingsDetailDidRequestTechnicalDiagnostics:(ZFLSettingsDetailViewController*)vc {
    Class cls=NSClassFromString(@"ZFLControlsViewController");
    if(!cls)return;
    id ctrl=[[cls alloc]init];
    [ctrl setValue:self forKey:@"backend"];
    [vc.navigationController pushViewController:ctrl animated:YES];
}
- (void)presentControlsFrom:(UIViewController*)presenter {
    if(_activeSplitVC){
        [_activeSplitVC selectDestination:ZFLRailDestinationSettings];
        return;
    }
    ZFLSettingsSplitViewController *settingsVC=[[ZFLSettingsSplitViewController alloc]init];
    ZFLSettingsDetailViewController *detailVC=[[ZFLSettingsDetailViewController alloc]init];
    detailVC.delegate=self;
    [detailVC showSettingId:@"themes" snapshotState:[self buildSettingsDetailSnapshot]];
    _settingsMasterVC=settingsVC;
    _settingsDetailVC=detailVC;
    UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:settingsVC];
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:nav.navigationBar];
    settingsVC.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(dismissSettingsSplit)];
    __weak UINavigationController *weakNav=nav;
    __weak ZFLSettingsDetailViewController *weakDetail=detailVC;
    __weak ZFLLiveBackend *weakSelf=self;
    settingsVC.onSelectSettingId=^(NSString *settingId){
        ZFLLiveBackend *b=weakSelf;
        if(!b||!weakNav||!weakDetail)return;
        [weakDetail showSettingId:settingId snapshotState:[b buildSettingsDetailSnapshot]];
        if(weakNav.topViewController!=weakDetail){
            [weakNav pushViewController:weakDetail animated:YES];
        }
    };
    _activeControlsNav=nav;
    [presenter presentViewController:nav animated:YES completion:nil];
}
- (void)dismissSettingsSplit {
    [_activeControlsNav dismissViewControllerAnimated:YES completion:nil];
    _activeControlsNav=nil;
}
- (void)presentSearchFrom:(UIViewController*)presenter dialog:(NSString*)dialog {
    Class cls=NSClassFromString(@"ZFLSearchArchiveController");
    if(!cls)return;
    id vc=[[cls alloc]init];
    [vc setValue:self forKey:@"backend"];
    if(dialog)[vc setValue:dialog forKey:@"dialogIdentifier"];
    UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:vc];
    [presenter presentViewController:nav animated:YES completion:nil];
}
- (void)startCallToDialog:(NSString*)dialog video:(BOOL)video presenter:(UIViewController*)presenter {
    if(!_engine||!_connected||!_allowDirect||!ValidDialog(dialog)||[dialog isEqual:DialogID]){
        [self mediaAlert:@"Enable chats and groups and connect before calling." presenter:presenter];return;
    }
    AVCaptureDevice *cam=video?[AVCaptureDevice defaultDeviceWithMediaType:AVMediaTypeVideo]:nil;
    BOOL hasVideo=video&&cam!=nil;
    [[AVAudioSession sharedInstance] requestRecordPermission:^(BOOL audioGranted){
        dispatch_async(dispatch_get_main_queue(),^{
            if(!audioGranted){[self mediaAlert:@"Microphone permission is required for calling." presenter:presenter];return;}
            if(!self->_engine||!self->_connected){[self mediaAlert:@"Session disconnected." presenter:presenter];return;}
            if(zfl_live_call_start(self->_engine,[dialog dataUsingEncoding:NSUTF8StringEncoding].bytes,(uint32_t)[dialog lengthOfBytesUsingEncoding:NSUTF8StringEncoding],hasVideo?1:0,1)==0){
                self->_currentCallPeer=[dialog copy];self->_currentCallState=ZFL_VOIP_DIALING;self->_currentCallVideo=hasVideo;
                NSString *cname=[self dialogFor:dialog].title?:dialog;
                [self presentCallUIWithPeer:cname callId:@"" video:hasVideo incoming:NO presenter:presenter];
            }else{
                [self mediaAlert:@"Call could not be started (busy or unsupported)." presenter:presenter];
            }
        });
    }];
}
- (int32_t)callAction:(uint32_t)op callId:(NSString*)callId flag:(BOOL)flag {
    if(!_engine)return -2;
    NSData *cid=[(callId?:@"") dataUsingEncoding:NSUTF8StringEncoding];
    return zfl_live_call_action_ex(_engine,op,cid.bytes,(uint32_t)cid.length,flag?1:0,_currentCallGen);
}
- (void)callLinkOp:(uint32_t)op link:(NSString*)link video:(BOOL)video presenter:(UIViewController*)presenter {
    if(!_engine||!_connected||!_allowDirect){
        if(presenter)[self mediaAlert:@"Enable chats and groups and connect before using call links." presenter:presenter];
        return;
    }
    NSData *ld=[(link?:@"") dataUsingEncoding:NSUTF8StringEncoding];
    if(op==3){
        [[AVAudioSession sharedInstance] requestRecordPermission:^(BOOL granted){
            dispatch_async(dispatch_get_main_queue(),^{
                if(!granted){if(presenter)[self mediaAlert:@"Microphone permission is required." presenter:presenter];return;}
                if(!self->_engine||!self->_connected){if(presenter)[self mediaAlert:@"Session disconnected." presenter:presenter];return;}
                self->_callLinkPresenter=presenter;
                if(zfl_live_call_link_op(self->_engine,3,ld.bytes,(uint32_t)ld.length,video?1:0,1)!=0){
                    self->_callLinkPresenter=nil;
                    if(presenter)[self mediaAlert:@"Could not join call link." presenter:presenter];
                }
            });
        }];
        return;
    }
    zfl_live_call_link_op(_engine,op,ld.length?ld.bytes:NULL,(uint32_t)ld.length,video?1:0,1);
}
- (void)queryCallState:(uint32_t*)state muted:(uint32_t*)muted video:(uint32_t*)video {
    if(_engine) zfl_live_call_state(_engine,state,muted,video);
    else{if(state)*state=0;if(muted)*muted=0;if(video)*video=0;}
}
- (uint64_t)currentCallGeneration{return _currentCallGen;}
- (NSDictionary*)accountProfileInfo{return _accountProfileInfo?:@{};}
- (NSArray<NSString*>*)activeDialogIdentifiers {
    NSMutableOrderedSet *set=[NSMutableOrderedSet orderedSetWithObject:DialogID];
    for(NSString *k in _dialogSummaries)if(ValidDialog(k))[set addObject:k];
    for(NSString *k in _groupNames)if(ValidDialog(k))[set addObject:k];
    for(ZFLLiveMessage *m in _messages)if(ValidDialog(m.dialogIdentifier))[set addObject:m.dialogIdentifier];
    return set.array;
}
- (void)upsertCallHistoryEntry:(NSDictionary*)entry {
    if(![entry isKindOfClass:[NSDictionary class]])return;
    NSString *cid=[entry[@"call_id"] isKindOfClass:[NSString class]]?entry[@"call_id"]:@"";
    if(cid.length>0){
        for(NSUInteger i=0;i<_callHistory.count;i++){
            NSDictionary *old=_callHistory[i];
            if([old[@"call_id"] isKindOfClass:[NSString class]]&&[old[@"call_id"] isEqual:cid]){
                NSMutableDictionary *merged=[old mutableCopy];
                NSNumber *oldDur=[old[@"duration"] isKindOfClass:[NSNumber class]]?old[@"duration"]:@0;
                NSNumber *newDur=[entry[@"duration"] isKindOfClass:[NSNumber class]]?entry[@"duration"]:@0;
                NSNumber *oldTs=[old[@"timestamp"] isKindOfClass:[NSNumber class]]?old[@"timestamp"]:@0;
                NSNumber *newTs=[entry[@"timestamp"] isKindOfClass:[NSNumber class]]?entry[@"timestamp"]:@0;
                for(NSString *k in entry){
                    if([k isEqual:@"peer"]&&[entry[k] isKindOfClass:[NSString class]]&&![entry[k] length])continue;
                    if([k isEqual:@"duration"]){merged[k]=@(MAX(oldDur.unsignedLongLongValue,newDur.unsignedLongLongValue));continue;}
                    if([k isEqual:@"timestamp"]){merged[k]=@(MAX(oldTs.unsignedLongLongValue,newTs.unsignedLongLongValue));continue;}
                    if([k isEqual:@"is_video"]&&[old[@"is_video"] boolValue])continue;
                    merged[k]=entry[k];
                }
                [_callHistory removeObjectAtIndex:i];
                [_callHistory insertObject:[merged copy] atIndex:0];
                return;
            }
        }
    }
    [_callHistory insertObject:[entry copy] atIndex:0];
    while(_callHistory.count>128)[_callHistory removeLastObject];
}
- (NSArray<NSDictionary*>*)fetchCallHistory {
    if(_engine){
        uint8_t buf[32768];uint32_t n=0;
        if(zfl_live_call_history(_engine,buf,sizeof(buf),&n)==0&&n>0&&n<=sizeof(buf)){
            id obj=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buf length:n] options:0 error:nil];
            if([obj isKindOfClass:[NSDictionary class]]&&[obj[@"calls"] isKindOfClass:[NSArray class]]){
                for(id e in obj[@"calls"])[self upsertCallHistoryEntry:e];
            }
        }
    }
    return [_callHistory copy];
}
- (NSDictionary*)presencePreferences {
    return @{@"alerts":@(_privacyShowAlerts),@"redacted":@(_privacyRedactedAlerts),@"typing":@(_privacyTyping),@"online":@(_privacyOnline),@"read_receipts":@(_privacyReadReceipts)};
}
- (void)updatePresenceAlerts:(BOOL)alerts redacted:(BOOL)redacted typing:(BOOL)typing online:(BOOL)online readReceipts:(BOOL)readReceipts {
    _privacyShowAlerts=alerts;_privacyRedactedAlerts=redacted;_privacyTyping=typing;_privacyOnline=online;_privacyReadReceipts=readReceipts;
    if(_engine&&_connected){
        int32_t rc=zfl_live_set_presence_prefs(_engine,_lifecycle.active?1:0,alerts?1:0,redacted?1:0,typing?1:0,online?1:0);
        _presencePending=(rc==0);
        if(rc!=0)[self setStatus:@"Presence update unavailable — retry later"];
    }
}
- (void)performAccountControl:(uint32_t)op text:(NSString*)text deviceId:(uint32_t)deviceId confirmed:(BOOL)confirmed {
    if(!_engine||!_connected)return;
    NSData *txt=[(text?:@"") dataUsingEncoding:NSUTF8StringEncoding];
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_account_control(eng,op,txt.bytes,(uint32_t)txt.length,deviceId,confirmed?1:0);
    }];
}
- (void)exportChatDialog:(NSString*)dialog presenter:(UIViewController*)presenter {
    if(_appLock.isBlockingContent)return;
    UIAlertController *warning=[UIAlertController alertControllerWithTitle:@"Export chat history?"
        message:@"The exported transcript is plaintext. Anyone with the file can read it. Protected or locked content is excluded."
        preferredStyle:UIAlertControllerStyleAlert];
    [warning addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [warning addAction:[UIAlertAction actionWithTitle:@"Export Transcript" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action){
        [self startExportChatDialog:dialog presenter:presenter];
    }]];
    [presenter presentViewController:warning animated:YES completion:nil];
}
- (void)startExportChatDialog:(NSString*)dialog presenter:(UIViewController*)presenter {
    if(_appLock.isBlockingContent)return;
    if(!_archiveAccepting||!ValidDialog(dialog)){[self mediaAlert:@"Connect to export saved chat history." presenter:presenter];return;}
    if(_mediaToken||_mediaPreview||_exportTempDir||_activeExportJobId!=0){[self mediaAlert:@"An attachment or export is already open." presenter:presenter];return;}
    if([_lockedDialogs containsObject:dialog]||[_unknownPrivacyDialogs containsObject:dialog]){
        [self mediaAlert:@"Unlock chat (or wait for lock confirmation) before exporting." presenter:presenter];
        return;
    }
    NSString *subDir=[NSTemporaryDirectory() stringByAppendingPathComponent:[NSString stringWithFormat:@"zfl-export-%@",[NSUUID UUID].UUIDString]];
    if(mkdir(subDir.fileSystemRepresentation,0700)!=0){
        [self mediaAlert:@"Temporary export directory unavailable." presenter:presenter];
        return;
    }
    NSString *fname=@"ZapFast-Chat.zip";
    NSData *dData=[dialog dataUsingEncoding:NSUTF8StringEncoding],*dirData=[subDir dataUsingEncoding:NSUTF8StringEncoding],*fnData=[fname dataUsingEncoding:NSUTF8StringEncoding];
    uint64_t jobId=0;
    int32_t rc=self->_archive?zfl_live_export_start(self->_archive,dData.bytes,(uint32_t)dData.length,dirData.bytes,(uint32_t)dirData.length,fnData.bytes,(uint32_t)fnData.length,0,NULL,0,&jobId):-2;
    if(rc!=0||jobId==0){
        rmdir(subDir.fileSystemRepresentation);
        [self mediaAlert:@"Chat export failed to start." presenter:presenter];
        return;
    }
    _activeExportJobId=jobId;
    _exportTempDir=subDir;_exportDialog=[dialog copy];
    NSUInteger gen=_archiveGeneration;
    __block UIAlertController *progressAlert=[UIAlertController alertControllerWithTitle:@"Exporting Chat Archive" message:@"Building verified streaming ZIP archive…" preferredStyle:UIAlertControllerStyleAlert];
    __weak ZFLLiveBackend *weakSelf=self;
    [progressAlert addAction:[UIAlertAction actionWithTitle:@"Cancel Export" style:UIAlertActionStyleCancel handler:^(UIAlertAction *a){
        ZFLLiveBackend *b=weakSelf;
        if(b&&b->_activeExportJobId==jobId){
            zfl_live_export_cancel(jobId);
        }
    }]];
    [presenter presentViewController:progressAlert animated:YES completion:nil];
    dispatch_source_t timer=dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER,0,0,dispatch_get_main_queue());
    _activeExportTimer=timer;
    dispatch_source_set_timer(timer,dispatch_time(DISPATCH_TIME_NOW,(int64_t)(0.15*NSEC_PER_SEC)),(uint64_t)(0.15*NSEC_PER_SEC),0);
    dispatch_source_set_event_handler(timer,^{
        ZFLLiveBackend *b=weakSelf;
        if(!b||b->_activeExportJobId!=jobId){
            dispatch_source_cancel(timer);
            return;
        }
        uint8_t buf[4096];uint32_t n=0;
        int32_t prc=zfl_live_export_poll(jobId,buf,sizeof(buf),&n);
        if(prc!=0||n==0||n>sizeof(buf))return;
        id obj=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buf length:n] options:0 error:nil];
        if(![obj isKindOfClass:[NSDictionary class]]||![obj[@"done"] boolValue])return;
        dispatch_source_cancel(timer);
        if(b->_activeExportTimer==timer)b->_activeExportTimer=nil;
        b->_activeExportJobId=0;
        UIAlertController *al=progressAlert;
        progressAlert=nil;
        void(^finishUI)(void)=^{
            BOOL ok=[obj[@"ok"] boolValue];
            BOOL cancelled=[obj[@"cancelled"] boolValue];
            NSString *p=[obj[@"path"] isKindOfClass:[NSString class]]?obj[@"path"]:nil;
            if(b->_appLock.isBlockingContent||b->_archiveGeneration!=gen||[b->_lockedDialogs containsObject:dialog]||[b->_unknownPrivacyDialogs containsObject:dialog]||cancelled||!ok||!p.length){
                if(p.length)unlink(p.fileSystemRepresentation);
                [b clearMedia];
                [b mediaAlert:cancelled?@"Chat ZIP export cancelled.":@"Chat export failed or nothing to export." presenter:presenter];
                return;
            }
            NSUInteger msgs=[obj[@"exported_messages"] unsignedIntegerValue];
            NSUInteger media=[obj[@"exported_media"] unsignedIntegerValue];
            NSUInteger omitted=[obj[@"omitted_protected"] unsignedIntegerValue];
            [b setStatus:[NSString stringWithFormat:@"Exported ZIP (%lu msgs, %lu media%@)",(unsigned long)msgs,(unsigned long)media,omitted?[NSString stringWithFormat:@", %lu protected omitted",(unsigned long)omitted]:@""]];
            b->_mediaPreview=[UIDocumentInteractionController interactionControllerWithURL:[NSURL fileURLWithPath:p]];
            b->_mediaPreview.delegate=b;b->_mediaPresenter=presenter;b->_mediaPath=p;
            if(fname.length)b->_mediaPreview.name=fname;
            if(![b->_mediaPreview presentOpenInMenuFromRect:presenter.view.bounds inView:presenter.view animated:YES]){
                [b clearMedia];
                [b mediaAlert:@"Export verified, but no compatible Open-In app is available." presenter:presenter];
            }
        };
        if(al.presentingViewController){
            [al dismissViewControllerAnimated:YES completion:finishUI];
        }else{
            finishUI();
        }
    });
    dispatch_resume(timer);
}
- (void)handleMessageTap:(ZFLLiveMessage*)message presenter:(UIViewController*)presenter {
    if(!message)return;
    if(([message.renderRoute isEqual:@"lottie_fallback_placeholder"]||[message.renderRoute isEqual:@"unsupported_lottie_placeholder"])&&!message.mediaReference){
        [self mediaAlert:@"Lottie animated sticker fallback (metadata only; animation codec unsupported on iOS 9)." presenter:presenter];
        return;
    }
    if(message.mediaReference){[self openMedia:message presenter:presenter];return;}
    if([message.rich[@"kind"] isEqual:@"poll"]){
        NSArray *opts=[message.rich[@"options"] isKindOfClass:[NSArray class]]?message.rich[@"options"]:nil;
        if(opts.count>0){
            NSString *q=[message.rich[@"title"] isKindOfClass:[NSString class]]?message.rich[@"title"]:
                ([message.rich[@"question"] isKindOfClass:[NSString class]]?message.rich[@"question"]:@"Poll");
            UIAlertController *sheet=[UIAlertController alertControllerWithTitle:q message:@"Select an option to vote" preferredStyle:UIAlertControllerStyleActionSheet];
            for(id rawOpt in opts){
                NSString *nm=nil;
                if([rawOpt isKindOfClass:[NSDictionary class]]){
                    NSDictionary *opt=(NSDictionary*)rawOpt;
                    nm=[opt[@"name"] isKindOfClass:[NSString class]]?opt[@"name"]:nil;
                }else if([rawOpt isKindOfClass:[NSString class]]){
                    nm=(NSString*)rawOpt;
                }
                if(!nm.length)continue;
                [sheet addAction:[UIAlertAction actionWithTitle:nm style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self votePollMessage:message optionHashes:@[nm]];}]];
            }
            [sheet addAction:[UIAlertAction actionWithTitle:@"More actions" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self presentMessageMenu:message dialog:message.dialogIdentifier presenter:presenter];}]];
            [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
            sheet.popoverPresentationController.sourceView=presenter.view;
            [presenter presentViewController:sheet animated:YES completion:nil];
            return;
        }
    }
    [self presentMessageMenu:message dialog:message.dialogIdentifier presenter:presenter];
}
- (void)presentMessageMenu:(ZFLLiveMessage*)message dialog:(NSString*)dialog presenter:(UIViewController*)presenter {
    if(!message||!presenter.view.window)return;
    UIAlertController *sheet=[UIAlertController alertControllerWithTitle:@"Message Actions" message:nil preferredStyle:UIAlertControllerStyleActionSheet];
    BOOL canSend=[self canSendTo:dialog];
    BOOL unsupported=[message.rich[@"unsupported"] boolValue];
    if(canSend&&!message.revoked){
        if(!message.viewOnce){
            [sheet addAction:[UIAlertAction actionWithTitle:@"Reply" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self setReplyMessage:message forDialog:dialog];}]];
        }
        [sheet addAction:[UIAlertAction actionWithTitle:@"React 👍" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self performMessageOp:4 message:message text:@"👍"];}]];
        [sheet addAction:[UIAlertAction actionWithTitle:@"React ❤️" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self performMessageOp:4 message:message text:@"❤️"];}]];
        if(!message.viewOnce&&!unsupported&&message.text.length){
            [sheet addAction:[UIAlertAction actionWithTitle:@"Forward…" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
                UIAlertController *fw=[UIAlertController alertControllerWithTitle:@"Forward Message" message:@"Select destination chat" preferredStyle:UIAlertControllerStyleActionSheet];
                for(NSString *dest in [self activeDialogIdentifiers]){
                    NSString *lbl=[dest isEqual:DialogID]?@"Saved Messages (Self)":([self dialogFor:dest].title?:dest);
                    [fw addAction:[UIAlertAction actionWithTitle:lbl style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){[self forwardMessage:message toDialog:dest];}]];
                }
                [fw addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                fw.popoverPresentationController.sourceView=presenter.view;
                [presenter presentViewController:fw animated:YES completion:nil];
            }]];
        }
        if(message.isOutgoing){
            [sheet addAction:[UIAlertAction actionWithTitle:@"Edit" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
                UIAlertController *ed=[UIAlertController alertControllerWithTitle:@"Edit message" message:nil preferredStyle:UIAlertControllerStyleAlert];
                [ed addTextFieldWithConfigurationHandler:^(UITextField *tf){tf.text=message.text;}];
                [ed addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                [ed addAction:[UIAlertAction actionWithTitle:@"Save" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
                    NSString *nt=ed.textFields.firstObject.text;
                    if(nt.length)[self performMessageOp:1 message:message text:nt];
                }]];
                [presenter presentViewController:ed animated:YES completion:nil];
            }]];
            [sheet addAction:[UIAlertAction actionWithTitle:@"Delete for everyone" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *a){
                UIAlertController *cf=[UIAlertController alertControllerWithTitle:@"Delete for everyone?" message:@"This attempts to revoke the message for all participants." preferredStyle:UIAlertControllerStyleAlert];
                [cf addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                [cf addAction:[UIAlertAction actionWithTitle:@"Delete for everyone" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *x){[self performMessageOp:2 message:message text:@""];}]];
                [presenter presentViewController:cf animated:YES completion:nil];
            }]];
        }
    }
    if(canSend){
        [sheet addAction:[UIAlertAction actionWithTitle:@"Delete for me" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *a){
            [self performMessageOp:3 message:message text:@""];
        }]];
        if(message.routeKey.count>=2&&!message.revoked){
            [sheet addAction:[UIAlertAction actionWithTitle:message.starred?@"Unstar":@"Star" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
                [self performAppStateAction:5 dialog:dialog targetId:message.routeKey[1] fromMe:message.isOutgoing flag:!message.starred text:nil];
            }]];
        }
    }
    NSArray *pinIds=[[self parityPinStates][dialog][@"pinned_ids"] isKindOfClass:[NSArray class]]?[self parityPinStates][dialog][@"pinned_ids"]:@[];
    BOOL isPinnedMsg=(message.identifier.length&&[pinIds containsObject:message.identifier]);
    [sheet addAction:[UIAlertAction actionWithTitle:isPinnedMsg?@"Unpin Message":@"Pin Message" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
        [self pinMessage:message inDialog:dialog];
    }]];
    if(message.text.length){
        [sheet addAction:[UIAlertAction actionWithTitle:@"Copy Message" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
            NSString *sender=message.isOutgoing?@"Me":(message.senderName?:dialog);
            NSString *hdr=[NSString stringWithFormat:@"[%lld] %@: ",(long long)[message.date timeIntervalSince1970],sender];
            NSString *body=message.text?:@"";
            NSDictionary *res=[ZFLCoreBridge formatTranscript:@{@"copied":body,@"rows":@[@{@"header":hdr,@"body":body}]}];
            NSString *txt=([res[@"refined"] isKindOfClass:[NSString class]]&&[res[@"refined"] length])?res[@"refined"]:
                ([res[@"annotated"] isKindOfClass:[NSString class]]?res[@"annotated"]:body);
            [UIPasteboard generalPasteboard].string=txt;
            [self setStatus:@"Message copied"];
        }]];
    }
    [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    sheet.popoverPresentationController.sourceView=presenter.view;
    [presenter presentViewController:sheet animated:YES completion:nil];
}
- (void)presentDialogMenu:(NSString*)dialog presenter:(UIViewController*)presenter {
    if(!presenter.view.window||!ValidDialog(dialog))return;
    UIAlertController *sheet=[UIAlertController alertControllerWithTitle:@"Chat Actions" message:nil preferredStyle:UIAlertControllerStyleActionSheet];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Chat Info" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self presentConversationInfoForDialog:dialog presenter:presenter];}]];
    if([self canSendTo:dialog]&&_connected){
        [sheet addAction:[UIAlertAction actionWithTitle:@"Create Poll" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self presentCreatePollForDialog:dialog presenter:presenter];}]];
    }
    if([self canAttachTo:dialog]){
        [sheet addAction:[UIAlertAction actionWithTitle:@"Attach File / Photo" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self pickAttachment:dialog presenter:presenter];}]];
        [sheet addAction:[UIAlertAction actionWithTitle:@"Multi-File Batch" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self openBatchComposerForDialog:dialog presenter:presenter];}]];
        BOOL rec=[self isVoiceRecordingForDialog:dialog];
        [sheet addAction:[UIAlertAction actionWithTitle:rec?@"Stop & Send Voice":@"Record Voice PTT" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self toggleVoiceRecordingForDialog:dialog presenter:presenter];}]];
        if(rec){
            [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel Voice Recording" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *a){[self cancelVoiceRecordingForDialog:dialog];}]];
        }
        [sheet addAction:[UIAlertAction actionWithTitle:@"Stickers / Maker" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self openStickerPickerForDialog:dialog presenter:presenter];}]];
    }
    if(_allowDirect&&_connected&&![dialog isEqual:DialogID]){
        [sheet addAction:[UIAlertAction actionWithTitle:@"Voice Call" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self startCallToDialog:dialog video:NO presenter:presenter];}]];
        [sheet addAction:[UIAlertAction actionWithTitle:@"Video Call" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self startCallToDialog:dialog video:YES presenter:presenter];}]];
        [sheet addAction:[UIAlertAction actionWithTitle:@"Mark Read" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self markDialogRead:dialog];}]];
    }
    [sheet addAction:[UIAlertAction actionWithTitle:@"Manage Chat Labels" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self presentLabelsManagerForDialog:dialog presenter:presenter];}]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Copy Transcript" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self copyTranscriptForDialog:dialog];}]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Search Saved History" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self presentSearchFrom:presenter dialog:dialog];}]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Export Chat" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self exportChatDialog:dialog presenter:presenter];}]];
    if(_connected){
        BOOL archived=[_archivedDialogs containsObject:dialog],pinned=[_pinnedDialogs containsObject:dialog],muted=[_mutedDialogs containsObject:dialog],locked=[_lockedDialogs containsObject:dialog],blocked=[_blockedDialogs containsObject:dialog];
        [sheet addAction:[UIAlertAction actionWithTitle:archived?@"Unarchive Chat":@"Archive Chat" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self performAppStateAction:1 dialog:dialog targetId:nil fromMe:NO flag:!archived text:nil];}]];
        [sheet addAction:[UIAlertAction actionWithTitle:pinned?@"Unpin Chat":@"Pin Chat" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self performAppStateAction:2 dialog:dialog targetId:nil fromMe:NO flag:!pinned text:nil];}]];
        [sheet addAction:[UIAlertAction actionWithTitle:muted?@"Unmute Chat":@"Mute Chat" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self performAppStateAction:3 dialog:dialog targetId:nil fromMe:NO flag:!muted text:nil];}]];
        [sheet addAction:[UIAlertAction actionWithTitle:locked?@"Unlock Chat":@"Lock Chat" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self performAppStateAction:4 dialog:dialog targetId:nil fromMe:NO flag:!locked text:nil];}]];
        if(_allowDirect&&![dialog isEqual:DialogID]&&!ValidGroup(dialog)){
            [sheet addAction:[UIAlertAction actionWithTitle:blocked?@"Unblock Contact":@"Block Contact" style:blocked?UIAlertActionStyleDefault:UIAlertActionStyleDestructive handler:^(UIAlertAction *a){[self performAppStateAction:7 dialog:dialog targetId:nil fromMe:NO flag:!blocked text:nil];}]];
        }
        [sheet addAction:[UIAlertAction actionWithTitle:@"Disappearing Timer" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
            UIAlertController *t=[UIAlertController alertControllerWithTitle:@"Disappearing Timer" message:nil preferredStyle:UIAlertControllerStyleActionSheet];
            for(NSArray *p in @[@[@"Off",@0],@[@"24 Hours",@86400],@[@"7 Days",@604800],@[@"90 Days",@7776000]]){
                [t addAction:[UIAlertAction actionWithTitle:p[0] style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
                    (void)x;
                    [self setChatEphemeralSeconds:[p[1] unsignedIntValue] forDialog:dialog];
                }]];
            }
            [t addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
            t.popoverPresentationController.sourceView=presenter.view;
            [presenter presentViewController:t animated:YES completion:nil];
        }]];
        if(ValidGroup(dialog)){
            [sheet addAction:[UIAlertAction actionWithTitle:@"Group Admin" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
                UIAlertController *ga=[UIAlertController alertControllerWithTitle:@"Group Admin" message:nil preferredStyle:UIAlertControllerStyleActionSheet];
                [ga addAction:[UIAlertAction actionWithTitle:@"Set Subject" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
                    UIAlertController *in=[UIAlertController alertControllerWithTitle:@"Group Subject" message:nil preferredStyle:UIAlertControllerStyleAlert];
                    [in addTextFieldWithConfigurationHandler:nil];
                    [in addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                    [in addAction:[UIAlertAction actionWithTitle:@"Save" style:UIAlertActionStyleDefault handler:^(UIAlertAction *s){[self performGroupAction:7 dialog:dialog target:nil text:in.textFields.firstObject.text flag:NO];}]];
                    [presenter presentViewController:in animated:YES completion:nil];
                }]];
                for(NSArray *mSpec in @[@[@"Add Member",@1],@[@"Remove Member",@2],@[@"Promote Admin",@3],@[@"Demote Admin",@4]]){
                    [ga addAction:[UIAlertAction actionWithTitle:mSpec[0] style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
                        UIAlertController *in=[UIAlertController alertControllerWithTitle:mSpec[0] message:@"Enter member JID (digits@s.whatsapp.net or id@lid)" preferredStyle:UIAlertControllerStyleAlert];
                        [in addTextFieldWithConfigurationHandler:^(UITextField *tf){tf.placeholder=@"15551234567@s.whatsapp.net";}];
                        [in addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                        [in addAction:[UIAlertAction actionWithTitle:@"Apply" style:UIAlertActionStyleDefault handler:^(UIAlertAction *s){
                            [self performGroupAction:[mSpec[1] unsignedIntValue] dialog:dialog target:in.textFields.firstObject.text text:nil flag:NO];
                        }]];
                        [presenter presentViewController:in animated:YES completion:nil];
                    }]];
                }
                [ga addAction:[UIAlertAction actionWithTitle:@"Lock Group Info (Admins Only)" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){[self performGroupAction:5 dialog:dialog target:nil text:nil flag:YES];}]];
                [ga addAction:[UIAlertAction actionWithTitle:@"Unlock Group Info" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){[self performGroupAction:5 dialog:dialog target:nil text:nil flag:NO];}]];
                [ga addAction:[UIAlertAction actionWithTitle:@"Admins-Only Messages" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){[self performGroupAction:6 dialog:dialog target:nil text:nil flag:YES];}]];
                [ga addAction:[UIAlertAction actionWithTitle:@"All Members Send" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){[self performGroupAction:6 dialog:dialog target:nil text:nil flag:NO];}]];
                [ga addAction:[UIAlertAction actionWithTitle:@"Leave Group" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *x){
                    UIAlertController *cf=[UIAlertController alertControllerWithTitle:@"Leave Group?" message:@"Are you sure you want to leave this group?" preferredStyle:UIAlertControllerStyleAlert];
                    [cf addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                    [cf addAction:[UIAlertAction actionWithTitle:@"Leave" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *s){[self performGroupAction:8 dialog:dialog target:nil text:nil flag:NO];}]];
                    [presenter presentViewController:cf animated:YES completion:nil];
                }]];
                [ga addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                ga.popoverPresentationController.sourceView=presenter.view;
                [presenter presentViewController:ga animated:YES completion:nil];
            }]];
        }
    }
    [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    sheet.popoverPresentationController.sourceView=presenter.view;
    [presenter presentViewController:sheet animated:YES completion:nil];
}
- (void)presentChatsMenuFrom:(UIViewController*)presenter {
    if(!presenter.view.window)return;
    UIAlertController *sheet=[UIAlertController alertControllerWithTitle:@"ZapFast Menu" message:nil preferredStyle:UIAlertControllerStyleActionSheet];
    [sheet addAction:[UIAlertAction actionWithTitle:@"New Chat" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self presentNewChatFrom:presenter];}]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Open Link / Number (wa.me)" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
        UIAlertController *in=[UIAlertController alertControllerWithTitle:@"Open Link or Phone" message:@"Enter wa.me link, whatsapp:// URL, or phone number" preferredStyle:UIAlertControllerStyleAlert];
        [in addTextFieldWithConfigurationHandler:^(UITextField *t){t.placeholder=@"https://wa.me/15551234567?text=Hi";}];
        [in addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
        [in addAction:[UIAlertAction actionWithTitle:@"Open" style:UIAlertActionStyleDefault handler:^(UIAlertAction *s){
            [self openTargetURL:in.textFields.firstObject.text?:@"" presenter:presenter];
        }]];
        [presenter presentViewController:in animated:YES completion:nil];
    }]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Manage Labels" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self presentLabelsManagerForDialog:nil presenter:presenter];}]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Search Saved Chats" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self presentSearchFrom:presenter dialog:nil];}]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Settings" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){[self presentControlsFrom:presenter];}]];
    if(_connected&&_allowDirect){
        [sheet addAction:[UIAlertAction actionWithTitle:@"Save Contact" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
            UIAlertController *in=[UIAlertController alertControllerWithTitle:@"Save Contact" message:@"Enter JID (digits@s.whatsapp.net) and Display Name" preferredStyle:UIAlertControllerStyleAlert];
            [in addTextFieldWithConfigurationHandler:^(UITextField *t){t.placeholder=@"15551234567@s.whatsapp.net";}];
            [in addTextFieldWithConfigurationHandler:^(UITextField *t){t.placeholder=@"Display Name";}];
            [in addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
            [in addAction:[UIAlertAction actionWithTitle:@"Save" style:UIAlertActionStyleDefault handler:^(UIAlertAction *s){
                [self saveContactDialog:in.textFields[0].text name:in.textFields[1].text];
            }]];
            [presenter presentViewController:in animated:YES completion:nil];
        }]];
        [sheet addAction:[UIAlertAction actionWithTitle:@"New Group" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
            UIAlertController *in=[UIAlertController alertControllerWithTitle:@"Create Group" message:@"Enter Subject and comma-separated participant JIDs" preferredStyle:UIAlertControllerStyleAlert];
            [in addTextFieldWithConfigurationHandler:^(UITextField *t){t.placeholder=@"Group Subject";}];
            [in addTextFieldWithConfigurationHandler:^(UITextField *t){t.placeholder=@"15550001@s.whatsapp.net,...";}];
            [in addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
            [in addAction:[UIAlertAction actionWithTitle:@"Create" style:UIAlertActionStyleDefault handler:^(UIAlertAction *s){
                NSArray *parts=[in.textFields[1].text componentsSeparatedByString:@","];
                [self createGroupWithSubject:in.textFields[0].text participants:parts];
            }]];
            [presenter presentViewController:in animated:YES completion:nil];
        }]];
    }
    [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    sheet.popoverPresentationController.sourceView=presenter.view;
    [presenter presentViewController:sheet animated:YES completion:nil];
}
- (void)searchArchiveQuery:(NSString*)query dialog:(NSString*)dialog completion:(void(^)(NSArray*))completion {
    [self searchArchiveQuery:query dialog:dialog beforeTimestamp:0 beforeSeq:0 completion:^(NSDictionary *res){
        if(completion)completion([res[@"rows"] isKindOfClass:[NSArray class]]?res[@"rows"]:@[]);
    }];
}
- (void)searchArchiveQuery:(NSString*)query dialog:(NSString*)dialog beforeTimestamp:(int64_t)beforeTimestamp beforeSeq:(int64_t)beforeSeq completion:(void(^)(NSDictionary*))completion {
    if(!_archiveAccepting||!query.length){if(completion)completion(@{@"rows":@[],@"more":@NO,@"error":@YES});return;}
    if(dialog.length&&([_lockedDialogs containsObject:dialog]||[_unknownPrivacyDialogs containsObject:dialog])){
        if(completion)completion(@{@"rows":@[],@"more":@NO,@"error":@YES});
        return;
    }
    NSMutableSet *excluded=[_lockedDialogs mutableCopy];
    [excluded unionSet:_unknownPrivacyDialogs];
    NSArray *locked=[excluded allObjects];
    NSData *qData=[query dataUsingEncoding:NSUTF8StringEncoding];
    NSData *dData=dialog.length?[dialog dataUsingEncoding:NSUTF8StringEncoding]:[NSData data];
    NSData *lData=[[locked componentsJoinedByString:@","] dataUsingEncoding:NSUTF8StringEncoding];
    NSUInteger gen=_archiveGeneration;
    dispatch_async(_archiveQueue,^{
        uint8_t buf[65536];uint32_t n=0;
        int32_t rc=self->_archive?zfl_personal_archive_search_ex(self->_archive,dData.bytes,(uint32_t)dData.length,
            qData.bytes,(uint32_t)qData.length,lData.bytes,(uint32_t)lData.length,beforeTimestamp,beforeSeq,24,
            buf,sizeof(buf),&n):-2;
        NSDictionary *parsed=nil;
        if(rc==0&&n>0&&n<=sizeof(buf)){
            id obj=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buf length:n] options:0 error:nil];
            if([obj isKindOfClass:[NSDictionary class]]&&[obj[@"rows"] isKindOfClass:[NSArray class]])parsed=obj;
        }
        dispatch_async(dispatch_get_main_queue(),^{
            if(self->_archiveGeneration!=gen||!parsed){
                if(completion)completion(@{@"rows":@[],@"more":@NO,@"error":@YES});
                return;
            }
            if(completion)completion(parsed);
        });
    });
}
- (NSString*)activeAccountSlotId {
    return _activeAccountSlot?:@"primary";
}
- (NSArray<ZFLAccountSummaryItem*>*)accountSummaryItems {
    NSMutableArray *items=[NSMutableArray arrayWithCapacity:_accountSlots.count];
    for(NSDictionary *slot in _accountSlots){
        ZFLAccountSummaryItem *item=[[ZFLAccountSummaryItem alloc]init];
        item.accountId=slot[@"slot"]?:@"primary";
        item.displayName=slot[@"label"]?:@"Account";
        BOOL isActive=[item.accountId isEqualToString:[self activeAccountSlotId]]&&!_stagedAccountSlot;
        NSDictionary *probe=[self probeSessionAtPath:[[self sessionDirectoryForSlot:item.accountId] stringByAppendingPathComponent:@"zfl-session.sqlite"]];
        int32_t st=[probe[@"status"] intValue];
        NSString *pn=[probe[@"account"] isKindOfClass:[NSString class]]?probe[@"account"]:([probe[@"pn"] isKindOfClass:[NSString class]]?probe[@"pn"]:nil);
        NSString *sub=pn.length?pn:([slot[@"subtitle"] isKindOfClass:[NSString class]]?slot[@"subtitle"]:nil);
        if(isActive&&self.archiveAccountKey.length)sub=self.archiveAccountKey;
        if(!sub.length){
            if(st==1)sub=@"Linked session";
            else if(st==2||st==-2)sub=@"Needs session reset";
            else sub=@"Not linked";
        }
        item.subtitle=sub;
        item.active=isActive;
        item.connected=isActive&&_connected;
        if(isActive){
            NSUInteger total=0;for(NSNumber *n in _unread.allValues)total+=n.unsignedIntegerValue;
            item.unreadCount=total;
        }
        [items addObject:item];
    }
    return items;
}
- (NSString*)createNewAccountSlotWithLabel:(NSString*)label {
    if(_accountSlots.count>=8)return nil;
    uint32_t rnd=0;
    (void)SecRandomCopyBytes(kSecRandomDefault,sizeof(rnd),(uint8_t*)&rnd);
    NSString *slotId=[NSString stringWithFormat:@"slot-%08x",rnd];
    NSString *cleanLabel=label.length?[label copy]:[NSString stringWithFormat:@"Account %lu",(unsigned long)(_accountSlots.count+1)];
    [_accountSlots addObject:[@{@"slot":slotId,@"label":cleanLabel,@"active":@NO} mutableCopy]];
    [self saveAccountRoster];
    return slotId;
}
- (void)beginTransactionalAddAccountFrom:(UIViewController*)presenter {
    if(_accountSlots.count>=8){
        [self mediaAlert:@"Maximum account limit reached." presenter:presenter];
        return;
    }
    if(_engine||_lifecycle.running){
        [self mediaAlert:@"Disconnect the active session before linking another account." presenter:presenter];
        return;
    }
    uint32_t rnd=0;
    (void)SecRandomCopyBytes(kSecRandomDefault,sizeof(rnd),(uint8_t*)&rnd);
    NSString *slotId=[NSString stringWithFormat:@"slot-%08x",rnd];
    NSString *cleanLabel=[NSString stringWithFormat:@"Account %lu",(unsigned long)(_accountSlots.count+1)];
    _stagedAccountSlot=[@{@"slot":slotId,@"label":cleanLabel,@"active":@NO} mutableCopy];
    [self closePersonalArchive];
    if(![self configurePathsForSlot:slotId]){
        _stagedAccountSlot=nil;
        [self configurePathsForSlot:_activeAccountSlot];
        [self mediaAlert:@"Could not prepare isolated storage for the new account." presenter:presenter];
        return;
    }
    _connected=NO;_terminal=NO;_stopping=NO;_code=nil;_codeExpiry=nil;
    [self openLinkingWizardFrom:presenter];
}
- (void)cancelStagedAccountIfIncomplete {
    if(!_stagedAccountSlot)return;
    if(_engine||_lifecycle.running){
        [self stop];
        return;
    }
    NSString *stagedSlot=_stagedAccountSlot[@"slot"];
    if(stagedSlot.length){
        NSString *sdir=[self sessionDirectoryForSlot:stagedSlot];
        if(sdir.length)[[NSFileManager defaultManager] removeItemAtPath:sdir.stringByDeletingLastPathComponent error:nil];
    }
    _stagedAccountSlot=nil;
    [self configurePathsForSlot:_activeAccountSlot];
    [self applyPrefsForSlot:_activeAccountSlot];
    _coldStartBootstrapped=NO;
    [self evaluateAndRestoreColdStartIfIdle];
}
- (BOOL)finalizeSwitchToSlot:(NSString*)slotId {
    NSMutableDictionary *target=nil;
    for(NSMutableDictionary *d in _accountSlots){
        if([d[@"slot"] isEqualToString:slotId]){target=d;break;}
    }
    if(!target)return NO;
    NSString *prevSlot=[_activeAccountSlot copy];
    NSString *prevSession=[_session copy];
    if(![self configurePathsForSlot:slotId]){
        if(prevSlot.length)[self configurePathsForSlot:prevSlot];
        else _session=prevSession;
        [self setStatus:@"Account switch failed — kept active account"];
        return NO;
    }
    [self closePersonalArchive];
    for(NSMutableDictionary *d in _accountSlots){
        d[@"active"]=@([d[@"slot"] isEqualToString:slotId]);
    }
    _activeAccountSlot=[slotId copy];
    [self saveAccountRoster];
    [self applyPrefsForSlot:_activeAccountSlot];
    [self resetPerAccountTransientState:nil];
    _connected=NO;_terminal=NO;_stopping=NO;_code=nil;_codeExpiry=nil;_coldStartBootstrapped=NO;
    if(_railChatDetail){
        Class cls=NSClassFromString(@"NGChatPlaceholderViewController");
        if(cls)[_railChatDetail setViewControllers:@[[[cls alloc] init]] animated:NO];
    }
    [self setStatus:[NSString stringWithFormat:@"Switched to %@",target[@"label"]?:_activeAccountSlot]];
    [self evaluateAndRestoreColdStartIfIdle];
    [self refreshSettingsDetailIfVisible];
    [_activeAccountDetailVC reloadState];
    [self refreshCallsListController];
    return YES;
}
- (BOOL)switchAccountToSlot:(NSString*)slotId {
    if(!slotId.length||([slotId isEqualToString:_activeAccountSlot]&&!_stagedAccountSlot))return YES;
    NSMutableDictionary *target=nil;
    for(NSMutableDictionary *d in _accountSlots){
        if([d[@"slot"] isEqualToString:slotId]){target=d;break;}
    }
    if(!target)return NO;
    [self saveCurrentSlotPrefs];
    _stagedAccountSlot=nil;
    if(_engine||_lifecycle.running){
        _pendingSwitchSlotId=[slotId copy];
        [self stop];
        [self setStatus:[NSString stringWithFormat:@"Disconnecting before switching to %@…",target[@"label"]?:slotId]];
        return YES;
    }
    return [self finalizeSwitchToSlot:slotId];
}
- (void)openAccountSwitcherFromBarItem:(UIBarButtonItem*)item presenter:(UIViewController*)presenter {
    if(!presenter)return;
    ZFLAccountSwitcherPopover *pop=[[ZFLAccountSwitcherPopover alloc]initWithStyle:UITableViewStylePlain];
    pop.delegate=self;
    [pop updateAccounts:[self accountSummaryItems]];
    UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:pop];
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:nav.navigationBar];
    pop.title=@"Accounts";
    pop.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(dismissAccountSwitcher:)];
    nav.modalPresentationStyle=UIModalPresentationPopover;
    if(nav.popoverPresentationController){
        if(item)nav.popoverPresentationController.barButtonItem=item;
        else{
            nav.popoverPresentationController.sourceView=presenter.view;
            nav.popoverPresentationController.sourceRect=CGRectMake(24,24,1,1);
        }
    }
    [presenter presentViewController:nav animated:YES completion:nil];
}
- (void)dismissAccountSwitcher:(id)sender {
    UIViewController *root=[UIApplication sharedApplication].keyWindow.rootViewController;
    if(root.presentedViewController)[root dismissViewControllerAnimated:YES completion:nil];
}
- (void)accountSwitcher:(ZFLAccountSwitcherPopover*)vc didSelectAccountId:(NSString*)accountId {
    if(vc.navigationController.presentingViewController){
        [vc.navigationController dismissViewControllerAnimated:YES completion:^{
            [self switchAccountToSlot:accountId];
        }];
    }else{
        [self switchAccountToSlot:accountId];
        [vc updateAccounts:[self accountSummaryItems]];
    }
}
- (void)accountSwitcherDidRequestAddAccount:(ZFLAccountSwitcherPopover*)vc {
    UIViewController *host=vc.navigationController.presentingViewController ?: _activeSplitVC;
    if(vc.navigationController.presentingViewController){
        [vc.navigationController dismissViewControllerAnimated:YES completion:^{
            [self beginTransactionalAddAccountFrom:host];
        }];
    }else{
        [self beginTransactionalAddAccountFrom:host];
    }
}
- (void)accountSwitcherDidRequestManageActiveAccount:(ZFLAccountSwitcherPopover*)vc {
    if(vc.navigationController.presentingViewController){
        [vc.navigationController dismissViewControllerAnimated:YES completion:^{
            if(self->_activeSplitVC)[self->_activeSplitVC selectDestination:ZFLRailDestinationAccount];
        }];
    }else if(_activeSplitVC){
        [_activeSplitVC selectDestination:ZFLRailDestinationAccount];
    }
}
- (NSDictionary*)accountDetailSnapshot {
    NSDictionary *activeSlot=nil;
    for(NSDictionary *d in _accountSlots){
        if([d[@"slot"] isEqualToString:_activeAccountSlot]){activeSlot=d;break;}
    }
    NSDictionary *probe=[self probeSessionAtPath:_session];
    int32_t st=[probe[@"status"] intValue];
    NSString *pn=[probe[@"account"] isKindOfClass:[NSString class]]?probe[@"account"]:([probe[@"pn"] isKindOfClass:[NSString class]]?probe[@"pn"]:nil);
    NSString *identity=pn.length?pn:(_currentAccountKey?:activeSlot[@"subtitle"]);
    return @{
        @"label": activeSlot[@"label"] ?: @"Primary Account",
        @"account": identity ?: @"",
        @"status": _status ?: @"Checking session…",
        @"session_status": @(st),
        @"connected": @(_connected),
        @"active": @(_engine != NULL),
        @"requires_quarantine": @(_serverUnlinked || st == 2 || st == -2),
        @"direct_consent": @(_allowDirect),
        @"auto_connect": @(_autoReconnectAuthorized)
    };
}
- (void)accountDetailDidRequestReconnect:(ZFLAccountDetailViewController*)vc direct:(BOOL)direct autoConnect:(BOOL)autoConnect {
    _allowDirect=direct;
    _autoReconnectAuthorized=autoConnect;
    [self saveCurrentSlotPrefs];
    [self start:nil direct:direct foregroundReconnect:autoConnect];
    [vc reloadState];
}
- (void)accountDetailDidRequestDisconnect:(ZFLAccountDetailViewController*)vc {
    [self stop];
    [vc reloadState];
}
- (void)accountDetailDidRequestOpenLinking:(ZFLAccountDetailViewController*)vc {
    [self openLinkingWizardFrom:vc];
}
- (void)accountDetailDidRequestQuarantineReset:(ZFLAccountDetailViewController*)vc {
    [self quarantineAndResetSession];
    [vc reloadState];
}
- (void)accountDetailDidRequestUnlinkDevice:(ZFLAccountDetailViewController*)vc {
    _serverUnlinked=YES;_autoReconnectAuthorized=NO;
    [self saveCurrentSlotPrefs];
    [self performAccountControl:4 text:@"" deviceId:1 confirmed:YES];
    [vc reloadState];
}
- (void)accountDetailDidRequestAccountSwitcher:(ZFLAccountDetailViewController*)vc sourceView:(UIView*)sourceView {
    UIBarButtonItem *barBtn=vc.navigationItem.leftBarButtonItem;
    [self openAccountSwitcherFromBarItem:barBtn presenter:vc];
}
- (void)accountDetail:(ZFLAccountDetailViewController*)vc didUpdateDirectConsent:(BOOL)direct autoConnect:(BOOL)autoConnect {
    _allowDirect=direct;
    _autoReconnectAuthorized=autoConnect;
    [self saveCurrentSlotPrefs];
    [self refreshSettingsDetailIfVisible];
    if(!_engine&&_currentAccountKey.length){
        [self closePersonalArchive];
        [self openPersonalArchive:_currentAccountKey readOnly:YES];
    }
    [vc reloadState];
}
- (void)openLinkingWizardFrom:(UIViewController*)presenter {
    if(!presenter)return;
    ZFLLoginLinkingViewController *wiz=[[ZFLLoginLinkingViewController alloc]init];
    wiz.delegate=self;
    _activeLinkingVC=wiz;
    if(_stagedAccountSlot){
        NSString *lbl=_stagedAccountSlot[@"label"]?:@"New Account";
        [wiz configureAccountContextTitle:[NSString stringWithFormat:@"Link %@",lbl]
                                 subtitle:@"Scan QR or request code with WhatsApp. Cancelling keeps your active account."
                              cancelTitle:@"Cancel Add Account"];
    }
    if(_code.length)[wiz displayPhonePairingCode:_code statusText:_status?:@"Enter code in WhatsApp"];
    wiz.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(dismissLinkingWizard)];
    UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:wiz];
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:nav.navigationBar];
    [presenter presentViewController:nav animated:YES completion:nil];
}
- (void)dismissLinkingWizard {
    BOOL rollback=(_stagedAccountSlot!=nil&&!_connected);
    [_activeLinkingVC.navigationController dismissViewControllerAnimated:YES completion:^{
        if(rollback)[self cancelStagedAccountIfIncomplete];
    }];
}
- (void)loginLinking:(ZFLLoginLinkingViewController*)vc didRequestPhoneCodeForNumber:(NSString*)e164 {
    [self start:e164 direct:YES];
}
- (void)loginLinkingDidRequestRefreshQR:(ZFLLoginLinkingViewController*)vc {
    [self start:nil direct:YES];
}
- (void)loginLinkingDidRequestStartOver:(ZFLLoginLinkingViewController*)vc {
    if(_stagedAccountSlot){
        [self dismissLinkingWizard];
        return;
    }
    [self quarantineAndResetSession];
}
- (void)mediaPicker:(ZFLMediaPickerViewController*)picker didSelectEmoji:(NSString*)emoji {
    NSString *dlg=_activePickerDialog;
    [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLInsertComposerEmoji" object:self userInfo:@{@"dialog":dlg?:@"",@"emoji":emoji?:@""}];
    [self dismissPresentedMediaPicker];
}
- (void)mediaPicker:(ZFLMediaPickerViewController*)picker didSelectStickerPath:(NSString*)path {
    NSString *dlg=_activePickerDialog;
    if(dlg.length&&path.length){
        NSURL *u=[path hasPrefix:@"/"]?[NSURL fileURLWithPath:path]:[NSURL URLWithString:path];
        if(u){
            ZFLAttachmentFile *f=[ZFLAttachmentFile openURL:u];
            ZFLAttachmentFile *spool=[ZFLAttachmentFile scratch];
            if(f&&spool&&ZFLSpoolRoom(spool,f.length,0)){
                NSData *route=[dlg dataUsingEncoding:NSUTF8StringEncoding];
                NSData *fn=[@"sticker.webp" dataUsingEncoding:NSUTF8StringEncoding];
                dispatch_async(_actionQueue,^{
                    [self->_engineLock lock];
                    zfl_live *eng=self->_engine;
                    if(eng)zfl_live_send_file(eng,route.bytes,(uint32_t)route.length,2,fn.bytes,(uint32_t)fn.length,f.fd,spool.fd,(const uint8_t*)"{}",2);
                    [self->_engineLock unlock];
                });
            }
        }
    }
    [self dismissPresentedMediaPicker];
}
- (void)presentGiphySettingsFrom:(UIViewController*)presenter {
    UIAlertController *settings=[UIAlertController alertControllerWithTitle:@"GIPHY API Key"
        message:@"With a key configured, GIF searches are sent to GIPHY." preferredStyle:UIAlertControllerStyleAlert];
    [settings addTextFieldWithConfigurationHandler:^(UITextField *field){
        field.placeholder=@"API key";field.secureTextEntry=YES;field.autocorrectionType=UITextAutocorrectionTypeNo;
    }];
    __weak UIAlertController *weakSettings=settings;
    [settings addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [settings addAction:[UIAlertAction actionWithTitle:@"Clear Key" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *action){
        if(!ZFLWriteGiphyKey(@""))[self mediaAlert:@"The GIPHY key could not be removed." presenter:presenter];
    }]];
    [settings addAction:[UIAlertAction actionWithTitle:@"Save" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action){
        UITextField *field=weakSettings.textFields.firstObject;
        NSString *key=[field.text stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
        field.text=@"";
        if(!key.length||!ZFLWriteGiphyKey(key))[self mediaAlert:@"The GIPHY key is invalid or could not be saved." presenter:presenter];
    }]];
    [presenter presentViewController:settings animated:YES completion:nil];
}
- (void)cancelGifRequests {
    ++_gifGeneration;
    [_gifCatalogRequest cancel];_gifCatalogRequest=nil;
    [_gifDownload cancel];_gifDownload=nil;
    [_gifPreview stopPreview];
    _gifOffset=nil;
}
- (void)mediaPickerDidClose:(ZFLMediaPickerViewController*)picker {
    if(picker==_activePickerVC)[self cancelGifRequests];
}
- (void)mediaPickerDidRequestNextGifPage:(ZFLMediaPickerViewController*)picker {
    if(picker!=_activePickerVC||picker.selectedTab!=ZFLPickerTabGif||_gifCatalogRequest||!_gifOffset||_appLock.isBlockingContent)return;
    NSString *key=ZFLReadGiphyKey();
    if(!key.length){[picker setGifStatus:@"Add a GIPHY API key in Settings."];return;}
    uint32_t offset=_gifOffset.unsignedIntValue;
    NSUInteger generation=_gifGeneration;
    _gifOffset=nil;
    __weak ZFLLiveBackend *weakSelf=self;
    __weak ZFLMediaPickerViewController *weakPicker=picker;
    _gifCatalogRequest=[ZFLGiphyRequest catalogWithKey:key query:_gifQuery?:@"" offset:offset completion:^(NSDictionary *page,NSString *error){
        ZFLLiveBackend *b=weakSelf;
        ZFLMediaPickerViewController *current=weakPicker;
        if(!b||!current||b->_gifGeneration!=generation||current!=b->_activePickerVC||current.selectedTab!=ZFLPickerTabGif)return;
        b->_gifCatalogRequest=nil;
        if(error){[current setGifStatus:error];return;}
        NSArray *rows=[page[@"rows"] isKindOfClass:[NSArray class]]?page[@"rows"]:@[];
        [b->_gifResults addObjectsFromArray:rows];
        if(b->_gifResults.count>120)[b->_gifResults removeObjectsInRange:NSMakeRange(0,b->_gifResults.count-120)];
        if([page[@"next"] isKindOfClass:[NSNumber class]])b->_gifOffset=page[@"next"];
        [current setGifResults:b->_gifResults];
        [current setGifStatus:b->_gifResults.count?@"Powered by GIPHY":@"No compatible GIFs found"];
    }];
}
- (void)mediaPicker:(ZFLMediaPickerViewController*)picker didSelectGifReference:(NSDictionary*)gifMeta {
    if(picker!=_activePickerVC||_gifDownload||_appLock.isBlockingContent)return;
    NSString *dialog=[_activePickerDialog copy];
    if(![self canAttachTo:dialog])return;
    NSUInteger generation=_gifGeneration,session=_archiveGeneration;
    NSString *url=[gifMeta[@"url"] isKindOfClass:[NSString class]]?gifMeta[@"url"]:nil;
    uint64_t bytes=[gifMeta[@"bytes"] unsignedLongLongValue];
    if(!url||!bytes)return;
    [picker setGifStatus:@"Downloading GIF preview…"];
    __weak ZFLLiveBackend *weakSelf=self;
    __weak ZFLMediaPickerViewController *weakPicker=picker;
    _gifDownload=[ZFLGiphyRequest videoWithURL:url size:bytes completion:^(NSURL *file,NSString *error){
        ZFLLiveBackend *b=weakSelf;
        ZFLMediaPickerViewController *current=weakPicker;
        if(!b||!current||b->_gifGeneration!=generation||b->_archiveGeneration!=session
           ||current!=b->_activePickerVC||current.selectedTab!=ZFLPickerTabGif||!current.view.window){
            if(file){unlink(file.fileSystemRepresentation);rmdir(file.URLByDeletingLastPathComponent.fileSystemRepresentation);}
            return;
        }
        b->_gifDownload=nil;
        if(!file){[current setGifStatus:error?:@"GIF preview unavailable."];return;}
        [current setGifStatus:@"Powered by GIPHY"];
        ZFLGifPreview *preview=[[ZFLGifPreview alloc] initWithFile:file title:gifMeta[@"title"]];
        b->_gifPreview=preview;
        preview.sendFile=^(NSURL *owned){
            ZFLLiveBackend *backend=weakSelf;
            ZFLMediaPickerViewController *host=weakPicker;
            if(!backend||!host||backend->_appLock.isBlockingContent||backend->_archiveGeneration!=session||
               ![backend canAttachTo:dialog])return;
            ZFLAttachmentFile *source=[ZFLAttachmentFile openURL:owned];
            if(!source){[backend mediaAlert:@"The GIF could not be opened for sending." presenter:host];return;}
            backend->_attachmentPicking=YES;
            backend->_attachmentDialog=dialog;
            backend->_attachmentPresenter=host;
            backend->_attachmentSession=session;
            NSUInteger attempt=++backend->_attachmentGeneration;
            dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT,0),^{
                NSDictionary *metadata=ZFLFileAVInfo(owned,YES);
                dispatch_async(dispatch_get_main_queue(),^{
                    if(![backend attachmentCurrent:attempt])return;
                    [backend submitAttachmentFile:source filename:@"GIF.mp4" meta:metadata mode:4 generation:attempt];
                    [backend dismissPresentedMediaPicker];
                });
            });
        };
        [current.navigationController pushViewController:preview animated:YES];
    }];
    if(!_gifDownload)[picker setGifStatus:@"GIF preview unavailable."];
}
- (void)mediaPickerDidRequestImportStickerPack:(ZFLMediaPickerViewController*)picker {
    Class cls=NSClassFromString(@"ZFLStickerViewController");
    if(!cls)return;
    id vc=[[cls alloc]init];
    [vc setValue:self forKey:@"backend"];
    [vc setValue:_activePickerDialog?:DialogID forKey:@"dialogIdentifier"];
    [picker.navigationController pushViewController:vc animated:YES];
}
- (void)mediaPicker:(ZFLMediaPickerViewController*)picker didSearchQuery:(NSString*)query tab:(ZFLPickerTab)tab {
    [self cancelGifRequests];
    if(tab==ZFLPickerTabGif){
        _gifQuery=[query stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
        _gifResults=[NSMutableArray array];
        _gifOffset=@0;
        [picker setGifResults:@[]];
        [picker setGifStatus:@"Searching GIPHY…"];
        NSUInteger generation=_gifGeneration;
        __weak ZFLMediaPickerViewController *weakPicker=picker;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,300*NSEC_PER_MSEC),dispatch_get_main_queue(),^{
            if(self->_gifGeneration==generation)[self mediaPickerDidRequestNextGifPage:weakPicker];
        });
        return;
    }
    NSString *dir=[self supportDirectoryPath],*acct=[self archiveAccountKey];
    if(!dir.length||!acct.length)return;
    NSData *dD=[dir dataUsingEncoding:NSUTF8StringEncoding],*aD=[acct dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t buf[16384];uint32_t n=0;
    if(zfl_live_sticker_collection_op(dD.bytes,(uint32_t)dD.length,aD.bytes,(uint32_t)aD.length,0,NULL,0,NULL,0,0,buf,sizeof(buf),&n)==0&&n>0&&n<=sizeof(buf)){
        id obj=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buf length:n] options:0 error:nil];
        if([obj isKindOfClass:[NSDictionary class]]){
            NSMutableArray *allEntries=[NSMutableArray array];
            for(NSArray *arr in @[obj[@"favorites"]?:@[],obj[@"recents"]?:@[]]){
                for(id e in arr){
                    if(![e isKindOfClass:[NSDictionary class]])continue;
                    [allEntries addObject:e];
                }
            }
            NSArray *filtered=[ZFLStickerImporter searchStickersWithQuery:query?:@"" entries:allEntries packsRoot:[dir stringByAppendingPathComponent:@"stickers"]];
            if(!filtered.count&&!query.length)filtered=allEntries;
            if(tab==ZFLPickerTabStickers)[picker setStickerEntries:filtered];
        }
    }
}
- (void)callStageDidToggleMute:(ZFLCallsStageViewController*)vc {
    uint32_t st=0,mt=0,vd=0;[self queryCallState:&st muted:&mt video:&vd];
    BOOL next=(mt==0);
    [self callAction:5 callId:_currentCallID?:@"" flag:next];
    vc.muted=next;
}
- (void)callStageDidToggleCamera:(ZFLCallsStageViewController*)vc {
    uint32_t st=0,mt=0,vd=0;[self queryCallState:&st muted:&mt video:&vd];
    BOOL next=(vd==0);
    [self callAction:6 callId:_currentCallID?:@"" flag:next];
    vc.cameraOn=next;
}
- (void)callStageDidSwitchCamera:(ZFLCallsStageViewController*)vc {
    [_activeCallVC switchCamera];
}
- (void)callStageDidRequestAudioRoutePicker:(ZFLCallsStageViewController*)vc fromView:(UIView*)source {
    [_activeCallVC toggleSpeaker];
}
- (void)callStageDidMinimize:(ZFLCallsStageViewController*)vc {
    [vc.navigationController popViewControllerAnimated:YES];
    if(!self.activeCallBanner){
        self.activeCallBanner=[[ZFLCallBannerView alloc] initWithFrame:CGRectMake(0, 0, 320.0, 36.0)];
        self.activeCallBanner.delegate=self;
    }
    [self.activeCallBanner updateWithTitle:(vc.title?:@"Active Call") subtitle:@"Tap to return"];
    ZFLSplitViewController *split=_activeSplitVC;
    UIView *hostView=(split&&split.viewControllers.count>1)?split.viewControllers[1].view:split.view;
    if(hostView){
        self.activeCallBanner.frame=CGRectMake(0, 64.0, CGRectGetWidth(hostView.bounds), 36.0);
        self.activeCallBanner.autoresizingMask=UIViewAutoresizingFlexibleWidth;
        if(self.activeCallBanner.superview!=hostView){
            [hostView addSubview:self.activeCallBanner];
        }
        [hostView bringSubviewToFront:self.activeCallBanner];
        self.activeCallBanner.hidden=NO;
    }
}
- (void)callStageDidHangup:(ZFLCallsStageViewController*)vc {
    [self callAction:4 callId:_currentCallID?:@"" flag:NO];
    self.activeCallBanner.hidden=YES;
    [vc dismissViewControllerAnimated:YES completion:nil];
}
- (NSArray<NSDictionary *>*)rowsForRailDestination:(ZFLRailDestination)destination {
    if(_appLock.isBlockingContent)return @[];
    NSMutableArray *rows=[NSMutableArray array];
    if(destination==ZFLRailDestinationCalls){
        for(NSDictionary *call in [self fetchCallHistory]){
            NSString *peer=[call[@"peer"] isKindOfClass:[NSString class]]?call[@"peer"]:nil;
            if(peer&& ![self mayDisplayRailDialog:peer])continue;
            NGDialog *dialog=peer?[self dialogFor:peer]:nil;
            NSString *type=[call[@"is_video"] boolValue]?@"Video call":@"Voice call";
            NSString *state=[call[@"direction"] isEqual:@"incoming"]?@"Incoming":@"Outgoing";
            NSMutableDictionary *row=[@{@"title":dialog.title?:type,@"subtitle":[NSString stringWithFormat:@"%@ · %@",state,type]} mutableCopy];
            if(dialog)row[@"dialog"]=dialog.identifier;
            [rows addObject:row];
        }
    }else if(destination==ZFLRailDestinationArchived){
        for(NGDialog *dialog in [self allRailDialogs]){
            if([_archivedDialogs containsObject:dialog.identifier]&&[self mayDisplayRailDialog:dialog.identifier]){
                [rows addObject:@{@"title":dialog.title,@"subtitle":dialog.lastMessageText?:@"",@"dialog":dialog.identifier}];
            }
        }
    }else if(destination==ZFLRailDestinationStarred){
        for(ZFLLiveMessage *message in [_messages reverseObjectEnumerator]){
            NSString *dialog=message.routeKey.firstObject;
            if(!message.starred||![self mayDisplayRailDialog:dialog]||message.viewOnce||message.revoked)continue;
            NGDialog *item=[self dialogFor:dialog lastMessage:message];
            if(item)[rows addObject:@{@"title":item.title,@"subtitle":message.text?:@"Message",@"dialog":dialog}];
        }
    }else if(destination==ZFLRailDestinationLocked){
        // A locked-folder row never contains a route, title, preview or message.
        for(NSUInteger i=0;i<_lockedDialogs.count;i++){
            [rows addObject:@{@"title":@"Locked chat",@"subtitle":@"Content hidden"}];
        }
    }
    return rows;
}
- (void)openRailRow:(NSDictionary*)row {
    NSString *route=row[@"dialog"];
    if(![self mayDisplayRailDialog:route])return;
    NGDialog *dialog=[self dialogFor:route];
    if(!dialog||!_railChatDetail)return;
    NGChatViewController *chat=[[NGChatViewController alloc] initWithDialog:dialog backend:self];
    [_railChatDetail setViewControllers:@[chat] animated:NO];
    [_activeSplitVC showDetailViewController:_railChatDetail sender:nil];
}
- (void)presentNewChatFrom:(UIViewController*)presenter {
    if(_appLock.isBlockingContent||!presenter.view.window||presenter.presentedViewController)return;
    ZFLRailListController *list=[[ZFLRailListController alloc] initWithStyle:UITableViewStylePlain];
    list.title=@"New Chat";
    list.emptyMessage=@"No matching chats";
    list.searchable=YES;
    NSString *account=[self activeAccountSlotId];
    __weak ZFLLiveBackend *weakSelf=self;
    __weak ZFLRailListController *weakList=list;
    list.loadRows=^NSArray*{
        ZFLLiveBackend *backend=weakSelf;
        if(!backend||![account isEqual:[backend activeAccountSlotId]])return @[];
        NSMutableArray *rows=[NSMutableArray array];
        for(NGDialog *dialog in [backend allRailDialogs]){
            if([backend mayDisplayRailDialog:dialog.identifier]&&!ValidGroup(dialog.identifier)){
                [rows addObject:@{@"title":dialog.title,@"dialog":dialog.identifier}];
            }
        }
        return rows;
    };
    list.openRow=^(NSDictionary *row){
        [weakList dismissViewControllerAnimated:YES completion:^{
            ZFLLiveBackend *backend=weakSelf;
            if(backend&&[account isEqual:[backend activeAccountSlotId]]){
                [backend->_activeSplitVC selectDestination:ZFLRailDestinationChats];
                [backend openRailRow:row];
            }
        }];
    };
    list.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemCancel
        target:list action:@selector(dismissList)];
    [presenter presentViewController:[[UINavigationController alloc] initWithRootViewController:list] animated:YES completion:nil];
}

- (void)handleProductKeyboardCommand:(UIKeyCommand*)command {
    ZFLSplitViewController *split=_activeSplitVC;
    if(_appLock.isBlockingContent||!split.view.window)return;
    if(split.presentedViewController)return;
    NSString *key=command.input.lowercaseString;
    UIKeyModifierFlags flags=command.modifierFlags;
    NGChatViewController *chat=[_railChatDetail.topViewController isKindOfClass:[NGChatViewController class]]?
        (NGChatViewController*)_railChatDetail.topViewController:nil;
    NSString *current=(_railChatDetail.parentViewController==split&&!_railChatDetail.view.hidden)?chat.zflCurrentDialog.identifier:nil;
    if([key isEqual:UIKeyInputEscape]){
        if(![split.view endEditing:NO])return;
        if(split.navigationRail.selectedDestination!=ZFLRailDestinationChats){
            [split selectDestination:ZFLRailDestinationChats];
        }else if(current){
            [split setDetailViewController:nil animated:NO];
            [split showMasterPane];
        }
    }else if([key isEqual:@"f"]||[key isEqual:@"k"]){
        NSString *scope=[key isEqual:@"f"]&&!(flags&UIKeyModifierShift)&&[self mayDisplayRailDialog:current]?current:nil;
        [self presentSearchFrom:split dialog:scope];
    }else if([key isEqual:@"n"]){
        [self presentNewChatFrom:split];
    }else if([key isEqual:@"l"]){
        if(![_appLock lockIfConfigured])[self mediaAlert:@"Set an App Lock password in Settings first." presenter:split];
    }else if([key isEqual:@"a"]){
        NSArray *slots=[self accountSummaryItems];
        NSUInteger active=[slots indexOfObjectPassingTest:^BOOL(ZFLAccountSummaryItem *item,NSUInteger idx,BOOL *stop){return item.active;}];
        if(slots.count>1&&active!=NSNotFound){
            ZFLAccountSummaryItem *next=slots[(active+1)%slots.count];
            if([self switchAccountToSlot:next.accountId]){
                [split selectDestination:ZFLRailDestinationChats];
                [_railChatDetail setViewControllers:@[[UIViewController new]] animated:NO];
                [split showMasterPane];
            }
        }
    }else if([key isEqual:@"/"]||[key isEqual:@"?"]){
        [ZFLSplitViewController presentKeyboardShortcutsFrom:split];
    }else if(([key isEqual:@"1"]||[key isEqual:@"2"])&&(flags&UIKeyModifierShift||flags&UIKeyModifierControl)){
        [split selectDestination:[key isEqual:@"1"]?ZFLRailDestinationChats:ZFLRailDestinationCalls];
    }else{
        [self fetchDialogsWithCompletion:^(NSArray<NGDialog *> *dialogs){
            NSInteger index=key.integerValue-1;
            if([key isEqual:UIKeyInputUpArrow]||[key isEqual:UIKeyInputDownArrow]){
                NSUInteger found=[dialogs indexOfObjectPassingTest:^BOOL(NGDialog *dialog,NSUInteger idx,BOOL *stop){
                    return [dialog.identifier isEqual:current];
                }];
                index=found==NSNotFound?0:(NSInteger)found+([key isEqual:UIKeyInputUpArrow]?-1:1);
            }
            if(index<0||(NSUInteger)index>=dialogs.count)return;
            [split selectDestination:ZFLRailDestinationChats];
            [self openRailRow:@{@"dialog":dialogs[(NSUInteger)index].identifier}];
        }];
    }
}
- (void)openAccountSwitcherFromNavigationItem:(UIBarButtonItem*)item {
    [self openAccountSwitcherFromBarItem:item presenter:_activeAccountDetailVC?:_activeSplitVC];
}
- (NSArray<ZFLCallHistoryItem*>*)buildCallHistoryItems {
    NSMutableArray<ZFLCallHistoryItem*> *items=[NSMutableArray array];
    for(NSDictionary *call in [self fetchCallHistory]){
        NSString *peer=[call[@"peer"] isKindOfClass:[NSString class]]?call[@"peer"]:nil;
        if(peer&&![self mayDisplayRailDialog:peer])continue;
        NGDialog *dialog=peer?[self dialogFor:peer]:nil;
        ZFLCallHistoryItem *it=[[ZFLCallHistoryItem alloc] init];
        it.callId=[call[@"call_id"] isKindOfClass:[NSString class]]?call[@"call_id"]:@"";
        it.peerJid=peer?:@"";
        it.peerName=dialog.title.length?dialog.title:(peer?:@"Call");
        it.video=[call[@"is_video"] boolValue];
        it.incoming=[call[@"direction"] isEqual:@"incoming"];
        it.missed=[call[@"status"] isEqual:@"missed"];
        it.subtitle=[call[@"status"] isKindOfClass:[NSString class]]?call[@"status"]:@"";
        [items addObject:it];
    }
    return items;
}
- (void)refreshCallsListController {
    if(_activeCallsVC){
        [_activeCallsVC updateCallItems:[self buildCallHistoryItems] connectionBanner:_status connected:_connected];
    }
}
- (void)callsList:(ZFLCallsListController*)vc didRequestStartCallToPeer:(NSString*)peerJid video:(BOOL)video {
    [self startCallToDialog:peerJid video:video presenter:vc];
}
- (void)callsListDidRequestCreateCallLink:(ZFLCallsListController*)vc {
    [self callLinkOp:1 link:nil video:NO presenter:vc];
}
- (UIViewController*)themedPlaceholderDetailController {
    Class cls=NSClassFromString(@"NGChatPlaceholderViewController");
    if(cls)return [[cls alloc] init];
    UIViewController *vc=[[UIViewController alloc] init];
    vc.view.backgroundColor=[ZFLThemeManager sharedManager].currentPalette.windowColor;
    return vc;
}
- (void)navigationRail:(ZFLNavigationRailView*)rail didSelectDestination:(ZFLRailDestination)destination {
    if(_appLock.isBlockingContent||!_activeSplitVC)return;
    ZFLThemeManager *tm=[ZFLThemeManager sharedManager];
    if(destination==ZFLRailDestinationChats){
        [_activeSplitVC setMasterViewController:_railChats];
        [_activeSplitVC setDetailViewController:_railChatDetail animated:NO];
        [_activeSplitVC showMasterPane];
        return;
    }
    if(destination==ZFLRailDestinationSettings){
        ZFLSettingsSplitViewController *master=[[ZFLSettingsSplitViewController alloc] init];
        ZFLSettingsDetailViewController *detail=[[ZFLSettingsDetailViewController alloc] init];
        detail.delegate=self;
        [detail showSettingId:@"themes" snapshotState:[self buildSettingsDetailSnapshot]];
        _settingsMasterVC=master;
        _settingsDetailVC=detail;
        UINavigationController *masterNav=[[UINavigationController alloc] initWithRootViewController:master];
        UINavigationController *detailNav=[[UINavigationController alloc] initWithRootViewController:detail];
        [tm applyThemeToNavigationBar:masterNav.navigationBar];
        [tm applyThemeToNavigationBar:detailNav.navigationBar];
        __weak ZFLLiveBackend *weakSelf=self;
        __weak ZFLSettingsDetailViewController *weakDetail=detail;
        __weak UINavigationController *weakDetailNav=detailNav;
        master.onSelectSettingId=^(NSString *settingId){
            ZFLLiveBackend *b=weakSelf;
            if(!b||!weakDetail)return;
            [weakDetail showSettingId:settingId snapshotState:[b buildSettingsDetailSnapshot]];
            if(b->_activeSplitVC&&b->_activeSplitVC.view.bounds.size.width<ZFLMetricNarrowBreakpoint&&weakDetailNav){
                [b->_activeSplitVC showDetailViewController:weakDetailNav sender:nil];
            }
        };
        [_activeSplitVC setMasterViewController:masterNav];
        [_activeSplitVC setDetailViewController:detailNav animated:NO];
        [_activeSplitVC showMasterPane];
        return;
    }
    if(destination==ZFLRailDestinationAccount){
        ZFLAccountSwitcherPopover *roster=[[ZFLAccountSwitcherPopover alloc] initWithStyle:UITableViewStylePlain];
        roster.title=@"Accounts";
        roster.delegate=self;
        [roster updateAccounts:[self accountSummaryItems]];
        ZFLAccountDetailViewController *detail=[[ZFLAccountDetailViewController alloc] init];
        detail.delegate=self;
        _activeAccountDetailVC=detail;
        detail.navigationItem.leftBarButtonItem=[[UIBarButtonItem alloc] initWithTitle:@"Accounts"
            style:UIBarButtonItemStylePlain target:self action:@selector(openAccountSwitcherFromNavigationItem:)];
        UINavigationController *masterNav=[[UINavigationController alloc] initWithRootViewController:roster];
        UINavigationController *detailNav=[[UINavigationController alloc] initWithRootViewController:detail];
        [tm applyThemeToNavigationBar:masterNav.navigationBar];
        [tm applyThemeToNavigationBar:detailNav.navigationBar];
        [_activeSplitVC setMasterViewController:masterNav];
        [_activeSplitVC setDetailViewController:detailNav animated:NO];
        if(_activeSplitVC.view.bounds.size.width<ZFLMetricNarrowBreakpoint){
            [_activeSplitVC showDetailViewController:detailNav sender:nil];
        }else{
            [_activeSplitVC showMasterPane];
        }
        return;
    }
    if(destination==ZFLRailDestinationCalls){
        ZFLCallsListController *calls=[[ZFLCallsListController alloc] init];
        calls.delegate=self;
        _activeCallsVC=calls;
        [self refreshCallsListController];
        UINavigationController *masterNav=[[UINavigationController alloc] initWithRootViewController:calls];
        UINavigationController *detailNav=[[UINavigationController alloc] initWithRootViewController:[self themedPlaceholderDetailController]];
        [tm applyThemeToNavigationBar:masterNav.navigationBar];
        [tm applyThemeToNavigationBar:detailNav.navigationBar];
        [_activeSplitVC setMasterViewController:masterNav];
        [_activeSplitVC setDetailViewController:detailNav animated:NO];
        [_activeSplitVC showMasterPane];
        return;
    }
    NSDictionary *titles=@{@(ZFLRailDestinationStarred):@"Starred",
        @(ZFLRailDestinationArchived):@"Archived",@(ZFLRailDestinationLocked):@"Locked Chats"};
    NSString *title=titles[@(destination)];
    if(!title)return;
    ZFLRailListController *list=[[ZFLRailListController alloc] initWithStyle:UITableViewStylePlain];
    list.title=title;
    _activeRailListVC=list;
    if(destination==ZFLRailDestinationLocked){
        list.emptyKind=ZFLPlaceholderKindLocked;
        list.emptyMessage=@"No locked chats";
        list.emptySubtitle=@"Lock a chat from conversation actions to keep it private.";
    }else if(destination==ZFLRailDestinationStarred){
        list.emptyKind=_connected?ZFLPlaceholderKindEmpty:ZFLPlaceholderKindDisconnected;
        list.emptyMessage=@"No starred messages";
        list.emptySubtitle=_connected?@"Star important messages to find them quickly here.":@"Reconnect or open saved chats to view starred items.";
    }else{
        list.emptyKind=_connected?ZFLPlaceholderKindEmpty:ZFLPlaceholderKindDisconnected;
        list.emptyMessage=@"No archived chats";
        list.emptySubtitle=_connected?@"Archived conversations appear here.":@"Archived chats from saved history appear here.";
    }
    __weak ZFLLiveBackend *weakSelf=self;
    list.loadRows=^NSArray*{return [weakSelf rowsForRailDestination:destination]?:@[];};
    if(destination!=ZFLRailDestinationLocked)list.openRow=^(NSDictionary *row){[weakSelf openRailRow:row];};
    UINavigationController *masterNav=[[UINavigationController alloc] initWithRootViewController:list];
    UINavigationController *detailNav=[[UINavigationController alloc] initWithRootViewController:[self themedPlaceholderDetailController]];
    [tm applyThemeToNavigationBar:masterNav.navigationBar];
    [tm applyThemeToNavigationBar:detailNav.navigationBar];
    [_activeSplitVC setMasterViewController:masterNav];
    [_activeSplitVC setDetailViewController:detailNav animated:NO];
    [_activeSplitVC showMasterPane];
}
- (void)navigationRail:(ZFLNavigationRailView*)rail didLongPressAccountFromRect:(CGRect)rect {
    if(!_appLock.isBlockingContent&&_activeSplitVC)[self openAccountSwitcherFromBarItem:nil presenter:_activeSplitVC];
}
- (void)setProductSplitView:(ZFLSplitViewController*)splitView {
    _activeSplitVC=splitView;
    _railChats=splitView.viewControllers.firstObject;
    _railChatDetail=(UINavigationController*)splitView.viewControllers.lastObject;
    __weak ZFLLiveBackend *weakSelf=self;
    splitView.onKeyboardCommand=^(UIKeyCommand *command){[weakSelf handleProductKeyboardCommand:command];};
}
- (void)applyProxyURL:(NSString*)proxyURL completion:(void(^)(BOOL ok, NSString *redactedOrError))completion {
    NSString *trimmed=[proxyURL stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]]?:@"";
    if(!trimmed.length){
        int32_t rc=zfl_live_set_proxy(NULL,0);
        _proxyURLRedacted=nil;
        if(_engine)[self performAccountControl:3 text:@"" deviceId:0 confirmed:YES];
        if(completion)completion(rc==0,rc==0?@"Proxy cleared":@"Failed to clear proxy");
        return;
    }
    NSData *pd=[trimmed dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t rbuf[512];uint32_t rlen=0;
    if(zfl_core_validate_proxy_redacted(pd.bytes,(uint32_t)pd.length,rbuf,sizeof(rbuf),&rlen)!=0){
        if(completion)completion(NO,@"Invalid proxy URL (expected http://, https://, socks5://, socks5h://)");
        return;
    }
    NSString *redacted=[[NSString alloc]initWithBytes:rbuf length:rlen encoding:NSUTF8StringEncoding]?:@"configured";
    int32_t rc=zfl_live_set_proxy(pd.bytes,(uint32_t)pd.length);
    if(rc==0){
        _proxyURLRedacted=redacted;
        if(_engine)[self performAccountControl:3 text:trimmed deviceId:0 confirmed:YES];
        if(completion)completion(YES,[NSString stringWithFormat:@"Proxy configured: %@",redacted]);
    }else{
        if(completion)completion(NO,@"Failed to apply proxy configuration");
    }
}
- (void)fetchLinkPreviewForURL:(NSString*)url completion:(void(^)(NSDictionary *meta))completion {
    if(!url.length){if(completion)completion(nil);return;}
    NSData *ud=[url dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t sbuf[2048];uint32_t slen=0;
    if(zfl_core_sanitize_link_preview_url(ud.bytes,(uint32_t)ud.length,sbuf,sizeof(sbuf),&slen)!=0||slen==0){
        if(completion)completion(nil);
        return;
    }
    NSData *safeData=[NSData dataWithBytes:sbuf length:slen];
    dispatch_async(_archiveQueue,^{
        if(self->_archive){
            uint8_t cached[4096];uint32_t clen=0;
            if(zfl_personal_archive_aux_get(self->_archive,1,safeData.bytes,(uint32_t)safeData.length,cached,sizeof(cached),&clen)==0&&clen>0&&clen<=sizeof(cached)){
                id obj=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:cached length:clen] options:0 error:nil];
                if([obj isKindOfClass:[NSDictionary class]]){
                    dispatch_async(dispatch_get_main_queue(),^{if(completion)completion(obj);});
                    return;
                }
            }
        }
        uint8_t out[8192];uint32_t n=0;
        NSDictionary *parsed=nil;
        if(zfl_live_fetch_link_preview(safeData.bytes,(uint32_t)safeData.length,out,sizeof(out),&n)==0&&n>0&&n<=sizeof(out)){
            NSData *raw=[NSData dataWithBytes:out length:n];
            id obj=[NSJSONSerialization JSONObjectWithData:raw options:0 error:nil];
            if([obj isKindOfClass:[NSDictionary class]]){
                parsed=obj;
                if(self->_archive&&!self->_archiveReadOnly){
                    int64_t ts=(int64_t)[[NSDate date] timeIntervalSince1970];
                    zfl_personal_archive_aux_put(self->_archive,1,safeData.bytes,(uint32_t)safeData.length,raw.bytes,(uint32_t)raw.length,ts);
                }
            }
        }
        dispatch_async(dispatch_get_main_queue(),^{if(completion)completion(parsed);});
    });
}
- (NSString*)redactedDiagnosticSummary {
    NSString *raw=[NSString stringWithFormat:@"ABI v%u (retained=%lu) · slot=%@ · connected=%d · session=%d · proxy=%@ · status=%@",
        (unsigned)zfl_core_abi_version(),(unsigned long)(zfl_live_retain_core_ffi(0)!=0),
        _activeAccountSlot?:@"primary",(int)_connected,(int)self.sessionStatus,_proxyURLRedacted?:@"direct",_status?:@""];
    NSData *d=[raw dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t out[2048];uint32_t n=0;
    if(zfl_core_redact_log(d.bytes,(uint32_t)d.length,out,sizeof(out),&n)==0&&n>0&&n<=sizeof(out)){
        return [[NSString alloc]initWithBytes:out length:n encoding:NSUTF8StringEncoding]?:raw;
    }
    return raw;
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
static zfl_personal_archive *ZFLPersonalOpenForSlot(NSString *account,NSString *slotId,BOOL forceReadOnly,BOOL *openedReadOnly){
    if(openedReadOnly)*openedReadOnly=NO;
    NSString *support=[NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory,NSUserDomainMask,YES) firstObject];
    if(!support)return NULL;
    BOOL isPrimary=(!slotId.length||[slotId isEqualToString:@"primary"]);
    NSString *baseRoot=support;
    if(!isPrimary){
        NSString *accts=[support stringByAppendingPathComponent:@"ZapFastAccounts"];
        mkdir(accts.fileSystemRepresentation,0700);
        baseRoot=[accts stringByAppendingPathComponent:slotId];
        mkdir(baseRoot.fileSystemRepresentation,0700);
    }
    NSString *root=[baseRoot stringByAppendingPathComponent:@"ZapFastArchiveV1"];
    NSString *meta=[root stringByAppendingPathComponent:@"archive-id"];
    NSString *db=[root stringByAppendingPathComponent:@"archive.sqlite"];
    uint8_t idBytes[32]={0},key[32]={0};
    zfl_personal_archive *archive=NULL;
    do{
        BOOL create=ZFLAbsentPath(root);
        if(forceReadOnly&&create)break;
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
        if(ZFLArchiveKeychainAcquireForSlot(idData,slotId,create,key)!=errSecSuccess)break;
        if(create&&ZFLArchiveKeychainAcquireForSlot(idData,slotId,NO,key)!=errSecSuccess)break;
        NSData *p=[db dataUsingEncoding:NSUTF8StringEncoding];
        NSData *a=[account dataUsingEncoding:NSUTF8StringEncoding];
        if(p.length==0||p.length>1024||a.length==0||a.length>256)break;
        if(forceReadOnly){
            if(zfl_personal_archive_open(p.bytes,(uint32_t)p.length,key,idBytes,a.bytes,(uint32_t)a.length,2,&archive)==0){
                if(openedReadOnly)*openedReadOnly=YES;
            }else{
                archive=NULL;
            }
        }else if(create){
            if(zfl_personal_archive_open(p.bytes,(uint32_t)p.length,key,idBytes,a.bytes,(uint32_t)a.length,1,&archive)!=0)archive=NULL;
        }else{
            if(zfl_personal_archive_open(p.bytes,(uint32_t)p.length,key,idBytes,a.bytes,(uint32_t)a.length,0,&archive)==0){
                if(openedReadOnly)*openedReadOnly=NO;
            }else if(zfl_personal_archive_open(p.bytes,(uint32_t)p.length,key,idBytes,a.bytes,(uint32_t)a.length,2,&archive)==0){
                // Un-anchored legacy archives or restored backups fail mode=0 closed and open read-only via mode=2.
                if(openedReadOnly)*openedReadOnly=YES;
            }else{
                archive=NULL;
            }
        }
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

#import "zfl_core.h"

@implementation ZFLLiveBackend (ZFLParitySuite)

- (NSMutableArray<NSDictionary*>*)parityLabelCatalog {
    if(!self.labelCatalog) self.labelCatalog=[NSMutableArray array];
    return self.labelCatalog;
}

- (NSMutableDictionary<NSString*,NSMutableSet<NSString*>*>*)parityChatLabels {
    if(!self.chatLabelsByDialog) self.chatLabelsByDialog=[NSMutableDictionary dictionary];
    return self.chatLabelsByDialog;
}

- (NSMutableDictionary<NSString*,NSDictionary*>*)parityPinStates {
    if(!self.pinStateByDialog) self.pinStateByDialog=[NSMutableDictionary dictionary];
    return self.pinStateByDialog;
}

- (NSMutableDictionary<NSString*,NSDictionary*>*)parityGroupMeta {
    if(!self.groupMetaByDialog) self.groupMetaByDialog=[NSMutableDictionary dictionary];
    return self.groupMetaByDialog;
}

- (NSMutableArray<NSDictionary*>*)parityStaged {
    if(!self.stagedAttachments) self.stagedAttachments=[NSMutableArray array];
    return self.stagedAttachments;
}

- (nullable NSData*)readChatLockVerifier {
    NSDictionary *q=@{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
                      (__bridge id)kSecAttrService:@"com.lmhdez.zapfast-legacy.chatlock.v1",
                      (__bridge id)kSecAttrAccount:@"device",
                      (__bridge id)kSecReturnData:@YES,
                      (__bridge id)kSecMatchLimit:(__bridge id)kSecMatchLimitOne};
    CFTypeRef out=NULL;
    if(SecItemCopyMatching((__bridge CFDictionaryRef)q,&out)!=errSecSuccess)return nil;
    return CFBridgingRelease(out);
}

- (void)authenticateChatLockFrom:(nullable UIViewController*)presenter completion:(void(^)(BOOL ok))completion {
    NSData *verData=[self readChatLockVerifier];
    if(!verData.length){if(completion)completion(YES);return;}
    NSString *verStr=[[NSString alloc] initWithData:verData encoding:NSUTF8StringEncoding];
    UIViewController *host=presenter ?: (_activeSplitVC ?: [UIApplication sharedApplication].keyWindow.rootViewController);
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Locked Chats" message:@"Enter your Chat Lock passcode" preferredStyle:UIAlertControllerStyleAlert];
    [a addTextFieldWithConfigurationHandler:^(UITextField *tf){tf.secureTextEntry=YES;tf.placeholder=@"Passcode";}];
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:^(UIAlertAction *x){(void)x;if(completion)completion(NO);}]];
    [a addAction:[UIAlertAction actionWithTitle:@"Unlock" style:UIAlertActionStyleDefault handler:^(UIAlertAction *x){
        (void)x;
        NSString *pw=a.textFields.firstObject.text?:@"";
        NSData *vD=[verStr dataUsingEncoding:NSUTF8StringEncoding];
        NSData *pD=[pw dataUsingEncoding:NSUTF8StringEncoding];
        BOOL ok=(vD.length&&pD.length&&zfl_core_app_lock_verify(vD.bytes,(uint32_t)vD.length,pD.bytes,(uint32_t)pD.length)==1);
        if(!ok)[self setStatus:@"Incorrect Chat Lock passcode"];
        if(completion)completion(ok);
    }]];
    [host presentViewController:a animated:YES completion:nil];
}

- (NSArray<NGDialog*>*)filteredDialogs:(NSArray<NGDialog*>*)dialogs {
    if(!dialogs.count) return @[];
    NSMutableArray *items=[NSMutableArray arrayWithCapacity:dialogs.count];
    NSMutableDictionary *byId=[NSMutableDictionary dictionaryWithCapacity:dialogs.count];
    NSUInteger pinIdx=1;
    for(NGDialog *d in dialogs){
        NSString *did=d.identifier ?: @"";
        if(!did.length)continue;
        byId[did]=d;
        BOOL isPinned=[_pinnedDialogs containsObject:did];
        NSSet *lblSet=[self parityChatLabels][did];
        [items addObject:@{
            @"dialog_id": did,
            @"is_group": @(ValidGroup(did)),
            @"is_favorite": @(isPinned),
            @"is_archived": @([_archivedDialogs containsObject:did]),
            @"is_locked": @([_lockedDialogs containsObject:did]),
            @"pinned_rank": isPinned ? @(pinIdx++) : [NSNull null],
            @"unread_count": @(d.unreadCount),
            @"label_ids": lblSet ? lblSet.allObjects : @[],
            @"last_timestamp": @((int64_t)[d.lastMessageDate timeIntervalSince1970]),
        }];
    }
    NSArray *chipNames=@[@"All",@"Unread",@"Favorites",@"Groups",@"Archived",@"Locked"];
    NSString *chipName=(self.activeFilterChip>=0&&(NSUInteger)self.activeFilterChip<chipNames.count)?chipNames[(NSUInteger)self.activeFilterChip]:@"All";
    NSMutableDictionary *req=[@{@"chats":items,@"chip":chipName} mutableCopy];
    if(self.activeFilterLabelId.length)req[@"active_label"]=self.activeFilterLabelId;
    NSDictionary *res=[ZFLCoreBridge filterChats:req];
    NSArray *ids=[res[@"dialog_ids"] isKindOfClass:[NSArray class]]?res[@"dialog_ids"]:nil;
    if(!ids) return dialogs;
    NSMutableArray *out=[NSMutableArray arrayWithCapacity:ids.count];
    for(NSString *did in ids){
        NGDialog *match=byId[did];
        if(match)[out addObject:match];
    }
    return out;
}

- (void)chatFilterBar:(ZFLChatFilterBar*)bar didSelectChip:(ZFLChatFilterChipKind)chip labelId:(nullable NSString*)labelId {
    (void)bar;
    if(chip==ZFLChatFilterChipLocked && !labelId.length){
        [self authenticateChatLockFrom:nil completion:^(BOOL ok){
            if(ok){
                self.activeFilterChip=chip;
                self.activeFilterLabelId=nil;
            }else{
                [self.activeFilterBar selectChip:ZFLChatFilterChipAll labelId:nil];
                self.activeFilterChip=ZFLChatFilterChipAll;
                self.activeFilterLabelId=nil;
            }
            [self changed];
        }];
        return;
    }
    self.activeFilterChip=chip;
    self.activeFilterLabelId=labelId;
    [self changed];
}

- (void)chatFilterBarDidRequestManageLabels:(ZFLChatFilterBar*)bar {
    UIViewController *root=_activeSplitVC ?: [UIApplication sharedApplication].keyWindow.rootViewController;
    [self presentLabelsManagerForDialog:nil presenter:root];
    (void)bar;
}

- (void)presentLabelsManagerForDialog:(nullable NSString*)dialog presenter:(UIViewController*)presenter {
    ZFLLabelsViewController *vc=[[ZFLLabelsViewController alloc] init];
    vc.delegate=self;
    vc.targetDialog=dialog;
    vc.catalog=[[self parityLabelCatalog] copy];
    if(dialog.length){
        NSSet *cur=[self parityChatLabels][dialog];
        vc.assignedLabelIds=cur?[cur copy]:[NSSet set];
    }
    UINavigationController *nav=[[UINavigationController alloc] initWithRootViewController:vc];
    nav.modalPresentationStyle=UIModalPresentationFormSheet;
    [presenter presentViewController:nav animated:YES completion:nil];
}

- (void)labelsViewController:(ZFLLabelsViewController*)vc didUpdateCatalog:(NSArray<NSDictionary*>*)catalog {
    (void)vc;
    [[self parityLabelCatalog] setArray:catalog?:@[]];
    [self.activeFilterBar setCustomLabels:[self parityLabelCatalog]];
    if(_archive&&!_archiveReadOnly){
        NSData *raw=[NSJSONSerialization dataWithJSONObject:@{@"labels":(catalog?:@[])} options:0 error:nil];
        if(raw){
            NSData *k=[@"labels_catalog" dataUsingEncoding:NSUTF8StringEncoding];
            zfl_personal_archive_aux_put(_archive,2,k.bytes,(uint32_t)k.length,raw.bytes,(uint32_t)raw.length,(int64_t)[[NSDate date] timeIntervalSince1970]);
        }
    }
}

- (void)labelsViewController:(ZFLLabelsViewController*)vc didToggleLabelId:(NSString*)labelId assigned:(BOOL)assigned forDialog:(nullable NSString*)dialog {
    (void)vc;
    if(!dialog.length||!labelId.length)return;
    NSMutableSet *set=[self parityChatLabels][dialog];
    if(!set){set=[NSMutableSet set];[self parityChatLabels][dialog]=set;}
    if(assigned)[set addObject:labelId];else [set removeObject:labelId];
    [self performAppStateAction:7 dialog:dialog targetId:nil fromMe:NO flag:assigned text:labelId];
    [self changed];
}

- (ZFLChatFilterBar*)ensuredFilterBar {
    if(!self.activeFilterBar){
        self.activeFilterBar=[[ZFLChatFilterBar alloc] initWithFrame:CGRectMake(0, 0, 320.0, 44.0)];
        self.activeFilterBar.delegate=self;
    }
    [self.activeFilterBar setCustomLabels:[self parityLabelCatalog]];
    return self.activeFilterBar;
}

- (NSDictionary<NSString*,NSString*>*)pinPreviewsForDialog:(NSString*)dialog pinnedIds:(NSArray<NSString*>*)pinnedIds {
    NSMutableDictionary *previews=[NSMutableDictionary dictionary];
    if(!dialog.length||!pinnedIds.count)return previews;
    for(ZFLLiveMessage *m in _messages){
        if([m.dialogIdentifier isEqualToString:dialog]&&m.identifier.length&&[pinnedIds containsObject:m.identifier]){
            previews[m.identifier]=m.text.length?m.text:@"Pinned message";
        }
    }
    return previews;
}

- (ZFLPinBannerView*)ensuredPinBannerForDialog:(NSString*)dialog {
    if(!self.activePinBanner){
        self.activePinBanner=[[ZFLPinBannerView alloc] initWithFrame:CGRectMake(0, 0, 320.0, 46.0)];
        self.activePinBanner.delegate=self;
    }
    self.activePinDialogId=dialog;
    NSDictionary *cur=dialog.length?([self parityPinStates][dialog]?:@{@"pinned_ids":@[],@"active_index":@0}):@{@"pinned_ids":@[],@"active_index":@0};
    NSArray *pids=[cur[@"pinned_ids"] isKindOfClass:[NSArray class]]?cur[@"pinned_ids"]:@[];
    [self.activePinBanner setPinnedIds:pids previews:[self pinPreviewsForDialog:dialog pinnedIds:pids] activeIndex:[cur[@"active_index"] unsignedIntegerValue]];
    return self.activePinBanner;
}

- (ZFLStagingStripView*)ensuredStagingStrip {
    if(!self.activeStagingStrip){
        self.activeStagingStrip=[[ZFLStagingStripView alloc] initWithFrame:CGRectMake(0, 0, 320.0, 76.0)];
        self.activeStagingStrip.delegate=self;
    }
    [self.activeStagingStrip setStagedItems:[self parityStaged]];
    return self.activeStagingStrip;
}

- (void)pinMessage:(ZFLLiveMessage*)message inDialog:(NSString*)dialog {
    if(!message.identifier.length||!dialog.length)return;
    NSDictionary *cur=[self parityPinStates][dialog]?:@{@"pinned_ids":@[],@"active_index":@0};
    NSArray *existing=[cur[@"pinned_ids"] isKindOfClass:[NSArray class]]?cur[@"pinned_ids"]:@[];
    NSString *op=[existing containsObject:message.identifier]?@"unpin":@"pin";
    NSDictionary *res=[ZFLCoreBridge pinBannerOp:@{@"op":op,@"msg_id":message.identifier,@"pinned_ids":existing,@"active_index":cur[@"active_index"]?:@0}];
    if(res)[self parityPinStates][dialog]=res;
    self.activePinDialogId=dialog;
    NSArray *pids=[res[@"pinned_ids"] isKindOfClass:[NSArray class]]?res[@"pinned_ids"]:@[];
    [self.activePinBanner setPinnedIds:pids previews:[self pinPreviewsForDialog:dialog pinnedIds:pids] activeIndex:[res[@"active_index"] unsignedIntegerValue]];
    [self changed];
}

- (void)copyTranscriptForDialog:(NSString*)dialog {
    NSMutableArray *msgs=[NSMutableArray array];
    if(dialog.length){
        for(ZFLLiveMessage *m in _messages){
            if([m.dialogIdentifier isEqualToString:dialog])[msgs addObject:m];
        }
    }
    NSMutableArray *rows=[NSMutableArray array];
    NSMutableArray *lines=[NSMutableArray array];
    NSUInteger start=(msgs.count>40)?(msgs.count-40):0;
    for(NSUInteger i=start;i<msgs.count;i++){
        ZFLLiveMessage *m=msgs[i];
        NSString *sender=m.isOutgoing?@"Me":(m.senderName?:dialog);
        NSString *hdr=[NSString stringWithFormat:@"[%lld] %@: ",(long long)[m.date timeIntervalSince1970],sender];
        NSString *body=m.text?:@"";
        [rows addObject:@{@"header":hdr,@"body":body}];
        if(body.length)[lines addObject:body];
    }
    NSString *copied=[lines componentsJoinedByString:@"\n"];
    NSDictionary *res=[ZFLCoreBridge formatTranscript:@{@"copied":copied,@"rows":rows}];
    NSString *txt=([res[@"refined"] isKindOfClass:[NSString class]]&&[res[@"refined"] length])?res[@"refined"]:
        ([res[@"annotated"] isKindOfClass:[NSString class]]?res[@"annotated"]:copied);
    if(txt.length){
        [UIPasteboard generalPasteboard].string=txt;
        [self setStatus:[NSString stringWithFormat:@"Copied %lu messages",(unsigned long)rows.count]];
    }else{
        [self setStatus:@"No messages to copy"];
    }
}

- (nullable NSString*)restoreLastDraftForDialog:(NSString*)dialog {
    if(!dialog.length||!self.clearedDraftsByDialog)return nil;
    NSString *prev=self.clearedDraftsByDialog[dialog];
    if(prev.length){
        [self.clearedDraftsByDialog removeObjectForKey:dialog];
        return prev;
    }
    return nil;
}

- (void)pinBanner:(ZFLPinBannerView*)banner didTapJumpToMessageId:(NSString*)messageId {
    (void)banner;
    [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLJumpToMessageNotification" object:nil userInfo:@{@"messageId":(messageId?:@"")}];
}

- (void)pinBanner:(ZFLPinBannerView*)banner didRequestUnpinMessageId:(NSString*)messageId {
    (void)banner;
    NSString *dlg=self.activePinDialogId?:(self.activeVoiceDialogId?:DialogID);
    NSDictionary *cur=[self parityPinStates][dlg]?:@{@"pinned_ids":@[],@"active_index":@0};
    NSDictionary *res=[ZFLCoreBridge pinBannerOp:@{@"op":@"unpin",@"msg_id":(messageId?:@""),@"pinned_ids":cur[@"pinned_ids"]?:@[],@"active_index":cur[@"active_index"]?:@0}];
    if(res)[self parityPinStates][dlg]=res;
    NSArray *pids=[res[@"pinned_ids"] isKindOfClass:[NSArray class]]?res[@"pinned_ids"]:@[];
    [self.activePinBanner setPinnedIds:pids previews:[self pinPreviewsForDialog:dlg pinnedIds:pids] activeIndex:[res[@"active_index"] unsignedIntegerValue]];
}

- (void)createPollInDialog:(NSString*)dialog title:(NSString*)title options:(NSArray<NSString*>*)options selectableCount:(uint32_t)selectableCount {
    if(!_engine||!_connected||!ValidDialog(dialog)||!title.length||options.count<2)return;
    NSData *dlg=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    NSData *tD=[title dataUsingEncoding:NSUTF8StringEncoding];
    NSData *oD=[[options componentsJoinedByString:@"\n"] dataUsingEncoding:NSUTF8StringEncoding];
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_create_poll(eng,dlg.bytes,(uint32_t)dlg.length,tD.bytes,(uint32_t)tD.length,oD.bytes,(uint32_t)oD.length,selectableCount);
    }];
}

- (void)presentCreatePollForDialog:(NSString*)dialog presenter:(UIViewController*)presenter {
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Create Poll" message:@"Enter question and at least 2 options (one per comma or 2nd field)." preferredStyle:UIAlertControllerStyleAlert];
    [a addTextFieldWithConfigurationHandler:^(UITextField *tf){tf.placeholder=@"Poll question";}];
    [a addTextFieldWithConfigurationHandler:^(UITextField *tf){tf.placeholder=@"Option 1, Option 2, Option 3";}];
    [a addTextFieldWithConfigurationHandler:^(UITextField *tf){tf.placeholder=@"Max choices (1 = single-select)";tf.text=@"1";}];
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [a addAction:[UIAlertAction actionWithTitle:@"Send Poll" style:UIAlertActionStyleDefault handler:^(UIAlertAction *act){
        (void)act;
        NSString *q=a.textFields[0].text?:@"";
        NSString *rawOpts=a.textFields[1].text?:@"";
        NSMutableArray *opts=[NSMutableArray array];
        for(NSString *part in [rawOpts componentsSeparatedByString:@","]){
            NSString *clean=[part stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
            if(clean.length)[opts addObject:clean];
        }
        uint32_t sel=(uint32_t)MAX(1,[a.textFields[2].text integerValue]);
        NSDictionary *dto=[ZFLCoreBridge buildPoll:@{@"title":q,@"options":opts,@"selectable_count":@(sel)}];
        if(dto){
            [self createPollInDialog:dialog title:q options:opts selectableCount:sel];
        }else{
            [self setStatus:@"Poll requires question and at least 2 unique options"];
        }
    }]];
    [presenter presentViewController:a animated:YES completion:nil];
}

- (void)lookupPictureForDialog:(NSString*)dialog fullSize:(BOOL)fullSize {
    if(!_engine||!_connected||!ValidDialog(dialog))return;
    NSData *dD=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_lookup_picture(eng,dD.bytes,(uint32_t)dD.length,fullSize?1:0);
    }];
}

- (void)setChatEphemeralSeconds:(uint32_t)seconds forDialog:(NSString*)dialog {
    if(!_engine||!_connected||!ValidDialog(dialog))return;
    NSData *dD=[dialog dataUsingEncoding:NSUTF8StringEncoding];
    if(ValidGroup(dialog)){
        [self performGroupAction:11 dialog:dialog target:nil text:[NSString stringWithFormat:@"%u",seconds] flag:NO];
    }else{
        [self enqueueEngineAction:^(zfl_live *eng){
            zfl_live_set_chat_ephemeral(eng,dD.bytes,(uint32_t)dD.length,seconds);
        }];
    }
}

- (void)refreshPrivacySettings {
    if(!_engine||!_connected)return;
    NSData *opD=[@"fetch" dataUsingEncoding:NSUTF8StringEncoding];
    [self enqueueEngineAction:^(zfl_live *eng){
        zfl_live_privacy_op(eng,opD.bytes,(uint32_t)opD.length,NULL,0,NULL,0);
    }];
}

- (void)settingsDetailDidRequestRefreshPrivacy:(ZFLSettingsDetailViewController*)vc {
    (void)vc;
    [self refreshPrivacySettings];
}

- (void)settingsDetailDidRequestChatLockSettings:(ZFLSettingsDetailViewController*)vc {
    BOOL hasExisting=([self readChatLockVerifier]!=nil);
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Chat Lock Passcode"
        message:(hasExisting?@"Update or remove your separate Chat Lock passcode.":@"Set an independent PBKDF2 passcode for the Locked Chats folder.")
        preferredStyle:UIAlertControllerStyleAlert];
    [a addTextFieldWithConfigurationHandler:^(UITextField *tf){tf.secureTextEntry=YES;tf.placeholder=@"New passcode (min 6 chars)";}];
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    if(hasExisting){
        [a addAction:[UIAlertAction actionWithTitle:@"Remove Passcode" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *act){
            (void)act;
            SecItemDelete((__bridge CFDictionaryRef)@{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
                                                       (__bridge id)kSecAttrService:@"com.lmhdez.zapfast-legacy.chatlock.v1",
                                                       (__bridge id)kSecAttrAccount:@"device"});
            [self setStatus:@"Chat Lock passcode removed"];
        }]];
    }
    [a addAction:[UIAlertAction actionWithTitle:@"Save Passcode" style:UIAlertActionStyleDefault handler:^(UIAlertAction *act){
        (void)act;
        NSString *pw=a.textFields.firstObject.text?:@"";
        NSData *pD=[pw dataUsingEncoding:NSUTF8StringEncoding];
        uint8_t verBuf[256];uint32_t vlen=0;
        if(zfl_core_app_lock_create(pD.bytes,(uint32_t)pD.length,verBuf,sizeof(verBuf),&vlen)==0&&vlen>0){
            NSData *val=[NSData dataWithBytes:verBuf length:vlen];
            NSDictionary *delQ=@{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
                                 (__bridge id)kSecAttrService:@"com.lmhdez.zapfast-legacy.chatlock.v1",
                                 (__bridge id)kSecAttrAccount:@"device"};
            SecItemDelete((__bridge CFDictionaryRef)delQ);
            SecItemAdd((__bridge CFDictionaryRef)@{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
                                                   (__bridge id)kSecAttrService:@"com.lmhdez.zapfast-legacy.chatlock.v1",
                                                   (__bridge id)kSecAttrAccount:@"device",
                                                   (__bridge id)kSecAttrAccessible:(__bridge id)kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                                                   (__bridge id)kSecValueData:val},NULL);
            [self setStatus:@"Chat Lock passcode configured"];
        }else{
            [self setStatus:@"Chat Lock passcode must be at least 6 characters"];
        }
    }]];
    [vc presentViewController:a animated:YES completion:nil];
}

- (void)presentConversationInfoForDialog:(NSString*)dialog presenter:(UIViewController*)presenter {
    if(!dialog.length||!presenter)return;
    ZFLConversationInfoController *vc=[[ZFLConversationInfoController alloc] init];
    vc.delegate=self;
    vc.dialogId=dialog;
    NGDialog *dlg=[self dialogFor:dialog];
    vc.displayName=dlg.title?:dialog;
    vc.subtitleText=dialog;
    vc.group=ValidGroup(dialog);
    vc.ephemeralSeconds=[_ephemeralSeconds[dialog] unsignedIntValue];
    vc.isMuted=[_mutedDialogs containsObject:dialog];
    vc.isLockedChat=[_lockedDialogs containsObject:dialog];
    vc.isBlocked=[_blockedDialogs containsObject:dialog];
    NSDictionary *gm=[self parityGroupMeta][dialog];
    if(gm){
        vc.selfAdmin=[gm[@"is_admin"] boolValue];
        vc.groupLocked=[gm[@"is_locked"] boolValue];
        vc.announcementOnly=[gm[@"is_announcement"] boolValue];
        vc.groupDescription=gm[@"description"];
        vc.inviteLink=gm[@"invite_link"];
        if([gm[@"participants"] isKindOfClass:[NSArray class]])vc.participants=gm[@"participants"];
    }
    if(ValidGroup(dialog))[self performGroupAction:9 dialog:dialog target:nil text:nil flag:NO];
    [self lookupPictureForDialog:dialog fullSize:YES];
    UINavigationController *nav=[[UINavigationController alloc] initWithRootViewController:vc];
    nav.modalPresentationStyle=UIModalPresentationFormSheet;
    [presenter presentViewController:nav animated:YES completion:nil];
}

- (void)conversationInfo:(ZFLConversationInfoController*)vc didRequestGroupAction:(uint32_t)opCode arg:(nullable NSString*)arg flag:(BOOL)flag {
    [self performGroupAction:opCode dialog:vc.dialogId target:(opCode<=4?arg:nil) text:(opCode==7||opCode==11?arg:nil) flag:flag];
}
- (void)conversationInfo:(ZFLConversationInfoController*)vc didSelectDisappearingSeconds:(uint32_t)seconds {
    [self setChatEphemeralSeconds:seconds forDialog:vc.dialogId];
}
- (void)conversationInfo:(ZFLConversationInfoController*)vc didToggleChatFlag:(NSString*)flagKey enabled:(BOOL)enabled {
    uint32_t act=0;
    if([flagKey isEqualToString:@"mute"])act=3;
    else if([flagKey isEqualToString:@"lock"])act=4;
    else if([flagKey isEqualToString:@"favorite"]||[flagKey isEqualToString:@"pin"])act=2;
    else if([flagKey isEqualToString:@"block"])act=8;
    if(act>0)[self performAppStateAction:act dialog:vc.dialogId targetId:nil fromMe:NO flag:enabled text:nil];
}
- (void)conversationInfoDidRequestManageLabels:(ZFLConversationInfoController*)vc {
    [self presentLabelsManagerForDialog:vc.dialogId presenter:vc];
}
- (void)conversationInfo:(ZFLConversationInfoController*)vc didOpenSharedItem:(NSDictionary*)item {
    (void)vc;
    NSString *u=[item[@"url"] isKindOfClass:[NSString class]]?item[@"url"]:nil;
    if(u.length){
        NSURL *url=[NSURL URLWithString:u];
        if(url)[[UIApplication sharedApplication] openURL:url];
    }
}

- (void)openTargetURL:(NSString*)rawTarget presenter:(UIViewController*)presenter {
    NSDictionary *res=[ZFLCoreBridge resolveTarget:rawTarget?:@""];
    NSString *chat=[res[@"chat"] isKindOfClass:[NSString class]]?res[@"chat"]:nil;
    if(!chat.length){[self setStatus:@"Invalid WhatsApp link or phone number"];return;}
    [self openHistory:chat];
    NSString *prefill=[res[@"text"] isKindOfClass:[NSString class]]?res[@"text"]:nil;
    if(prefill.length)[self saveDraft:prefill forDialog:chat];
    if(_railChatDetail){
        [self openRailRow:@{@"dialog":chat,@"title":(res[@"display_name"]?:chat)}];
    }
    (void)presenter;
    [self setStatus:[NSString stringWithFormat:@"Opened chat %@",res[@"display_name"]?:chat]];
}

- (void)richCardDidTapPollOption:(NSString*)optionName messageId:(NSString*)messageId {
    for(ZFLLiveMessage *m in _messages){
        if([m.identifier isEqualToString:messageId]){
            [self votePollMessage:m optionHashes:@[optionName]];
            return;
        }
    }
}
- (void)richCardDidTapInteractiveButton:(NSString*)buttonId title:(NSString*)title messageId:(NSString*)messageId {
    (void)buttonId;(void)messageId;
    [self setStatus:[NSString stringWithFormat:@"Selected \"%@\"",title?:@"Action"]];
}
- (void)richCardDidTapLocationLat:(double)lat lon:(double)lon title:(nullable NSString*)title {
    NSString *q=title.length?[title stringByAddingPercentEncodingWithAllowedCharacters:[NSCharacterSet URLQueryAllowedCharacterSet]]:@"Location";
    NSURL *maps=[NSURL URLWithString:[NSString stringWithFormat:@"https://maps.apple.com/?ll=%.6f,%.6f&q=%@",lat,lon,q?:@"Location"]];
    if(maps)[[UIApplication sharedApplication] openURL:maps];
}
- (void)richCardDidTapContactVCard:(NSDictionary*)vcard {
    NSArray *phones=[vcard[@"phones"] isKindOfClass:[NSArray class]]?vcard[@"phones"]:nil;
    if(phones.count){
        [self openTargetURL:phones.firstObject presenter:(_activeSplitVC?:[UIApplication sharedApplication].keyWindow.rootViewController)];
    }
}
- (void)richCardDidTapLinkURL:(NSURL*)url {
    NSString *s=url.absoluteString?:@"";
    NSData *d=[s dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t out[2048];uint32_t n=0;
    if(d.length&&zfl_core_sanitize_external_url(d.bytes,(uint32_t)d.length,out,sizeof(out),&n)==0&&n>0){
        NSURL *safe=[NSURL URLWithString:[[NSString alloc] initWithBytes:out length:n encoding:NSUTF8StringEncoding]];
        if(safe)[[UIApplication sharedApplication] openURL:safe];
    }
}
- (void)richCardDidTapPlayVoiceMessageId:(NSString*)messageId {
    NSString *dlg=self.activePinDialogId ?: DialogID;
    for(ZFLLiveMessage *m in _messages){
        if([m.identifier isEqualToString:messageId]&&m.dialogIdentifier.length){
            dlg=m.dialogIdentifier;break;
        }
    }
    [self showVoiceBarForDialog:dlg messageId:messageId title:@"Voice Message" playing:YES progress:0.2f];
}
- (void)richCardDidTapCycleVoiceSpeedForMessageId:(NSString*)messageId {
    (void)messageId;
    [self voiceBarDidCycleSpeed:self.activeVoiceBar];
}
- (void)richCardDidTapOpenMediaItemAtIndex:(NSUInteger)index messageId:(NSString*)messageId {
    (void)messageId;
    ZFLMediaViewerController *viewer=[[ZFLMediaViewerController alloc] initWithItems:@[] initialIndex:index];
    UINavigationController *nav=[[UINavigationController alloc] initWithRootViewController:viewer];
    nav.modalPresentationStyle=UIModalPresentationFullScreen;
    UIViewController *root=_activeSplitVC ?: [UIApplication sharedApplication].keyWindow.rootViewController;
    [root presentViewController:nav animated:YES completion:nil];
}
- (void)richCardDidTapOpenDocumentMessageId:(NSString*)messageId {
    for(ZFLLiveMessage *m in _messages){
        if([m.identifier isEqualToString:messageId]){
            [self openMedia:m presenter:(_activeSplitVC?:[UIApplication sharedApplication].keyWindow.rootViewController)];
            return;
        }
    }
}

- (void)showVoiceBarForDialog:(NSString*)dialog messageId:(NSString*)messageId title:(NSString*)title playing:(BOOL)playing progress:(float)progress {
    if(self.voiceSpeedRate<=0.5f)self.voiceSpeedRate=1.0f;
    self.activeVoiceDialogId=dialog;
    self.activeVoiceMessageId=messageId;
    if(!self.activeVoiceBar){
        self.activeVoiceBar=[[ZFLVoiceBarView alloc] initWithFrame:CGRectMake(0, 64.0, 320.0, ZFLMetricVoiceBarHeight)];
        self.activeVoiceBar.delegate=self;
    }
    [self.activeVoiceBar updateWithTitle:title dialogId:dialog messageId:messageId playing:playing speedRate:self.voiceSpeedRate progress:progress];
    ZFLSplitViewController *split=_activeSplitVC;
    UIView *hostView=(split&&split.viewControllers.count>1)?split.viewControllers[1].view:split.view;
    if(hostView){
        self.activeVoiceBar.frame=CGRectMake(0, 64.0, CGRectGetWidth(hostView.bounds), ZFLMetricVoiceBarHeight);
        self.activeVoiceBar.autoresizingMask=UIViewAutoresizingFlexibleWidth;
        if(self.activeVoiceBar.superview!=hostView)[hostView addSubview:self.activeVoiceBar];
        [hostView bringSubviewToFront:self.activeVoiceBar];
        self.activeVoiceBar.hidden=NO;
    }
}
- (void)voiceBarDidTogglePlayPause:(ZFLVoiceBarView*)bar {
    (void)bar;
    BOOL nowPlay=YES;
    [self.activeVoiceBar updateWithTitle:@"Voice Message" dialogId:self.activeVoiceDialogId messageId:self.activeVoiceMessageId playing:nowPlay speedRate:self.voiceSpeedRate progress:0.35f];
}
- (void)voiceBarDidCycleSpeed:(ZFLVoiceBarView*)bar {
    (void)bar;
    if(self.voiceSpeedRate<1.4f)self.voiceSpeedRate=1.5f;
    else if(self.voiceSpeedRate<1.9f)self.voiceSpeedRate=2.0f;
    else self.voiceSpeedRate=1.0f;
    [self.activeVoiceBar updateWithTitle:@"Voice Message" dialogId:self.activeVoiceDialogId messageId:self.activeVoiceMessageId playing:YES speedRate:self.voiceSpeedRate progress:0.35f];
}
- (void)voiceBarDidTapJumpToChat:(ZFLVoiceBarView*)bar {
    if(bar.dialogId.length)[self openHistory:bar.dialogId];
}
- (void)voiceBarDidTapClose:(ZFLVoiceBarView*)bar {
    bar.hidden=YES;
}

- (void)stagingStrip:(ZFLStagingStripView*)strip didTapRemoveAtIndex:(NSUInteger)index {
    (void)strip;
    if(index<[self parityStaged].count)[[self parityStaged] removeObjectAtIndex:index];
    [self.activeStagingStrip setStagedItems:[self parityStaged]];
}
- (void)stagingStrip:(ZFLStagingStripView*)strip didTapEditAtIndex:(NSUInteger)index {
    (void)strip;
    if(index>=[self parityStaged].count)return;
    UIImage *img=[self parityStaged][index][@"image"];
    if(![img isKindOfClass:[UIImage class]])return;
    self.activeEditStagedIndex=index;
    ZFLImageCropEditorController *ed=[[ZFLImageCropEditorController alloc] initWithImage:img];
    ed.delegate=self;
    UINavigationController *nav=[[UINavigationController alloc] initWithRootViewController:ed];
    nav.modalPresentationStyle=UIModalPresentationFullScreen;
    UIViewController *root=self.activeEditPresenter ?: (_activeSplitVC ?: [UIApplication sharedApplication].keyWindow.rootViewController);
    [root presentViewController:nav animated:YES completion:nil];
}
- (void)stagingStripDidTapSendAll:(ZFLStagingStripView*)strip {
    (void)strip;
    [[self parityStaged] removeAllObjects];
    [self.activeStagingStrip setStagedItems:@[]];
    [self setStatus:@"Sent staged attachments"];
}
- (void)imageCropEditor:(ZFLImageCropEditorController*)editor didFinishWithImage:(UIImage*)editedImage editState:(NSDictionary*)editState {
    (void)editState;
    if(self.activeEditStagedIndex<[self parityStaged].count&&editedImage){
        NSMutableDictionary *d=[[self parityStaged][self.activeEditStagedIndex] mutableCopy];
        d[@"image"]=editedImage;
        [self parityStaged][self.activeEditStagedIndex]=d;
        [self.activeStagingStrip setStagedItems:[self parityStaged]];
    }
    [editor dismissViewControllerAnimated:YES completion:nil];
}
- (void)imageCropEditorDidCancel:(ZFLImageCropEditorController*)editor {
    [editor dismissViewControllerAnimated:YES completion:nil];
}

- (void)callBannerDidTapReturnToCall:(ZFLCallBannerView*)banner {
    banner.hidden=YES;
    if(_activeCallVC){
        UIViewController *root=_activeSplitVC ?: [UIApplication sharedApplication].keyWindow.rootViewController;
        [root presentViewController:_activeCallVC animated:YES completion:nil];
    }
}
- (void)callBannerDidTapHangup:(ZFLCallBannerView*)banner {
    banner.hidden=YES;
    [self callAction:4 callId:_currentCallID?:@"" flag:NO];
}

@end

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

@interface ZFLSearchArchiveController : UITableViewController <UISearchBarDelegate>
@property(nonatomic,weak) ZFLLiveBackend *backend;
@property(nonatomic,copy) NSString *dialogIdentifier;
@end
@implementation ZFLSearchArchiveController {
    UISearchBar *_bar;
    NSMutableArray *_rows;
    BOOL _hasMore;
    BOOL _truncated;
    int64_t _nextTs;
    int64_t _nextSeq;
    NSString *_activeQuery;
    NSString *_statusNote;
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.title=self.dialogIdentifier.length?@"Search Chat":@"Search Saved History";
    UIBarButtonItem *doneBtn=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(close)];
    UIBarButtonItem *datesBtn=[[UIBarButtonItem alloc]initWithTitle:@"Dates" style:UIBarButtonItemStylePlain target:self action:@selector(browseByDate)];
    self.navigationItem.rightBarButtonItems=@[doneBtn, datesBtn];
    _bar=[[UISearchBar alloc]initWithFrame:CGRectMake(0,0,self.view.bounds.size.width,44)];
    _bar.delegate=self;_bar.placeholder=@"Search encrypted archive…";
    self.tableView.tableHeaderView=_bar;
    self.tableView.tableFooterView=[[UIView alloc]initWithFrame:CGRectZero];
    _rows=[NSMutableArray array];
    [self applyTheme];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
}
- (void)browseByDate {
    NSMutableArray *items=[NSMutableArray array];
    for(NSDictionary *r in _rows){
        [items addObject:@{@"id":(r[@"id"]?:r[@"message_id"]?:@""),@"ts":(r[@"timestamp"]?:@0)}];
    }
    if(items.count==0 && self.dialogIdentifier.length){
        [self.backend fetchMessagesForDialogIdentifier:self.dialogIdentifier completion:^(NSArray<NGMessage*> *msgs){
            NSMutableArray *mItems=[NSMutableArray array];
            for(NGMessage *m in msgs){
                [mItems addObject:@{@"id":(m.identifier?:@""),@"ts":@((int64_t)[m.date timeIntervalSince1970])}];
            }
            [self showCalendarSheetForItems:mItems];
        }];
        return;
    }
    [self showCalendarSheetForItems:items];
}
- (void)showCalendarSheetForItems:(NSArray<NSDictionary*>*)items {
    NSDictionary *cal=[ZFLCoreBridge calendarIndex:@{@"messages":items?:@[]}];
    NSArray *buckets=[cal[@"days"] isKindOfClass:[NSArray class]]?cal[@"days"]:@[];
    UIAlertController *sheet=[UIAlertController alertControllerWithTitle:@"Jump to Date" message:(buckets.count?@"Select a day":@"No indexed timestamps yet — run a search or open a chat first.") preferredStyle:UIAlertControllerStyleActionSheet];
    NSUInteger limit=MIN((NSUInteger)12,buckets.count);
    for(NSUInteger i=0;i<limit;i++){
        NSDictionary *b=buckets[i];
        NSString *day=b[@"date_iso"]?:@"";
        NSString *mid=b[@"first_msg_id"]?:@"";
        [sheet addAction:[UIAlertAction actionWithTitle:day style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
            (void)a;
            if(mid.length){
                [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLJumpToMessageNotification" object:nil userInfo:@{@"messageId":mid,@"dialog":(self.dialogIdentifier?:@"")}];
            }
            [self close];
        }]];
    }
    [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    sheet.popoverPresentationController.barButtonItem=self.navigationItem.rightBarButtonItems.lastObject;
    [self presentViewController:sheet animated:YES completion:nil];
}
- (void)dealloc { [[NSNotificationCenter defaultCenter] removeObserver:self]; }
- (void)applyTheme {
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor=p.panelColor;
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    [[ZFLThemeManager sharedManager] applyThemeToSearchBar:_bar];
    [[ZFLThemeManager sharedManager] applyThemeToTableView:self.tableView grouped:NO empty:(_rows.count==0&&!_hasMore&&!_statusNote.length)];
    [self.tableView reloadData];
}
- (void)close{[self dismissViewControllerAnimated:YES completion:nil];}
- (void)applySearchResult:(NSDictionary*)res append:(BOOL)append {
    if(!append)[_rows removeAllObjects];
    if([res[@"error"] boolValue]){
        _hasMore=NO;_statusNote=@"Search failed or archive locked";
    }else{
        NSArray *items=[res[@"rows"] isKindOfClass:[NSArray class]]?res[@"rows"]:@[];
        [_rows addObjectsFromArray:items];
        _hasMore=[res[@"more"] boolValue];
        _truncated=[res[@"truncated"] boolValue];
        _nextTs=[res[@"next_before_timestamp"] longLongValue];
        _nextSeq=[res[@"next_before_seq"] longLongValue];
        _statusNote=_truncated?@"Showing bounded page — tap Load more":(_rows.count==0?@"No matching saved messages":nil);
    }
    [[ZFLThemeManager sharedManager] applyThemeToTableView:self.tableView grouped:NO empty:(_rows.count==0&&!_hasMore&&!_statusNote.length)];
    [self.tableView reloadData];
}
- (void)runSearchReset:(BOOL)reset {
    if(!_activeQuery.length)return;
    NSString *q=[_activeQuery copy];
    int64_t ts=reset?0:_nextTs;
    int64_t seq=reset?0:_nextSeq;
    __weak ZFLSearchArchiveController *ws=self;
    [self.backend searchArchiveQuery:q dialog:self.dialogIdentifier beforeTimestamp:ts beforeSeq:seq completion:^(NSDictionary *res){
        [ws applySearchResult:res append:!reset];
    }];
}
- (void)searchBarSearchButtonClicked:(UISearchBar*)searchBar {
    [searchBar resignFirstResponder];
    _activeQuery=[searchBar.text copy];
    _nextTs=0;_nextSeq=0;_hasMore=NO;_statusNote=nil;
    [self runSearchReset:YES];
}
- (NSInteger)tableView:(UITableView*)tv numberOfRowsInSection:(NSInteger)section {
    return _rows.count+((_hasMore||_statusNote.length)?1:0);
}
- (UITableViewCell*)tableView:(UITableView*)tv cellForRowAtIndexPath:(NSIndexPath*)ip {
    UITableViewCell *cell=[tv dequeueReusableCellWithIdentifier:@"s"];
    if(!cell)cell=[[UITableViewCell alloc]initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"s"];
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:NO];
    if((NSUInteger)ip.row>=_rows.count){
        cell.textLabel.text=_hasMore?@"Load more results…":(_statusNote?:@"");
        cell.textLabel.textColor=_hasMore?p.accentColor:p.secondaryColor;
        cell.detailTextLabel.text=_hasMore?(_statusNote?:@"Tap to fetch next archive page"):@"";
        cell.detailTextLabel.textColor=p.dimColor;
        return cell;
    }
    NSDictionary *r=_rows[ip.row];
    cell.textLabel.text=[r[@"text"] isKindOfClass:[NSString class]]?r[@"text"]:@"";
    cell.textLabel.textColor=p.textColor;
    cell.detailTextLabel.text=[NSString stringWithFormat:@"%@ · %@",r[@"dialog"]?:@"",r[@"timestamp"]?:@""];
    cell.detailTextLabel.textColor=p.secondaryColor;
    return cell;
}
- (void)tableView:(UITableView*)tv didSelectRowAtIndexPath:(NSIndexPath*)ip {
    [tv deselectRowAtIndexPath:ip animated:YES];
    if((NSUInteger)ip.row>=_rows.count){
        if(_hasMore)[self runSearchReset:NO];
        return;
    }
    NSDictionary *r=_rows[ip.row];
    NSString *mid=[r[@"id"] isKindOfClass:[NSString class]]?r[@"id"]:([r[@"message_id"] isKindOfClass:[NSString class]]?r[@"message_id"]:@"");
    NSString *dlg=[r[@"dialog"] isKindOfClass:[NSString class]]?r[@"dialog"]:(self.dialogIdentifier?:@"");
    if(mid.length){
        [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLJumpToMessageNotification" object:nil userInfo:@{@"messageId":mid,@"dialog":dlg}];
    }
    [self close];
}
@end

@interface ZFLStickerViewController : UITableViewController <UIDocumentPickerDelegate>
@property(nonatomic,weak) ZFLLiveBackend *backend;
@property(nonatomic,copy) NSString *dialogIdentifier;
@end
@implementation ZFLStickerViewController {
    NSArray *_favorites;
    NSArray *_recents;
    UIDocumentPickerViewController *_picker;
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.title=@"Stickers & Maker";
    self.tableView.tableFooterView=[[UIView alloc]initWithFrame:CGRectZero];
    self.navigationItem.leftBarButtonItem=[[UIBarButtonItem alloc]initWithTitle:@"Add WebP" style:UIBarButtonItemStylePlain target:self action:@selector(pickWebP)];
    self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(close)];
    [self applyTheme];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
    [self reloadOp:0 hash:nil webpHead:nil byteLen:0];
}
- (void)dealloc { [[NSNotificationCenter defaultCenter] removeObserver:self]; }
- (void)applyTheme {
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor=p.panelColor;
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    [[ZFLThemeManager sharedManager] applyThemeToTableView:self.tableView grouped:NO empty:(_favorites.count==0&&_recents.count==0)];
    [self.tableView reloadData];
}
- (void)close{[self dismissViewControllerAnimated:YES completion:nil];}
- (void)showAlert:(NSString*)title msg:(NSString*)msg {
    UIAlertController *a=[UIAlertController alertControllerWithTitle:title message:msg preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
    [self presentViewController:a animated:YES completion:nil];
}
static NSString *ZFLSha256HexBytes(const void *bytes, size_t len) {
    uint8_t digest[CC_SHA256_DIGEST_LENGTH];
    CC_SHA256(bytes, (CC_LONG)len, digest);
    NSMutableString *hex = [NSMutableString stringWithCapacity:CC_SHA256_DIGEST_LENGTH * 2];
    for (int i = 0; i < CC_SHA256_DIGEST_LENGTH; i++) [hex appendFormat:@"%02x", digest[i]];
    return [hex copy];
}
- (NSString*)localStickerPathForHash:(NSString*)hash {
    NSString *base=[self.backend supportDirectoryPath];
    NSString *acct=[self.backend archiveAccountKey];
    if(!base.length||!acct.length||!hash.length)return nil;
    NSCharacterSet *bad=[[NSCharacterSet characterSetWithCharactersInString:@"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_."] invertedSet];
    NSString *clean=[[hash componentsSeparatedByCharactersInSet:bad] componentsJoinedByString:@"_"];
    if(!clean.length)return nil;
    NSData *aD=[acct dataUsingEncoding:NSUTF8StringEncoding];
    NSString *acctHex=ZFLSha256HexBytes(aD.bytes,(size_t)aD.length);
    NSString *root=[base stringByAppendingPathComponent:@"ZFLStickers"];
    mkdir(root.fileSystemRepresentation,0700);
    NSString *dir=[root stringByAppendingPathComponent:acctHex];
    mkdir(dir.fileSystemRepresentation,0700);
    return [dir stringByAppendingPathComponent:[clean stringByAppendingString:@".webp"]];
}
- (BOOL)reloadOp:(uint32_t)op hash:(NSString*)hash webpHead:(NSData*)head byteLen:(uint32_t)bl {
    NSString *dir=[self.backend supportDirectoryPath],*acct=[self.backend archiveAccountKey];
    if(!dir.length||!acct.length)return NO;
    NSData *dD=[dir dataUsingEncoding:NSUTF8StringEncoding],*aD=[acct dataUsingEncoding:NSUTF8StringEncoding];
    NSData *hD=[(hash?:@"") dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t buf[16384];uint32_t n=0;
    if(zfl_live_sticker_collection_op(dD.bytes,(uint32_t)dD.length,aD.bytes,(uint32_t)aD.length,op,
        hD.bytes,(uint32_t)hD.length,head.bytes,(uint32_t)head.length,bl,buf,sizeof(buf),&n)==0&&n>0&&n<=sizeof(buf)){
        id obj=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:buf length:n] options:0 error:nil];
        if([obj isKindOfClass:[NSDictionary class]]){
            _favorites=[obj[@"favorites"] isKindOfClass:[NSArray class]]?obj[@"favorites"]:@[];
            _recents=[obj[@"recents"] isKindOfClass:[NSArray class]]?obj[@"recents"]:@[];
            [self.tableView reloadData];
            return YES;
        }
    }
    return NO;
}
- (BOOL)sendStickerFile:(ZFLAttachmentFile*)f {
    zfl_live *eng=[self.backend liveEngine];
    if(!eng||![self.backend canAttachTo:self.dialogIdentifier])return NO;
    ZFLAttachmentFile *spool=[ZFLAttachmentFile scratch];
    if(!spool||!ZFLSpoolRoom(spool,f.length,0))return NO;
    struct statfs fs;uint64_t avail=0;
    if(fstatfs(spool.fd,&fs)==0&&fs.f_bavail>0&&fs.f_bsize>0)avail=(uint64_t)fs.f_bavail*(uint64_t)fs.f_bsize;
    uint64_t reserved=0;
    if(zfl_live_media_cache_op(4,NULL,0,0,f.length,avail,&reserved)!=0)return NO;
    NSData *route=[self.dialogIdentifier dataUsingEncoding:NSUTF8StringEncoding];
    NSData *fn=[@"sticker.webp" dataUsingEncoding:NSUTF8StringEncoding];
    int32_t rc=zfl_live_send_file(eng,route.bytes,(uint32_t)route.length,2,fn.bytes,(uint32_t)fn.length,f.fd,spool.fd,(const uint8_t*)"{}",2);
    zfl_live_media_cache_op(5,NULL,0,0,f.length,avail,NULL);
    return rc==0;
}
- (void)pickWebP {
    _picker=[[UIDocumentPickerViewController alloc]initWithDocumentTypes:@[@"public.item",@"public.image"] inMode:UIDocumentPickerModeImport];
    _picker.delegate=self;
    [self presentViewController:_picker animated:YES completion:nil];
}
- (void)documentPicker:(UIDocumentPickerViewController*)controller didPickDocumentAtURL:(NSURL*)url {
    _picker=nil;
    NSString *ext=url.pathExtension.lowercaseString?:@"";
    if(![ext isEqualToString:@"webp"]){
        NSString *dir=[self.backend supportDirectoryPath];
        if(dir.length){
            NSError *impErr=nil;
            NSDictionary *entry=[ZFLStickerImporter importStickerAtURL:url intoPacksRoot:[dir stringByAppendingPathComponent:@"stickers"] emojis:@"⭐" error:&impErr];
            if(entry){
                [self reloadOp:0 hash:nil webpHead:nil byteLen:0];
                [self showAlert:@"Sticker Imported" msg:[NSString stringWithFormat:@"Imported %@",entry[@"name"]?:@"sticker"]];
                return;
            }
            if(impErr){[self showAlert:@"Sticker Maker" msg:impErr.localizedDescription];return;}
        }
    }
    ZFLAttachmentFile *f=[ZFLAttachmentFile openURL:url];
    if(!f||f.length==0||f.length>512*1024){
        [self showAlert:@"Sticker Maker" msg:@"Select a valid WebP sticker <= 512 KiB."];return;
    }
    uint8_t *buf=malloc((size_t)f.length);
    if(!buf||ZFLReadImageBytes((__bridge void*)f,buf,0,(size_t)f.length)!=(size_t)f.length){
        if(buf)free(buf);
        [self showAlert:@"Sticker Maker" msg:@"Unable to read selected WebP sticker."];return;
    }
    size_t headLen=(size_t)MIN((uint64_t)512,f.length);
    NSData *headData=[NSData dataWithBytes:buf length:headLen];
    NSString *h=[@"zfl-maker-" stringByAppendingString:ZFLSha256HexBytes(buf,(size_t)f.length)];
    // Validate first via dry preflight collection check or write atomic temp after validation:
    // validate WebP dimensions & length via reloadOp:5? First ensure local path is writable before indexing.
    NSString *cached=[self localStickerPathForHash:h];
    NSString *tmpPath=cached?[cached stringByAppendingFormat:@".tmp-%@",[[NSUUID UUID] UUIDString]]:nil;
    BOOL wrote=NO;
    if(cached.length&&tmpPath.length){
        int outFd=open(tmpPath.fileSystemRepresentation,O_WRONLY|O_CREAT|O_EXCL|O_NOFOLLOW,0600);
        if(outFd>=0){
            size_t total=0;BOOL ok=YES;
            while(total<(size_t)f.length){
                ssize_t w=write(outFd,buf+total,(size_t)f.length-total);
                if(w<=0){ok=NO;break;}
                total+=(size_t)w;
            }
            if(ok&&fsync(outFd)==0&&close(outFd)==0){
                wrote=(rename(tmpPath.fileSystemRepresentation,cached.fileSystemRepresentation)==0);
            }else{
                close(outFd);
            }
            if(!wrote)unlink(tmpPath.fileSystemRepresentation);
        }
    }
    free(buf);
    if(!wrote){
        [self showAlert:@"Sticker Maker" msg:@"Could not persist sticker safely in app cache."];return;
    }
    if(![self reloadOp:5 hash:h webpHead:headData byteLen:(uint32_t)f.length]){
        unlink(cached.fileSystemRepresentation);
        [self showAlert:@"Sticker Maker" msg:@"File is not a valid static/animated WebP sticker (512x512 max)."];return;
    }
    if(![self sendStickerFile:f]){
        [self showAlert:@"Sticker" msg:@"Sticker saved locally but failed to queue upload."];
    }else{
        [self close];
    }
}
- (NSInteger)numberOfSectionsInTableView:(UITableView*)tv{return 2;}
- (NSString*)tableView:(UITableView*)tv titleForHeaderInSection:(NSInteger)s{return s==0?@"Favorites":@"Recent Stickers";}
- (NSInteger)tableView:(UITableView*)tv numberOfRowsInSection:(NSInteger)s{return s==0?_favorites.count:_recents.count;}
- (UITableViewCell*)tableView:(UITableView*)tv cellForRowAtIndexPath:(NSIndexPath*)ip {
    UITableViewCell *cell=[tv dequeueReusableCellWithIdentifier:@"st"];
    if(!cell)cell=[[UITableViewCell alloc]initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"st"];
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:NO];
    NSString *h=(ip.section==0?_favorites:_recents)[ip.row];
    NSString *cached=[self localStickerPathForHash:h];
    struct stat st;
    BOOL hasLocal=cached.length&&lstat(cached.fileSystemRepresentation,&st)==0&&S_ISREG(st.st_mode)&&st.st_size>0&&st.st_size<=512*1024&&access(cached.fileSystemRepresentation,R_OK)==0;
    cell.textLabel.text=h;
    cell.textLabel.textColor=p.textColor;
    cell.detailTextLabel.text=hasLocal?@"Tap to send · (i) to toggle favorite":(ip.section==0?@"Tap to unfavorite":@"Tap to favorite");
    cell.detailTextLabel.textColor=p.secondaryColor;
    cell.tintColor=p.accentColor;
    cell.accessoryType=UITableViewCellAccessoryDetailButton;
    return cell;
}
- (void)tableView:(UITableView*)tv accessoryButtonTappedForRowWithIndexPath:(NSIndexPath*)ip {
    NSString *h=(ip.section==0?_favorites:_recents)[ip.row];
    [self reloadOp:ip.section==0?3:2 hash:h webpHead:nil byteLen:0];
}
- (void)tableView:(UITableView*)tv didSelectRowAtIndexPath:(NSIndexPath*)ip {
    [tv deselectRowAtIndexPath:ip animated:YES];
    NSString *h=(ip.section==0?_favorites:_recents)[ip.row];
    NSString *cached=[self localStickerPathForHash:h];
    struct stat st;
    if(cached.length&&lstat(cached.fileSystemRepresentation,&st)==0&&S_ISREG(st.st_mode)&&st.st_size>0&&st.st_size<=512*1024&&access(cached.fileSystemRepresentation,R_OK)==0){
        ZFLAttachmentFile *f=[ZFLAttachmentFile openURL:[NSURL fileURLWithPath:cached]];
        if(f&&[self sendStickerFile:f]){[self close];return;}
    }
    [self reloadOp:ip.section==0?3:2 hash:h webpHead:nil byteLen:0];
}
@end

@interface ZFLBatchComposerController : UITableViewController <UIDocumentPickerDelegate>
@property(nonatomic,weak) ZFLLiveBackend *backend;
@property(nonatomic,copy) NSString *dialogIdentifier;
@end
@implementation ZFLBatchComposerController {
    NSMutableArray<NSURL*> *_urls;
    NSMutableArray<NSString*> *_statuses;
    UITextField *_caption;
    UIDocumentPickerViewController *_picker;
    BOOL _sending,_cancelled;
    NSUInteger _currentIdx;
    NSString *_activeOpId;
    uint64_t _activeReservedBytes;
    uint64_t _batchSeq;
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.title=@"Multi-File Batch";
    _urls=[NSMutableArray array];
    _statuses=[NSMutableArray array];
    _caption=[[UITextField alloc]initWithFrame:CGRectMake(0,0,self.view.bounds.size.width,40)];
    _caption.borderStyle=UITextBorderStyleNone;
    _caption.leftView=[[UIView alloc]initWithFrame:CGRectMake(0,0,12,1)];
    _caption.leftViewMode=UITextFieldViewModeAlways;
    _caption.placeholder=@"Optional batch caption (first attachment)";
    self.tableView.tableHeaderView=_caption;
    self.tableView.tableFooterView=[[UIView alloc]initWithFrame:CGRectZero];
    self.navigationItem.leftBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemCancel target:self action:@selector(close)];
    self.navigationItem.rightBarButtonItems=@[
        [[UIBarButtonItem alloc]initWithTitle:@"Send Batch" style:UIBarButtonItemStyleDone target:self action:@selector(sendBatch)],
        [[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemAdd target:self action:@selector(addFile)]
    ];
    [self applyTheme];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(batchUploadTerminal:) name:@"ZFLBatchUploadTerminalNotification" object:nil];
}
- (void)applyTheme {
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor=p.panelColor;
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    _caption.backgroundColor=p.surfaceColor;
    _caption.textColor=p.textColor;
    _caption.tintColor=p.accentColor;
    _caption.keyboardAppearance=[ZFLThemeManager sharedManager].keyboardAppearance;
    _caption.attributedPlaceholder=[[NSAttributedString alloc] initWithString:@"Optional batch caption (first attachment)" attributes:@{NSForegroundColorAttributeName:p.dimColor}];
    [[ZFLThemeManager sharedManager] applyThemeToTableView:self.tableView grouped:NO empty:(_urls.count==0)];
    [self.tableView reloadData];
}
- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
    if(_activeReservedBytes>0){
        zfl_live_media_cache_op(5,NULL,0,0,_activeReservedBytes,0,NULL);
        _activeReservedBytes=0;
    }
}
- (void)releaseActiveReservation {
    if(_activeReservedBytes>0){
        zfl_live_media_cache_op(5,NULL,0,0,_activeReservedBytes,0,NULL);
        _activeReservedBytes=0;
    }
}
- (void)close {
    _cancelled=YES;
    if(_sending){
        for(NSUInteger k=_currentIdx;k<_urls.count;k++){
            zfl_cancel_batch_job((uint32_t)k,zfl_live_batch_state_op);
            if(k<_statuses.count&&([_statuses[k] isEqual:@"Ready"]||[_statuses[k] isEqual:@"Uploading…"]||[_statuses[k] isEqual:@"Sending…"]))
                _statuses[k]=@"Cancelled";
        }
        _sending=NO;
    }
    _activeOpId=nil;
    [self releaseActiveReservation];
    [self dismissViewControllerAnimated:YES completion:nil];
}
- (void)addFile {
    if(_sending||_urls.count>=8)return;
    _picker=[[UIDocumentPickerViewController alloc]initWithDocumentTypes:@[@"public.item"] inMode:UIDocumentPickerModeImport];
    _picker.delegate=self;[self presentViewController:_picker animated:YES completion:nil];
}
- (void)documentPicker:(UIDocumentPickerViewController*)controller didPickDocumentAtURL:(NSURL*)url {
    _picker=nil;if(url){[_urls addObject:url];[_statuses addObject:@"Ready"];[self.tableView reloadData];}
}
- (void)sendBatch {
    zfl_live *eng=[self.backend liveEngine];
    if(_sending||!_urls.count||!eng){if(!_urls.count)[self close];return;}
    NSMutableArray *names=[NSMutableArray array];
    for(NSURL *u in _urls)[names addObject:u.lastPathComponent?:@"file.bin"];
    NSData *dD=[self.dialogIdentifier dataUsingEncoding:NSUTF8StringEncoding];
    NSData *fD=[[names componentsJoinedByString:@"\n"] dataUsingEncoding:NSUTF8StringEncoding];
    NSString *capText=_caption.text?:@"";
    NSData *cD=[capText dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t outBuf[8192];uint32_t outLen=0;
    if(zfl_live_batch_send_preflight(dD.bytes,(uint32_t)dD.length,1,fD.bytes,(uint32_t)fD.length,
        cD.bytes,(uint32_t)cD.length,NULL,0,NULL,0,outBuf,sizeof(outBuf),&outLen)!=0){
        UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Batch" message:@"Batch preflight rejected these files." preferredStyle:UIAlertControllerStyleAlert];
        [a addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
        [self presentViewController:a animated:YES completion:nil];return;
    }
    _sending=YES;_cancelled=NO;_currentIdx=0;
    self.navigationItem.rightBarButtonItems.firstObject.enabled=NO;
    [self sendBatchStepAtIndex:0 caption:capText routeData:dD];
}
- (void)sendBatchStepAtIndex:(NSUInteger)i caption:(NSString*)capText routeData:(NSData*)dD {
    zfl_live *eng=[self.backend liveEngine];
    if(_cancelled||!eng||i>=_urls.count){
        _sending=NO;_activeOpId=nil;[self releaseActiveReservation];
        if(!_cancelled)[self close];
        return;
    }
    _currentIdx=i;
    uint8_t outBuf[4096];uint32_t bLen=0;
    if(zfl_live_batch_state_op(1,(uint32_t)i,NULL,0,outBuf,sizeof(outBuf),&bLen)!=0){
        _sending=NO;_activeOpId=nil;[self releaseActiveReservation];[self close];return;
    }
    _statuses[i]=@"Uploading…";[self.tableView reloadData];
    ZFLAttachmentFile *f=[ZFLAttachmentFile openURL:_urls[i]];
    ZFLAttachmentFile *spool=[ZFLAttachmentFile scratch];
    uint64_t avail=0;struct statfs fs;
    if(spool&&fstatfs(spool.fd,&fs)==0&&fs.f_bavail>0&&fs.f_bsize>0)avail=(uint64_t)fs.f_bavail*(uint64_t)fs.f_bsize;
    uint64_t reserved=0;
    int32_t rc=-1;
    NSString *opId=[NSString stringWithFormat:@"batch-%llu-%lu",(unsigned long long)++_batchSeq,(unsigned long)i];
    if(f&&spool&&ZFLSpoolRoom(spool,f.length,0)&&zfl_live_media_cache_op(4,NULL,0,0,f.length,avail,&reserved)==0){
        _activeReservedBytes=f.length;
        NSData *fn=[(_urls[i].lastPathComponent?:@"file.bin") dataUsingEncoding:NSUTF8StringEncoding];
        NSDictionary *metaObj=(i==0&&capText.length>0)?@{@"caption":capText}:@{};
        NSData *metaData=[NSJSONSerialization dataWithJSONObject:metaObj options:0 error:nil]?:[NSData dataWithBytes:"{}" length:2];
        NSData *specData=[NSJSONSerialization dataWithJSONObject:@{@"op_id":opId} options:0 error:nil];
        uint32_t eph=[self.backend ephemeralSecondsForDialog:self.dialogIdentifier];
        rc=zfl_live_send_file_with_context(eng,dD.bytes,(uint32_t)dD.length,1,fn.bytes,(uint32_t)fn.length,
            f.fd,spool.fd,metaData.bytes,(uint32_t)metaData.length,NULL,0,
            specData.length?specData.bytes:NULL,(uint32_t)specData.length,eph);
    }
    if(rc==0){
        _activeOpId=[opId copy];
        _statuses[i]=@"Sending…";
        [self.tableView reloadData];
        return;
    }
    [self releaseActiveReservation];
    const char *st="enqueue_failed";
    _statuses[i]=@"Failed";
    zfl_live_batch_state_op(4,(uint32_t)i,(const uint8_t*)st,(uint32_t)strlen(st),outBuf,sizeof(outBuf),&bLen);
    [self.tableView reloadData];
    __weak ZFLBatchComposerController *weakSelf=self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(int64_t)(0.05*NSEC_PER_SEC)),dispatch_get_main_queue(),^{
        [weakSelf sendBatchStepAtIndex:i+1 caption:capText routeData:dD];
    });
}
- (void)batchUploadTerminal:(NSNotification*)note {
    NSDictionary *info=note.userInfo;
    NSString *oid=[info[@"op_id"] isKindOfClass:[NSString class]]?info[@"op_id"]:nil;
    if(!_sending||!_activeOpId||![_activeOpId isEqual:oid])return;
    NSUInteger idx=_currentIdx;
    _activeOpId=nil;
    [self releaseActiveReservation];
    NSString *kind=[info[@"kind"] isKindOfClass:[NSString class]]?info[@"kind"]:@"";
    uint8_t outBuf[4096];uint32_t bLen=0;
    if([kind isEqual:@"submitted"]){
        NSString *mid=[info[@"id"] isKindOfClass:[NSString class]]?info[@"id"]:@"submitted";
        NSData *mD=[mid dataUsingEncoding:NSUTF8StringEncoding];
        zfl_live_batch_state_op(3,(uint32_t)idx,mD.bytes,(uint32_t)mD.length,outBuf,sizeof(outBuf),&bLen);
        if(idx<_statuses.count)_statuses[idx]=@"Sent";
    }else if([kind isEqual:@"send_uncertain"]){
        const char *st="uncertain";
        zfl_live_batch_state_op(4,(uint32_t)idx,(const uint8_t*)st,(uint32_t)strlen(st),outBuf,sizeof(outBuf),&bLen);
        if(idx<_statuses.count)_statuses[idx]=@"Uncertain";
        _sending=NO;
        self.navigationItem.rightBarButtonItems.firstObject.enabled=YES;
        [self.tableView reloadData];
        [self showBatchNotice:@"Send outcome uncertain — stopped remaining items to avoid duplicate sends."];
        return;
    }else{
        NSString *reason=[info[@"reason"] isKindOfClass:[NSString class]]?info[@"reason"]:@"refused";
        NSData *rD=[reason dataUsingEncoding:NSUTF8StringEncoding];
        zfl_live_batch_state_op(4,(uint32_t)idx,rD.bytes,(uint32_t)rD.length,outBuf,sizeof(outBuf),&bLen);
        if(idx<_statuses.count)_statuses[idx]=@"Refused";
    }
    [self.tableView reloadData];
    NSString *capText=_caption.text?:@"";
    NSData *dD=[self.dialogIdentifier dataUsingEncoding:NSUTF8StringEncoding];
    [self sendBatchStepAtIndex:idx+1 caption:capText routeData:dD];
}
- (void)showBatchNotice:(NSString*)msg {
    if(!self.view.window||self.presentedViewController)return;
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Batch" message:msg preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
    [self presentViewController:a animated:YES completion:nil];
}
- (NSInteger)tableView:(UITableView*)tv numberOfRowsInSection:(NSInteger)s{return _urls.count;}
- (UITableViewCell*)tableView:(UITableView*)tv cellForRowAtIndexPath:(NSIndexPath*)ip {
    UITableViewCell *cell=[tv dequeueReusableCellWithIdentifier:@"bc"];
    if(!cell)cell=[[UITableViewCell alloc]initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"bc"];
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:NO];
    cell.textLabel.text=_urls[ip.row].lastPathComponent;
    cell.textLabel.textColor=p.textColor;
    cell.detailTextLabel.text=ip.row<_statuses.count?_statuses[ip.row]:@"Ready";
    cell.detailTextLabel.textColor=p.secondaryColor;
    return cell;
}
- (void)tableView:(UITableView*)tv commitEditingStyle:(UITableViewCellEditingStyle)st forRowAtIndexPath:(NSIndexPath*)ip {
    if(!_sending&&st==UITableViewCellEditingStyleDelete){[_urls removeObjectAtIndex:ip.row];[_statuses removeObjectAtIndex:ip.row];[tv reloadData];}
}
@end

@interface ZFLControlsViewController : UITableViewController
@property(nonatomic,weak) ZFLLiveBackend *backend;
@end
@implementation ZFLControlsViewController {
    NSArray *_calls;
}
- (instancetype)init{return [super initWithStyle:UITableViewStyleGrouped];}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.title=@"Engine Diagnostics";
    self.tableView.tableFooterView=[[UIView alloc]initWithFrame:CGRectZero];
    if(self.navigationController.viewControllers.firstObject==self){
        self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(close)];
    }
    _calls=[self.backend fetchCallHistory]?:@[];
    [self applyTheme];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(reloadControls) name:@"ZFLAccountControlUpdated" object:self.backend];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(onCallLink:) name:@"ZFLCallLinkEvent" object:self.backend];
}
- (void)dealloc{[[NSNotificationCenter defaultCenter] removeObserver:self];}
- (void)applyTheme {
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor=p.windowColor;
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    [[ZFLThemeManager sharedManager] applyThemeToTableView:self.tableView grouped:YES empty:NO];
    [self.tableView reloadData];
}
- (void)reloadControls{[self.tableView reloadData];}
- (void)onCallLink:(NSNotification*)note {
    NSDictionary *ev=note.userInfo;
    NSString *msg=[ev[@"url"] isKindOfClass:[NSString class]]?[NSString stringWithFormat:@"Link created & copied:\n%@",ev[@"url"]]:
        [NSString stringWithFormat:@"Token: %@ · Waiting room: %@",ev[@"token"]?:@"",[ev[@"waiting_room"] boolValue]?@"On":@"Off"];
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Call Link" message:msg preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)close{[self dismissViewControllerAnimated:YES completion:nil];}
- (NSInteger)numberOfSectionsInTableView:(UITableView*)tv{return 4;}
- (NSString*)tableView:(UITableView*)tv titleForHeaderInSection:(NSInteger)s{
    if(s==0)return @"Presence & Notifications";
    if(s==1)return @"Account, Proxy & Linked Devices";
    if(s==2)return @"Call Links";
    return @"Recent Calls";
}
- (NSInteger)tableView:(UITableView*)tv numberOfRowsInSection:(NSInteger)s {
    if(s==0)return 5;
    if(s==1)return 7;
    if(s==2)return 3;
    return _calls.count?_calls.count:1;
}
- (void)togglePref:(UISwitch*)sw {
    NSMutableDictionary *p=[[self.backend presencePreferences] mutableCopy];
    NSArray *keys=@[@"alerts",@"redacted",@"typing",@"online",@"read_receipts"];
    if(sw.tag>=0&&sw.tag<(NSInteger)keys.count)p[keys[sw.tag]]=@(sw.isOn);
    [self.backend updatePresenceAlerts:[p[@"alerts"] boolValue] redacted:[p[@"redacted"] boolValue]
        typing:[p[@"typing"] boolValue] online:[p[@"online"] boolValue] readReceipts:[p[@"read_receipts"] boolValue]];
}
- (UITableViewCell*)tableView:(UITableView*)tv cellForRowAtIndexPath:(NSIndexPath*)ip {
    UITableViewCell *cell=[[UITableViewCell alloc]initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:nil];
    ZFLThemePalette *p=[ZFLThemeManager sharedManager].currentPalette;
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:YES];
    cell.textLabel.textColor=p.textColor;
    cell.detailTextLabel.textColor=p.secondaryColor;
    if(ip.section==0){
        NSArray *titles=@[@"Local Alerts",@"Redact Notification Previews",@"Send Typing Indicators",@"Show Online Presence",@"Send Read Receipts"];
        NSArray *keys=@[@"alerts",@"redacted",@"typing",@"online",@"read_receipts"];
        cell.textLabel.text=titles[ip.row];cell.selectionStyle=UITableViewCellSelectionStyleNone;
        UISwitch *sw=[[UISwitch alloc]init];sw.tag=ip.row;
        sw.onTintColor=p.accentColor;
        sw.on=[[self.backend presencePreferences][keys[ip.row]] boolValue];
        [sw addTarget:self action:@selector(togglePref:) forControlEvents:UIControlEventValueChanged];
        cell.accessoryView=sw;
    }else if(ip.section==1){
        NSDictionary *info=[self.backend accountProfileInfo];
        NSArray *titles=@[@"Set Profile Display Name",@"Inspect Linked Device Identity",@"Configure Network Proxy",@"Evict Media Cache",@"Open Old Archive Read-Only",@"Unlink This Device",@"Wipe Local Session"];
        cell.textLabel.text=titles[ip.row];
        if(ip.row==0&&[info[@"display_name"] isKindOfClass:[NSString class]])cell.detailTextLabel.text=info[@"display_name"];
        else if(ip.row==1&&([info[@"pn"] isKindOfClass:[NSString class]]||[info[@"lid"] isKindOfClass:[NSString class]])){
            cell.detailTextLabel.text=[NSString stringWithFormat:@"PN: %@ · LID: %@",info[@"pn"]?:@"-",info[@"lid"]?:@"-"];
        }else if(ip.row==2&&[info[@"proxy_url"] isKindOfClass:[NSString class]])cell.detailTextLabel.text=info[@"proxy_url"];
        else if(ip.row==4&&self.backend.archiveReadOnly)cell.detailTextLabel.text=@"Active (read-only mode)";
        if(ip.row>=5)cell.textLabel.textColor=p.dangerColor;
    }else if(ip.section==2){
        NSArray *titles=@[@"Create Audio Call Link",@"Create Video Call Link",@"Join Call Link…"];
        cell.textLabel.text=titles[ip.row];
    }else{
        if(!_calls.count){cell.textLabel.text=@"No recent calls";cell.textLabel.textColor=p.secondaryColor;cell.selectionStyle=UITableViewCellSelectionStyleNone;}
        else{
            NSDictionary *c=_calls[ip.row];
            cell.textLabel.text=[NSString stringWithFormat:@"%@ · %@",c[@"peer"]?:@"",c[@"status"]?:@""];
            cell.detailTextLabel.text=[NSString stringWithFormat:@"%@ · %@s",c[@"direction"]?:@"",c[@"duration"]?:@0];
        }
    }
    return cell;
}
- (void)tableView:(UITableView*)tv didSelectRowAtIndexPath:(NSIndexPath*)ip {
    [tv deselectRowAtIndexPath:ip animated:YES];
    if(ip.section==2){
        if(ip.row==0||ip.row==1){
            [self.backend callLinkOp:1 link:nil video:(ip.row==1) presenter:self];
        }else{
            UIAlertController *in=[UIAlertController alertControllerWithTitle:@"Join Call Link" message:@"Paste WhatsApp call link URL or token" preferredStyle:UIAlertControllerStyleAlert];
            [in addTextFieldWithConfigurationHandler:^(UITextField *t){t.placeholder=@"https://call.whatsapp.com/video/...";}];
            [in addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
            [in addAction:[UIAlertAction actionWithTitle:@"Preview Info" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
                [self.backend callLinkOp:2 link:in.textFields.firstObject.text video:NO presenter:self];
            }]];
            [in addAction:[UIAlertAction actionWithTitle:@"Audio Join" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
                [self.backend callLinkOp:3 link:in.textFields.firstObject.text video:NO presenter:self];
            }]];
            [in addAction:[UIAlertAction actionWithTitle:@"Video Join" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
                [self.backend callLinkOp:3 link:in.textFields.firstObject.text video:YES presenter:self];
            }]];
            [self presentViewController:in animated:YES completion:nil];
        }
        return;
    }
    if(ip.section!=1)return;
    if(ip.row==0||ip.row==2){
        uint32_t op=ip.row==0?1:3;
        UIAlertController *in=[UIAlertController alertControllerWithTitle:ip.row==0?@"Profile Name":@"Proxy URL (https:// or socks5://)" message:nil preferredStyle:UIAlertControllerStyleAlert];
        [in addTextFieldWithConfigurationHandler:nil];
        [in addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
        [in addAction:[UIAlertAction actionWithTitle:@"Save" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
            [self.backend performAccountControl:op text:in.textFields.firstObject.text deviceId:0 confirmed:YES];
        }]];
        [self presentViewController:in animated:YES completion:nil];
    }else if(ip.row==1){
        [self.backend performAccountControl:2 text:@"" deviceId:0 confirmed:YES];
    }else if(ip.row==3){
        [self.backend memoryWarning:nil];
        UIAlertController *ok=[UIAlertController alertControllerWithTitle:@"Cache Evicted" message:@"Bounded media cache cleared." preferredStyle:UIAlertControllerStyleAlert];
        [ok addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
        [self presentViewController:ok animated:YES completion:nil];
    }else if(ip.row==4){
        NSString *acct=[self.backend archiveAccountKey];
        if(acct.length&&![acct isEqual:@"default-account"]){
            [self.backend openPersonalArchiveReadOnly:acct];
            [self reloadControls];
        }else{
            UIAlertController *in=[UIAlertController alertControllerWithTitle:@"Open Old Archive Read-Only" message:@"Enter owner account JID (e.g. 15550000001@s.whatsapp.net)" preferredStyle:UIAlertControllerStyleAlert];
            [in addTextFieldWithConfigurationHandler:^(UITextField *t){t.placeholder=@"15550000001@s.whatsapp.net";}];
            [in addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
            [in addAction:[UIAlertAction actionWithTitle:@"Open Read-Only" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){
                [self.backend openPersonalArchiveReadOnly:in.textFields.firstObject.text];
                [self reloadControls];
            }]];
            [self presentViewController:in animated:YES completion:nil];
        }
    }else if(ip.row==5||ip.row==6){
        uint32_t op=ip.row==5?4:5;
        UIAlertController *cf=[UIAlertController alertControllerWithTitle:ip.row==5?@"Unlink Device?":@"Wipe Local Data?"
            message:@"This action requires explicit confirmation and cannot be undone." preferredStyle:UIAlertControllerStyleAlert];
        [cf addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
        [cf addAction:[UIAlertAction actionWithTitle:@"Confirm" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *a){
            [self.backend performAccountControl:op text:@"" deviceId:1 confirmed:YES];
        }]];
        [self presentViewController:cf animated:YES completion:nil];
    }
}
@end

static void * const kZFLVoipVideoQKey=(void*)&kZFLVoipVideoQKey;
static void * const kZFLVoipDecodeQKey=(void*)&kZFLVoipDecodeQKey;

@class ZFLCallViewController;
@interface ZFLVoipMediaBridge : NSObject {
@public
    int32_t _alive;
    int32_t _muted;
    int32_t _hasRxAudio;
    int32_t _plcStreak;
    int32_t _usePCMOnly;
    BOOL _forceKeyframe;
    BOOL _renderScheduled;
    uint32_t _latestRemoteOri;
    uint64_t _boundGen;
    uint64_t _lastAudioStreamKey;
    zfl_live *_engine;
    void *_opusEnc;
    VTCompressionSessionRef _vtEnc;
    uint8_t *_videoInBuf;
    uint8_t *_avccBuf;
    ZFLVoipDecoderPool _decoderPool;
    ZFLVoipAudioDecoderPool _audioPool;
    CGImageRef _latestCGImage;
    NSTimeInterval _lastPLIAt;
}
@property(nonatomic,weak) ZFLLiveBackend *backend;
@property(nonatomic,weak) ZFLCallViewController *ownerVC;
@property(nonatomic,strong) dispatch_queue_t videoQ;
@property(nonatomic,strong) dispatch_queue_t decodeQ;
@property(nonatomic,copy) NSString *callId;
@end

static void ZFLVoipDisposeSlot(ZFLVoipDecoderSlot *slot,void *ctx){
    (void)ctx;
    if(!slot)return;
    if(slot->vt_dec){
        VTDecompressionSessionRef dec=(VTDecompressionSessionRef)slot->vt_dec;
        VTDecompressionSessionWaitForAsynchronousFrames(dec);
        VTDecompressionSessionInvalidate(dec);
        CFRelease(dec);
        slot->vt_dec=NULL;
    }
    if(slot->fmt_desc){
        CFRelease((CFTypeRef)slot->fmt_desc);
        slot->fmt_desc=NULL;
    }
}

static void ZFLVoipDisposeAudioSlot(ZFLVoipAudioDecoderSlot *slot,void *ctx){
    (void)ctx;
    if(!slot)return;
    if(slot->opus_dec){
        zfl_voip_opus_destroy(NULL,slot->opus_dec);
        slot->opus_dec=NULL;
    }
}

@interface ZFLCallViewController () <AVCaptureVideoDataOutputSampleBufferDelegate>
- (void)requestPeerKeyframeThrottledOnMain:(BOOL)immediate;
- (void)presentRemoteImage:(CGImageRef)img orientation:(uint32_t)rot;
@end

@implementation ZFLVoipMediaBridge
- (void)dealloc {
    zfl_voip_decoder_pool_reset(&_decoderPool,ZFLVoipDisposeSlot,NULL);
    zfl_voip_audio_pool_reset(&_audioPool,ZFLVoipDisposeAudioSlot,NULL);
    if(_opusEnc){zfl_voip_opus_destroy(_opusEnc,NULL);_opusEnc=NULL;}
    if(_vtEnc){VTCompressionSessionInvalidate(_vtEnc);CFRelease(_vtEnc);_vtEnc=NULL;}
    if(_videoInBuf){free(_videoInBuf);_videoInBuf=NULL;}
    if(_avccBuf){free(_avccBuf);_avccBuf=NULL;}
    if(_latestCGImage){CGImageRelease(_latestCGImage);_latestCGImage=NULL;}
}
@end

static void ZFLVoipInCB(void *ctx,AudioQueueRef aq,AudioQueueBufferRef buf,const AudioTimeStamp *t,UInt32 numPkt,const AudioStreamPacketDescription *pd){
    (void)t;(void)numPkt;(void)pd;
    ZFLVoipMediaBridge *b=(__bridge ZFLVoipMediaBridge*)ctx;
    if(!b||__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0)return;
    zfl_live *eng=__atomic_load_n(&b->_engine,__ATOMIC_ACQUIRE);
    if(eng&&buf->mAudioDataByteSize==960*sizeof(int16_t)){
        int16_t zeros[960];
        const int16_t *pcm=(const int16_t*)buf->mAudioData;
        if(__atomic_load_n(&b->_muted,__ATOMIC_ACQUIRE)!=0){
            memset(zeros,0,sizeof(zeros));
            pcm=zeros;
        }
        uint8_t pkt[1500];
        void *enc=b->_opusEnc;
        int32_t forcePCM=__atomic_load_n(&b->_usePCMOnly,__ATOMIC_ACQUIRE);
        int32_t encLen=(!forcePCM&&enc)?zfl_voip_opus_encode(enc,pcm,960,pkt,sizeof(pkt)):-1;
        if(encLen>0){
            zfl_live_voip_push_opus(eng,pkt,(uint32_t)encLen);
        }else{
            zfl_live_voip_push_pcm(eng,pcm,960);
        }
    }
    if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)!=0){
        AudioQueueEnqueueBuffer(aq,buf,0,NULL);
    }
}
static void ZFLVoipOutCB(void *ctx,AudioQueueRef aq,AudioQueueBufferRef buf){
    ZFLVoipMediaBridge *b=(__bridge ZFLVoipMediaBridge*)ctx;
    UInt32 capSamples=buf?(buf->mAudioDataBytesCapacity/(UInt32)sizeof(int16_t)):960u;
    if(capSamples>ZFL_OPUS_MAX_FRAME_SAMPLES)capSamples=ZFL_OPUS_MAX_FRAME_SAMPLES;
    if(!b||__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0){
        if(buf&&buf->mAudioData){
            UInt32 silentBytes=MIN((UInt32)(960*sizeof(int16_t)),buf->mAudioDataBytesCapacity);
            memset(buf->mAudioData,0,silentBytes);
            buf->mAudioDataByteSize=silentBytes;
        }
        return;
    }
    zfl_live *eng=__atomic_load_n(&b->_engine,__ATOMIC_ACQUIRE);
    uint8_t pkt[2048];uint32_t got=0;uint64_t streamKey=0;
    BOOL decoded=NO;
    if(eng&&zfl_live_voip_pull_opus_ex(eng,pkt,sizeof(pkt),&got,&streamKey)==0&&got>0){
        uint64_t sk=streamKey?streamKey:1u;
        uint64_t gen=0;
        @synchronized(b){gen=b->_boundGen;}
        ZFLVoipAudioDecoderSlot *aslot=zfl_voip_audio_pool_select(&b->_audioPool,gen?:1u,sk,ZFLVoipDisposeAudioSlot,NULL);
        if(aslot&&!aslot->opus_dec)aslot->opus_dec=zfl_voip_opus_decoder_create(16000,1);
        if(aslot&&aslot->opus_dec&&capSamples>0){
            int32_t samp=zfl_voip_opus_decode(aslot->opus_dec,pkt,(int32_t)got,(int16_t*)buf->mAudioData,(int)capSamples);
            if(samp>0&&(UInt32)samp<=capSamples){
                buf->mAudioDataByteSize=(UInt32)samp*sizeof(int16_t);
                b->_lastAudioStreamKey=sk;
                decoded=YES;
            }
        }
    }else if(eng&&capSamples>0&&zfl_live_voip_pull_pcm(eng,(int16_t*)buf->mAudioData,capSamples,&got)==0&&got>0){
        UInt32 nSamp=MIN(got,capSamples);
        buf->mAudioDataByteSize=nSamp*sizeof(int16_t);
        decoded=YES;
    }
    if(decoded){
        b->_hasRxAudio=1;
        b->_plcStreak=0;
    }else{
        int32_t plcSamples=-1;
        if(b->_hasRxAudio&&b->_plcStreak<5&&b->_lastAudioStreamKey!=0&&capSamples>0){
            void *plcDec=NULL;
            for(size_t i=0;i<ZFL_VOIP_MAX_AUDIO_STREAMS;i++){
                if(b->_audioPool.slots[i].in_use&&b->_audioPool.slots[i].stream_key==b->_lastAudioStreamKey){
                    plcDec=b->_audioPool.slots[i].opus_dec;
                    break;
                }
            }
            if(plcDec){
                plcSamples=zfl_voip_opus_decode(plcDec,NULL,0,(int16_t*)buf->mAudioData,(int)capSamples);
                b->_plcStreak+=1;
            }
        }
        if(plcSamples>0&&(UInt32)plcSamples<=capSamples){
            buf->mAudioDataByteSize=(UInt32)plcSamples*sizeof(int16_t);
        }else{
            UInt32 silentBytes=MIN((UInt32)(960*sizeof(int16_t)),buf->mAudioDataBytesCapacity);
            memset(buf->mAudioData,0,silentBytes);
            buf->mAudioDataByteSize=silentBytes;
        }
    }
    if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)!=0){
        AudioQueueEnqueueBuffer(aq,buf,0,NULL);
    }
}
static void ZFLVoipVTEncodeCB(void *outputCallbackRefCon,void *sourceFrameRefCon,OSStatus status,VTEncodeInfoFlags infoFlags,CMSampleBufferRef sampleBuffer){
    (void)sourceFrameRefCon;(void)infoFlags;
    if(status!=noErr||!sampleBuffer)return;
    ZFLVoipMediaBridge *b=(__bridge ZFLVoipMediaBridge*)outputCallbackRefCon;
    if(!b||__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0)return;
    zfl_live *eng=__atomic_load_n(&b->_engine,__ATOMIC_ACQUIRE);
    if(!eng)return;
    CMBlockBufferRef block=CMSampleBufferGetDataBuffer(sampleBuffer);
    if(!block)return;
    size_t atOffset=0,total=0;char *ptr=NULL;
    if(CMBlockBufferGetDataPointer(block,0,&atOffset,&total,&ptr)!=kCMBlockBufferNoErr||!ptr||total<4||total>500*1024)return;
    const uint8_t *srcBytes=(const uint8_t*)ptr;
    NSMutableData *contigBuf=nil;
    if(atOffset<total){
        contigBuf=[NSMutableData dataWithLength:total];
        if(!contigBuf||CMBlockBufferCopyDataBytes(block,0,total,contigBuf.mutableBytes)!=kCMBlockBufferNoErr)return;
        srcBytes=(const uint8_t*)contigBuf.bytes;
    }
    BOOL isKey=YES;
    CFArrayRef atts=CMSampleBufferGetSampleAttachmentsArray(sampleBuffer,false);
    if(atts&&CFArrayGetCount(atts)>0){
        CFDictionaryRef att=(CFDictionaryRef)CFArrayGetValueAtIndex(atts,0);
        if(att&&CFDictionaryContainsKey(att,kCMSampleAttachmentKey_NotSync))isKey=NO;
    }
    const uint8_t *sps=NULL,*pps=NULL;
    size_t spsLen=0,ppsLen=0;
    CMFormatDescriptionRef fmt=CMSampleBufferGetFormatDescription(sampleBuffer);
    if(isKey&&fmt){
        CMVideoFormatDescriptionGetH264ParameterSetAtIndex(fmt,0,&sps,&spsLen,NULL,NULL);
        CMVideoFormatDescriptionGetH264ParameterSetAtIndex(fmt,1,&pps,&ppsLen,NULL,NULL);
    }
    size_t outCap=total+spsLen+ppsLen+64;
    if(outCap>512*1024)return;
    NSMutableData *annexB=[NSMutableData dataWithLength:outCap];
    size_t outLen=0;
    if(zfl_avcc_to_annexb(isKey?sps:NULL,isKey?spsLen:0,isKey?pps:NULL,isKey?ppsLen:0,
        srcBytes,total,annexB.mutableBytes,outCap,&outLen)&&outLen>=4&&outLen<=512*1024){
        CMTime pts=CMSampleBufferGetPresentationTimeStamp(sampleBuffer);
        CMTime scaled=CMTimeConvertScale(pts,90000,kCMTimeRoundingMethod_Default);
        uint32_t ts90k=CMTIME_IS_VALID(scaled)?(uint32_t)(scaled.value&0xFFFFFFFFu):0;
        uint64_t g=0;
        @synchronized(b){g=b->_boundGen;}
        if(g==0){
            ZFLLiveBackend *be=b.backend;
            g=be?[be currentCallGeneration]:0;
        }
        int32_t prc=(g>0)
            ? zfl_live_voip_push_video_ex(eng,(const uint8_t*)annexB.bytes,(uint32_t)outLen,ts90k,g)
            : zfl_live_voip_push_video(eng,(const uint8_t*)annexB.bytes,(uint32_t)outLen);
        if(prc!=0)b->_forceKeyframe=YES;
    }
}
static void ZFLVoipRenderPixelBuffer(ZFLVoipMediaBridge *b,CVImageBufferRef imageBuffer,uint32_t ori,uint64_t frameGen,uint64_t slotEpoch,OSStatus status){
    if(!b||__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0)return;
    if(status!=noErr||!imageBuffer){
        dispatch_queue_t dq=b.decodeQ;
        if(dq){
            dispatch_async(dq,^{
                if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0)return;
                ZFLVoipDecoderSlot *slot=(frameGen>0&&slotEpoch>0)
                    ? zfl_voip_decoder_pool_lookup_epoch(&b->_decoderPool,frameGen,slotEpoch)
                    : NULL;
                if(slot){
                    ZFLVoipDisposeSlot(slot,NULL);
                    slot->waiting_for_idr=true;
                }
                NSTimeInterval now=[NSProcessInfo processInfo].systemUptime;
                if(now-b->_lastPLIAt>=0.5){
                    b->_lastPLIAt=now;
                    dispatch_async(dispatch_get_main_queue(),^{
                        ZFLCallViewController *vc=b.ownerVC;
                        if(vc)[vc requestPeerKeyframeThrottledOnMain:YES];
                    });
                }
            });
        }
        return;
    }
    if(CVPixelBufferLockBaseAddress(imageBuffer,kCVPixelBufferLock_ReadOnly)!=kCVReturnSuccess)return;
    size_t w=CVPixelBufferGetWidth(imageBuffer),h=CVPixelBufferGetHeight(imageBuffer),bpr=CVPixelBufferGetBytesPerRow(imageBuffer);
    void *base=CVPixelBufferGetBaseAddress(imageBuffer);
    CGImageRef cgImg=NULL;
    if(base&&w>0&&h>0&&bpr>=w*4){
        CGColorSpaceRef cs=CGColorSpaceCreateDeviceRGB();
        if(cs){
            CGContextRef ctx=CGBitmapContextCreate(base,w,h,8,bpr,cs,kCGBitmapByteOrder32Little|kCGImageAlphaPremultipliedFirst);
            if(ctx){cgImg=CGBitmapContextCreateImage(ctx);CGContextRelease(ctx);}
            CGColorSpaceRelease(cs);
        }
    }
    CVPixelBufferUnlockBaseAddress(imageBuffer,kCVPixelBufferLock_ReadOnly);
    if(!cgImg)return;
    BOOL schedule=NO;
    @synchronized(b){
        if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0){
            CGImageRelease(cgImg);
            return;
        }
        if(b->_latestCGImage)CGImageRelease(b->_latestCGImage);
        b->_latestCGImage=cgImg;
        b->_latestRemoteOri=ori&3u;
        schedule=!b->_renderScheduled;
        if(schedule)b->_renderScheduled=YES;
    }
    if(schedule){
        dispatch_async(dispatch_get_main_queue(),^{
            ZFLCallViewController *vc=b.ownerVC;
            CGImageRef img=NULL;uint32_t rot=0;
            @synchronized(b){
                img=b->_latestCGImage;b->_latestCGImage=NULL;
                rot=b->_latestRemoteOri;b->_renderScheduled=NO;
            }
            if(!img)return;
            if(!vc||__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0){
                CGImageRelease(img);
                return;
            }
            [vc presentRemoteImage:img orientation:rot];
            CGImageRelease(img);
        });
    }
}
static void ZFLVoipVTDecodeCB(void *decompressionOutputRefCon,void *sourceFrameRefCon,OSStatus status,VTDecodeInfoFlags infoFlags,CVImageBufferRef imageBuffer,CMTime pts,CMTime dur){
    (void)infoFlags;(void)pts;(void)dur;
    ZFLVoipMediaBridge *b=(__bridge ZFLVoipMediaBridge*)decompressionOutputRefCon;
    ZFLVoipDecodeFrameTag *ftag=(ZFLVoipDecodeFrameTag*)sourceFrameRefCon;
    uint64_t frameGen=ftag?ftag->generation:0;
    uint64_t slotEpoch=ftag?ftag->slot_epoch:0;
    uint32_t ori=ftag?(uint32_t)(ftag->orientation&3u):0;
    if(ftag)free(ftag);
    ZFLVoipRenderPixelBuffer(b,imageBuffer,ori,frameGen,slotEpoch,status);
}

@implementation ZFLCallViewController {
    UIImageView *_remoteVideoView;
    UILabel *_titleLbl,*_stateLbl;
    UIButton *_acceptBtn,*_declineBtn,*_muteBtn,*_videoBtn,*_flipBtn,*_speakerBtn,*_hangupBtn;
    NSTimer *_pollTimer;
    NSString *_activeDetailNote;
    BOOL _muted,_video,_audioStarted,_cleaned,_speakerOn,_audioPaused,_sawNonIdleState;
    AudioQueueRef _inQ,_outQ;
    AVCaptureSession *_camSession;
    AVCaptureDevicePosition _camPosition;
    AVCaptureVideoPreviewLayer *_previewLayer;
    dispatch_queue_t _videoQ,_decodeQ;
    dispatch_source_t _decodeTimer;
    ZFLVoipMediaBridge *_bridge;
    uint8_t _sentOrientation;
}
- (void)presentRemoteImage:(CGImageRef)img orientation:(uint32_t)rot {
    if(_cleaned||!img)return;
    _remoteVideoView.image=[UIImage imageWithCGImage:img];
    _remoteVideoView.transform=CGAffineTransformMakeRotation((CGFloat)(rot*(M_PI/2.0)));
}
- (void)requestPeerKeyframeThrottledOnMain:(BOOL)immediate {
    if(!_cleaned)[self.backend callAction:8 callId:self.callId flag:immediate];
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor=[UIColor colorWithRed:0.06 green:0.12 blue:0.11 alpha:1];
    self.title=self.isVideoCall?@"Video Call":@"Voice Call";
    _camPosition=AVCaptureDevicePositionFront;
    _speakerOn=self.isVideoCall;
    _videoQ=dispatch_queue_create("com.lmhdez.zapfast-legacy.voip.video",DISPATCH_QUEUE_SERIAL);
    _decodeQ=dispatch_queue_create("com.lmhdez.zapfast-legacy.voip.decode",DISPATCH_QUEUE_SERIAL);
    dispatch_queue_set_specific(_videoQ,kZFLVoipVideoQKey,(void*)1,NULL);
    dispatch_queue_set_specific(_decodeQ,kZFLVoipDecodeQKey,(void*)1,NULL);
    _bridge=[[ZFLVoipMediaBridge alloc]init];
    _bridge.backend=self.backend;
    _bridge.ownerVC=self;
    _bridge.videoQ=_videoQ;
    _bridge.decodeQ=_decodeQ;
    _bridge.callId=self.callId;
    __atomic_store_n(&_bridge->_engine,[self.backend liveEngine],__ATOMIC_RELEASE);
    _bridge->_boundGen=[self.backend currentCallGeneration];
    __atomic_store_n(&_bridge->_alive,1,__ATOMIC_RELEASE);
    _remoteVideoView=[[UIImageView alloc]initWithFrame:self.view.bounds];
    _remoteVideoView.autoresizingMask=UIViewAutoresizingFlexibleWidth|UIViewAutoresizingFlexibleHeight;
    _remoteVideoView.contentMode=UIViewContentModeScaleAspectFit;
    _remoteVideoView.backgroundColor=[UIColor clearColor];
    _remoteVideoView.clipsToBounds=YES;
    [self.view addSubview:_remoteVideoView];
    _titleLbl=[[UILabel alloc]initWithFrame:CGRectMake(20,90,self.view.bounds.size.width-40,40)];
    _titleLbl.textColor=[UIColor whiteColor];_titleLbl.font=[UIFont boldSystemFontOfSize:24];
    _titleLbl.textAlignment=NSTextAlignmentCenter;_titleLbl.text=self.peerDisplay;
    _titleLbl.autoresizingMask=UIViewAutoresizingFlexibleWidth;[self.view addSubview:_titleLbl];
    _stateLbl=[[UILabel alloc]initWithFrame:CGRectMake(20,140,self.view.bounds.size.width-40,30)];
    _stateLbl.textColor=[UIColor lightGrayColor];_stateLbl.font=[UIFont systemFontOfSize:16];
    _stateLbl.textAlignment=NSTextAlignmentCenter;
    _stateLbl.text=self.isIncoming?@"Incoming call…":@"Dialing…";
    _stateLbl.autoresizingMask=UIViewAutoresizingFlexibleWidth;[self.view addSubview:_stateLbl];
    _acceptBtn=[self btn:@"Accept" color:[UIColor colorWithRed:0.15 green:0.70 blue:0.35 alpha:1] sel:@selector(acceptCall)];
    _declineBtn=[self btn:@"Decline" color:[UIColor colorWithRed:0.85 green:0.20 blue:0.20 alpha:1] sel:@selector(declineCall)];
    _muteBtn=[self btn:@"Mute" color:[UIColor darkGrayColor] sel:@selector(toggleMute)];
    _videoBtn=[self btn:@"Video" color:[UIColor darkGrayColor] sel:@selector(toggleVideo)];
    _flipBtn=[self btn:@"Flip" color:[UIColor colorWithWhite:0.28 alpha:1] sel:@selector(switchCamera)];
    _speakerBtn=[self btn:_speakerOn?@"Speaker On":@"Speaker" color:_speakerOn?[UIColor colorWithRed:0.12 green:0.50 blue:0.45 alpha:1]:[UIColor darkGrayColor] sel:@selector(toggleSpeaker)];
    _hangupBtn=[self btn:@"End Call" color:[UIColor colorWithRed:0.85 green:0.20 blue:0.20 alpha:1] sel:@selector(hangup)];
    _video=self.isVideoCall;
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(voipNote:) name:@"ZFLVoipStateChanged" object:self.backend];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(keyframeNeeded:) name:@"ZFLVoipKeyframeNeeded" object:self.backend];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(audioInterrupted:) name:AVAudioSessionInterruptionNotification object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(audioRouteChanged:) name:AVAudioSessionRouteChangeNotification object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(orientationChanged:) name:UIDeviceOrientationDidChangeNotification object:nil];
    [[UIDevice currentDevice] beginGeneratingDeviceOrientationNotifications];
    _pollTimer=[NSTimer scheduledTimerWithTimeInterval:0.35 target:self selector:@selector(refreshState) userInfo:nil repeats:YES];
    [self refreshState];
}
- (UIButton*)btn:(NSString*)t color:(UIColor*)c sel:(SEL)s {
    UIButton *b=[UIButton buttonWithType:UIButtonTypeCustom];[b setTitle:t forState:UIControlStateNormal];
    b.backgroundColor=c;b.layer.cornerRadius=20;b.titleLabel.font=[UIFont systemFontOfSize:14 weight:UIFontWeightSemibold];
    [b setTitleColor:[UIColor whiteColor] forState:UIControlStateNormal];
    [b addTarget:self action:s forControlEvents:UIControlEventTouchUpInside];[self.view addSubview:b];return b;
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGFloat w=self.view.bounds.size.width,h=self.view.bounds.size.height;
    _remoteVideoView.frame=self.view.bounds;
    if(_previewLayer)_previewLayer.frame=CGRectMake(w-120,185,100,136);
    _acceptBtn.frame=CGRectMake(24,h-140,(w-64)/2,42);
    _declineBtn.frame=CGRectMake(40+(w-64)/2,h-140,(w-64)/2,42);
    CGFloat cw=(w-68)/4;
    _muteBtn.frame=CGRectMake(16,h-136,cw,40);
    _videoBtn.frame=CGRectMake(28+cw,h-136,cw,40);
    _flipBtn.frame=CGRectMake(40+cw*2,h-136,cw,40);
    _speakerBtn.frame=CGRectMake(52+cw*3,h-136,cw,40);
    _hangupBtn.frame=CGRectMake(24,h-80,w-48,44);
}
- (AVCaptureDevice*)cameraDeviceForPosition:(AVCaptureDevicePosition)pos {
    for(AVCaptureDevice *d in [AVCaptureDevice devicesWithMediaType:AVMediaTypeVideo]){
        if(d.position==pos)return d;
    }
    return [AVCaptureDevice defaultDeviceWithMediaType:AVMediaTypeVideo];
}
- (uint8_t)currentOrientationQuarterTurns {
    UIInterfaceOrientation io=[UIApplication sharedApplication].statusBarOrientation;
    if(io==UIInterfaceOrientationLandscapeLeft)return 3;
    if(io==UIInterfaceOrientationLandscapeRight)return 1;
    if(io==UIInterfaceOrientationPortraitUpsideDown)return 2;
    return 0;
}
- (void)orientationChanged:(NSNotification*)note {
    (void)note;
    uint8_t q=[self currentOrientationQuarterTurns];
    if(q!=_sentOrientation){
        _sentOrientation=q;
        [self.backend callAction:9 callId:[NSString stringWithFormat:@"%u",(unsigned)q] flag:NO];
    }
    if(_camSession){
        for(AVCaptureOutput *o in _camSession.outputs){
            for(AVCaptureConnection *c in o.connections){
                if(c.isVideoOrientationSupported){
                    UIInterfaceOrientation io=[UIApplication sharedApplication].statusBarOrientation;
                    if(io==UIInterfaceOrientationLandscapeLeft)c.videoOrientation=AVCaptureVideoOrientationLandscapeLeft;
                    else if(io==UIInterfaceOrientationLandscapeRight)c.videoOrientation=AVCaptureVideoOrientationLandscapeRight;
                    else if(io==UIInterfaceOrientationPortraitUpsideDown)c.videoOrientation=AVCaptureVideoOrientationPortraitUpsideDown;
                    else c.videoOrientation=AVCaptureVideoOrientationPortrait;
                }
            }
        }
    }
}
- (void)keyframeNeeded:(NSNotification*)note {
    (void)note;
    ZFLVoipMediaBridge *b=_bridge;
    if(!b||!_videoQ)return;
    dispatch_async(_videoQ,^{if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)!=0)b->_forceKeyframe=YES;});
}
- (void)requestPeerKeyframeOnDecodeQ:(ZFLVoipMediaBridge*)b immediate:(BOOL)immediate {
    NSTimeInterval now=[NSProcessInfo processInfo].systemUptime;
    if(!immediate&&now-b->_lastPLIAt<1.5)return;
    if(immediate&&now-b->_lastPLIAt<0.5)return;
    b->_lastPLIAt=now;
    dispatch_async(dispatch_get_main_queue(),^{
        ZFLCallViewController *vc=b.ownerVC;
        if(vc&&!vc->_cleaned)[vc requestPeerKeyframeThrottledOnMain:immediate];
    });
}
- (void)drainRemoteVideoOnDecodeQWithBridge:(ZFLVoipMediaBridge*)b {
    if(!b||__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0)return;
    zfl_live *eng=__atomic_load_n(&b->_engine,__ATOMIC_ACQUIRE);
    if(!eng||!b->_videoInBuf||!b->_avccBuf)return;
    uint64_t expectedGen=0;
    @synchronized(b){expectedGen=b->_boundGen;}
    for(int n=0;n<6;n++){
        if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0)break;
        uint32_t vlen=0,vflags=0,ts90k=0,pid=0;uint64_t gen=0,streamKey=0;
        int32_t rc=zfl_live_voip_pull_video_v2(eng,b->_videoInBuf,512*1024,&vlen,&vflags,&ts90k,&gen,&pid,&streamKey);
        if(rc==2){
            for(size_t si=0;si<ZFL_VOIP_MAX_DECODER_STREAMS;si++){
                if(b->_decoderPool.slots[si].in_use)b->_decoderPool.slots[si].waiting_for_idr=true;
            }
            [self requestPeerKeyframeOnDecodeQ:b immediate:YES];
            break;
        }
        if(rc!=0)break;
        if(vlen<4||vlen>512*1024)continue;
        if(expectedGen>0&&gen>0&&gen!=expectedGen)continue;
        uint64_t poolGen=(gen>0)?gen:(expectedGen>0?expectedGen:1);
        uint64_t sKey=streamKey?streamKey:((uint64_t)pid+1u);
        ZFLVoipDecoderSlot *slot=zfl_voip_decoder_pool_select_key(&b->_decoderPool,poolGen,sKey,pid,ZFLVoipDisposeSlot,NULL);
        if(!slot)continue;
        uint8_t sps[256],pps[256];size_t avccLen=0,spsLen=0,ppsLen=0;uint32_t hflags=0;
        if(!zfl_h264_annexb_to_avcc(b->_videoInBuf,(size_t)vlen,b->_avccBuf,512*1024,&avccLen,sps,sizeof(sps),&spsLen,pps,sizeof(pps),&ppsLen,&hflags)){
            slot->waiting_for_idr=true;[self requestPeerKeyframeOnDecodeQ:b immediate:YES];continue;
        }
        if((hflags&4u)&&(hflags&8u)&&spsLen>0&&ppsLen>0){
            bool changed=false;
            if(zfl_voip_decoder_slot_update_params(slot,sps,spsLen,pps,ppsLen,&changed)&&(changed||!slot->fmt_desc||!slot->vt_dec)){
                ZFLVoipDisposeSlot(slot,NULL);
                slot->waiting_for_idr=true;
                const uint8_t *ptrs[2]={slot->sps,slot->pps};
                const size_t sizes[2]={slot->sps_len,slot->pps_len};
                CMVideoFormatDescriptionRef fmd=NULL;
                if(CMVideoFormatDescriptionCreateFromH264ParameterSets(kCFAllocatorDefault,2,ptrs,sizes,4,&fmd)==noErr&&fmd){
                    VTDecompressionOutputCallbackRecord cbRec={ZFLVoipVTDecodeCB,(__bridge void*)b};
                    NSDictionary *attrs=@{(__bridge NSString*)kCVPixelBufferPixelFormatTypeKey:@(kCVPixelFormatType_32BGRA)};
                    VTDecompressionSessionRef dec=NULL;
                    if(VTDecompressionSessionCreate(kCFAllocatorDefault,fmd,NULL,(__bridge CFDictionaryRef)attrs,&cbRec,&dec)==noErr&&dec){
                        slot->fmt_desc=(void*)fmd;
                        slot->vt_dec=(void*)dec;
                    }else{
                        if(dec){VTDecompressionSessionInvalidate(dec);CFRelease(dec);}
                        CFRelease(fmd);
                    }
                }
            }
        }
        if(!slot->vt_dec||!slot->fmt_desc){slot->waiting_for_idr=true;[self requestPeerKeyframeOnDecodeQ:b immediate:YES];continue;}
        if(slot->waiting_for_idr){
            if(!(hflags&1u)){[self requestPeerKeyframeOnDecodeQ:b immediate:NO];continue;}
            slot->waiting_for_idr=false;
        }
        if(avccLen>=4){
            CMBlockBufferRef bb=NULL;
            if(CMBlockBufferCreateWithMemoryBlock(kCFAllocatorDefault,NULL,avccLen,kCFAllocatorDefault,NULL,0,avccLen,kCMBlockBufferAssureMemoryNowFlag,&bb)==noErr&&bb){
                if(CMBlockBufferReplaceDataBytes(b->_avccBuf,bb,0,avccLen)==kCMBlockBufferNoErr){
                    CMSampleTimingInfo timing={.duration=CMTimeMake(6000,90000),.presentationTimeStamp=CMTimeMake((int64_t)ts90k,90000),.decodeTimeStamp=kCMTimeInvalid};
                    CMSampleBufferRef sb=NULL;
                    if(CMSampleBufferCreateReady(kCFAllocatorDefault,bb,(CMVideoFormatDescriptionRef)slot->fmt_desc,1,1,&timing,1,&avccLen,&sb)==noErr&&sb){
                        ZFLVoipDecodeFrameTag *ftag=(ZFLVoipDecodeFrameTag*)malloc(sizeof(ZFLVoipDecodeFrameTag));
                        if(ftag){
                            ftag->generation=poolGen;
                            ftag->slot_epoch=slot->slot_epoch;
                            ftag->orientation=(uint8_t)((vflags>>1)&3u);
                            OSStatus ds=VTDecompressionSessionDecodeFrame((VTDecompressionSessionRef)slot->vt_dec,sb,0,(void*)ftag,NULL);
                            if(ds!=noErr){
                                free(ftag);
                                ZFLVoipDisposeSlot(slot,NULL);
                                slot->waiting_for_idr=true;[self requestPeerKeyframeOnDecodeQ:b immediate:YES];
                            }
                        }
                        CFRelease(sb);
                    }
                }
                CFRelease(bb);
            }
        }
    }
}
- (void)startVideoCaptureIfNeeded {
    if(!_video||_camSession||_cleaned||!_bridge)return;
    if([AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeVideo]!=AVAuthorizationStatusAuthorized)return;
    AVCaptureDevice *cam=[self cameraDeviceForPosition:_camPosition];
    NSError *inpErr=nil;
    AVCaptureDeviceInput *inp=cam?[AVCaptureDeviceInput deviceInputWithDevice:cam error:&inpErr]:nil;
    if(!inp||inpErr)return;
    ZFLVoipMediaBridge *b=_bridge;
    dispatch_async(_videoQ,^{
        if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0||b->_vtEnc)return;
        VTCompressionSessionRef enc=NULL;
        OSStatus cs=VTCompressionSessionCreate(NULL,352,288,kCMVideoCodecType_H264,NULL,NULL,NULL,ZFLVoipVTEncodeCB,(__bridge void*)b,&enc);
        if(cs==noErr&&enc){
            NSDictionary *vr=[ZFLCoreBridge videoRateStep:@{@"call_id":(b.callId?:@"call-0"),@"event":@"reset",@"elapsed_ms":@0}];
            NSNumber *initBr=[vr[@"encoder_bitrate"] isKindOfClass:[NSNumber class]]?vr[@"encoder_bitrate"]:@350000;
            VTSessionSetProperty(enc,kVTCompressionPropertyKey_RealTime,kCFBooleanTrue);
            VTSessionSetProperty(enc,kVTCompressionPropertyKey_ProfileLevel,kVTProfileLevel_H264_Baseline_3_1);
            VTSessionSetProperty(enc,kVTCompressionPropertyKey_AllowFrameReordering,kCFBooleanFalse);
            VTSessionSetProperty(enc,kVTCompressionPropertyKey_MaxKeyFrameInterval,(__bridge CFTypeRef)@30);
            VTSessionSetProperty(enc,kVTCompressionPropertyKey_AverageBitRate,(__bridge CFTypeRef)initBr);
            VTCompressionSessionPrepareToEncodeFrames(enc);
            b->_vtEnc=enc;
        }else{
            if(enc){VTCompressionSessionInvalidate(enc);CFRelease(enc);}
            dispatch_async(dispatch_get_main_queue(),^{
                ZFLCallViewController *vc=b.ownerVC;
                if(vc&&!vc->_cleaned)vc->_activeDetailNote=@"Connected · Video encoder unavailable";
            });
        }
    });
    AVCaptureSession *session=[[AVCaptureSession alloc]init];
    session.sessionPreset=AVCaptureSessionPreset352x288;
    if(![session canAddInput:inp])return;
    [session addInput:inp];
    AVCaptureVideoDataOutput *vout=[[AVCaptureVideoDataOutput alloc]init];
    vout.alwaysDiscardsLateVideoFrames=YES;
    [vout setSampleBufferDelegate:self queue:_videoQ];
    if(![session canAddOutput:vout])return;
    [session addOutput:vout];
    _camSession=session;
    _previewLayer=[AVCaptureVideoPreviewLayer layerWithSession:_camSession];
    _previewLayer.videoGravity=AVLayerVideoGravityResizeAspectFill;
    [self.view.layer insertSublayer:_previewLayer above:_remoteVideoView.layer];
    [self.view setNeedsLayout];
    [_camSession startRunning];
    if(!_camSession.isRunning){[self stopVideoCapture];return;}
    [self orientationChanged:nil];
}
- (void)stopVideoCapture {
    if(_previewLayer){[_previewLayer removeFromSuperlayer];_previewLayer=nil;}
    if(_camSession){[_camSession stopRunning];_camSession=nil;}
    ZFLVoipMediaBridge *b=_bridge;
    if(b&&_videoQ){
        dispatch_async(_videoQ,^{
            if(b->_vtEnc){
                VTCompressionSessionCompleteFrames(b->_vtEnc,kCMTimeInvalid);
                VTCompressionSessionInvalidate(b->_vtEnc);
                CFRelease(b->_vtEnc);
                b->_vtEnc=NULL;
            }
        });
    }
}
- (void)switchCamera {
    if(!_camSession)return;
    AVCaptureDevicePosition prevPos=_camPosition;
    AVCaptureDevicePosition nextPos=(prevPos==AVCaptureDevicePositionFront)?AVCaptureDevicePositionBack:AVCaptureDevicePositionFront;
    AVCaptureDevice *cam=[self cameraDeviceForPosition:nextPos];
    NSError *inpErr=nil;
    AVCaptureDeviceInput *inp=cam?[AVCaptureDeviceInput deviceInputWithDevice:cam error:&inpErr]:nil;
    if(!inp||inpErr){
        _activeDetailNote=@"Alternate camera unavailable";
        [self refreshState];
        return;
    }
    NSArray<AVCaptureInput*> *oldInputs=[_camSession.inputs copy];
    [_camSession beginConfiguration];
    for(AVCaptureInput *old in oldInputs)[_camSession removeInput:old];
    BOOL added=NO;
    if([_camSession canAddInput:inp]){
        [_camSession addInput:inp];
        added=YES;
        _camPosition=nextPos;
    }else{
        for(AVCaptureInput *old in oldInputs){
            if([_camSession canAddInput:old])[_camSession addInput:old];
        }
        _camPosition=prevPos;
    }
    [_camSession commitConfiguration];
    if(!added){
        _activeDetailNote=@"Camera switch failed (restored previous)";
        [self refreshState];
        return;
    }
    [self orientationChanged:nil];
    ZFLVoipMediaBridge *b=_bridge;
    if(b&&_videoQ)dispatch_async(_videoQ,^{if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)!=0)b->_forceKeyframe=YES;});
}
- (void)toggleSpeaker {
    BOOL nextSpeaker=!_speakerOn;
    AVAudioSession *s=[AVAudioSession sharedInstance];
    NSError *err=nil;
    if(![s overrideOutputAudioPort:nextSpeaker?AVAudioSessionPortOverrideSpeaker:AVAudioSessionPortOverrideNone error:&err]||err){
        _activeDetailNote=@"Speaker route switch failed";
        [self refreshState];
        return;
    }
    _speakerOn=nextSpeaker;
    _speakerBtn.backgroundColor=_speakerOn?[UIColor colorWithRed:0.12 green:0.50 blue:0.45 alpha:1]:[UIColor darkGrayColor];
    [_speakerBtn setTitle:_speakerOn?@"Speaker On":@"Speaker" forState:UIControlStateNormal];
}
- (void)audioInterrupted:(NSNotification*)note {
    NSUInteger type=[note.userInfo[AVAudioSessionInterruptionTypeKey] unsignedIntegerValue];
    if(type==AVAudioSessionInterruptionTypeBegan){
        if(!_audioStarted||_cleaned)return;
        _audioPaused=YES;
        if(_inQ)AudioQueuePause(_inQ);
        if(_outQ)AudioQueuePause(_outQ);
    }else if(type==AVAudioSessionInterruptionTypeEnded){
        if(!_audioStarted||_cleaned||!_audioPaused)return;
        NSUInteger opts=[note.userInfo[AVAudioSessionInterruptionOptionKey] unsignedIntegerValue];
        if(!(opts&AVAudioSessionInterruptionOptionShouldResume))return;
        _audioPaused=NO;
        AVAudioSession *s=[AVAudioSession sharedInstance];
        NSError *err=nil;
        if(![s setCategory:AVAudioSessionCategoryPlayAndRecord withOptions:AVAudioSessionCategoryOptionAllowBluetooth error:&err]||
           ![s setMode:AVAudioSessionModeVoiceChat error:&err]||
           ![s setActive:YES error:&err]){
            _activeDetailNote=@"Audio resume failed after interruption";
            [self refreshState];
            return;
        }
        [s overrideOutputAudioPort:_speakerOn?AVAudioSessionPortOverrideSpeaker:AVAudioSessionPortOverrideNone error:nil];
        if(_inQ)AudioQueueStart(_inQ,NULL);
        if(_outQ)AudioQueueStart(_outQ,NULL);
        ZFLVoipMediaBridge *b=_bridge;
        if(b&&_decodeQ){
            dispatch_async(_decodeQ,^{
                if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0)return;
                zfl_voip_decoder_pool_reset(&b->_decoderPool,ZFLVoipDisposeSlot,NULL);
                [self requestPeerKeyframeOnDecodeQ:b immediate:YES];
            });
        }
    }
}
- (void)audioRouteChanged:(NSNotification*)note {
    (void)note;
    if(_audioStarted&&!_cleaned&&!_audioPaused){
        [[AVAudioSession sharedInstance] overrideOutputAudioPort:_speakerOn?AVAudioSessionPortOverrideSpeaker:AVAudioSessionPortOverrideNone error:nil];
    }
}
- (void)startAudioIfNeeded {
    if(_audioStarted||_cleaned||!_bridge)return;
    ZFLVoipMediaBridge *b=_bridge;
    if(!__atomic_load_n(&b->_engine,__ATOMIC_ACQUIRE))__atomic_store_n(&b->_engine,[self.backend liveEngine],__ATOMIC_RELEASE);
    if(b->_boundGen==0)b->_boundGen=[self.backend currentCallGeneration];
    AVAudioSession *s=[AVAudioSession sharedInstance];
    if(s.recordPermission!=AVAudioSessionRecordPermissionGranted){
        _activeDetailNote=@"Microphone permission required";
        return;
    }
    NSError *err=nil;
    if(![s setCategory:AVAudioSessionCategoryPlayAndRecord withOptions:AVAudioSessionCategoryOptionAllowBluetooth error:&err]||
       ![s setMode:AVAudioSessionModeVoiceChat error:&err]||
       ![s setActive:YES error:&err]){
        _activeDetailNote=@"Audio session setup failed";
        return;
    }
    [s overrideOutputAudioPort:_speakerOn?AVAudioSessionPortOverrideSpeaker:AVAudioSessionPortOverrideNone error:nil];
    void *enc=zfl_voip_opus_encoder_create(16000,1);
    if(!enc){
        [s setActive:NO withOptions:AVAudioSessionSetActiveOptionNotifyOthersOnDeactivation error:nil];
        _activeDetailNote=@"Audio encoder unavailable";
        return;
    }
    b->_opusEnc=enc;
    AudioStreamBasicDescription fmt={0};
    fmt.mSampleRate=16000.0;fmt.mFormatID=kAudioFormatLinearPCM;
    fmt.mFormatFlags=kAudioFormatFlagIsSignedInteger|kAudioFormatFlagIsPacked;
    fmt.mFramesPerPacket=1;fmt.mChannelsPerFrame=1;fmt.mBitsPerChannel=16;
    fmt.mBytesPerPacket=2;fmt.mBytesPerFrame=2;
    BOOL audioReady=YES;
    AudioQueueRef inQ=NULL,outQ=NULL;
    if(AudioQueueNewInput(&fmt,ZFLVoipInCB,(__bridge void*)b,NULL,NULL,0,&inQ)==noErr&&inQ){
        for(int i=0;i<3;i++){AudioQueueBufferRef ab=NULL;if(AudioQueueAllocateBuffer(inQ,960*2,&ab)==noErr&&ab)AudioQueueEnqueueBuffer(inQ,ab,0,NULL);}
        if(AudioQueueStart(inQ,NULL)!=noErr){audioReady=NO;}
    }else{audioReady=NO;}
    if(audioReady&&AudioQueueNewOutput(&fmt,ZFLVoipOutCB,(__bridge void*)b,NULL,NULL,0,&outQ)==noErr&&outQ){
        UInt32 outCap=ZFL_OPUS_MAX_FRAME_SAMPLES*sizeof(int16_t);
        for(int i=0;i<3;i++){
            AudioQueueBufferRef ab=NULL;
            if(AudioQueueAllocateBuffer(outQ,outCap,&ab)==noErr&&ab){
                memset(ab->mAudioData,0,960*sizeof(int16_t));
                ab->mAudioDataByteSize=960*sizeof(int16_t);
                AudioQueueEnqueueBuffer(outQ,ab,0,NULL);
            }
        }
        if(AudioQueueStart(outQ,NULL)!=noErr){audioReady=NO;}
    }else{audioReady=NO;}
    if(!audioReady){
        if(inQ){AudioQueueStop(inQ,true);AudioQueueDispose(inQ,true);}
        if(outQ){AudioQueueStop(outQ,true);AudioQueueDispose(outQ,true);}
        zfl_voip_opus_destroy(b->_opusEnc,NULL);b->_opusEnc=NULL;
        [s setActive:NO withOptions:AVAudioSessionSetActiveOptionNotifyOthersOnDeactivation error:nil];
        _activeDetailNote=@"Audio hardware queue failed";
        return;
    }
    _inQ=inQ;_outQ=outQ;
    _audioStarted=YES;
    dispatch_async(_decodeQ,^{
        if(__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0)return;
        if(!b->_videoInBuf)b->_videoInBuf=(uint8_t*)malloc(512*1024);
        if(!b->_avccBuf)b->_avccBuf=(uint8_t*)malloc(512*1024);
    });
    _decodeTimer=dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER,0,0,_decodeQ);
    dispatch_source_set_timer(_decodeTimer,DISPATCH_TIME_NOW,33*NSEC_PER_MSEC,8*NSEC_PER_MSEC);
    __weak ZFLCallViewController *weakSelf=self;
    dispatch_source_set_event_handler(_decodeTimer,^{[weakSelf drainRemoteVideoOnDecodeQWithBridge:b];});
    dispatch_resume(_decodeTimer);
    [self startVideoCaptureIfNeeded];
}
- (void)captureOutput:(AVCaptureOutput*)out didOutputSampleBuffer:(CMSampleBufferRef)sb fromConnection:(AVCaptureConnection*)conn {
    (void)out;(void)conn;
    ZFLVoipMediaBridge *b=_bridge;
    if(!b||__atomic_load_n(&b->_alive,__ATOMIC_ACQUIRE)==0||!b->_vtEnc||!_video||_cleaned)return;
    CVImageBufferRef img=CMSampleBufferGetImageBuffer(sb);
    if(!img)return;
    CMTime pts=CMSampleBufferGetPresentationTimeStamp(sb);
    NSDictionary *props=nil;
    if(b->_forceKeyframe){b->_forceKeyframe=NO;props=@{(__bridge NSString*)kVTEncodeFrameOptionKey_ForceKeyFrame:@YES};}
    VTCompressionSessionEncodeFrame(b->_vtEnc,img,pts,kCMTimeInvalid,(__bridge CFDictionaryRef)props,NULL,NULL);
}
- (void)cleanupCall {
    if(_cleaned)return;_cleaned=YES;
    ZFLVoipMediaBridge *b=_bridge;
    if(b){
        __atomic_store_n(&b->_alive,0,__ATOMIC_RELEASE);
        __atomic_store_n(&b->_engine,NULL,__ATOMIC_RELEASE);
        @synchronized(b){b->_boundGen=0;if(b->_latestCGImage){CGImageRelease(b->_latestCGImage);b->_latestCGImage=NULL;}}
    }
    [_pollTimer invalidate];_pollTimer=nil;
    [[UIDevice currentDevice] endGeneratingDeviceOrientationNotifications];
    [[NSNotificationCenter defaultCenter] removeObserver:self];
    if(_decodeTimer){dispatch_source_cancel(_decodeTimer);_decodeTimer=nil;}
    if(_previewLayer){[_previewLayer removeFromSuperlayer];_previewLayer=nil;}
    if(_camSession){[_camSession stopRunning];_camSession=nil;}
    if(_inQ){AudioQueueStop(_inQ,true);AudioQueueDispose(_inQ,true);_inQ=NULL;}
    if(_outQ){AudioQueueStop(_outQ,true);AudioQueueDispose(_outQ,true);_outQ=NULL;}
    if(b&&_videoQ){
        dispatch_block_t vClean=^{
            if(b->_vtEnc){
                VTCompressionSessionCompleteFrames(b->_vtEnc,kCMTimeInvalid);
                VTCompressionSessionInvalidate(b->_vtEnc);
                CFRelease(b->_vtEnc);
                b->_vtEnc=NULL;
            }
        };
        if(dispatch_get_specific(kZFLVoipVideoQKey)==(void*)1)vClean();
        else dispatch_sync(_videoQ,vClean);
    }
    if(b){
        zfl_voip_audio_pool_reset(&b->_audioPool,ZFLVoipDisposeAudioSlot,NULL);
        if(b->_opusEnc){
            zfl_voip_opus_destroy(b->_opusEnc,NULL);
            b->_opusEnc=NULL;
        }
    }
    [[AVAudioSession sharedInstance] setActive:NO withOptions:AVAudioSessionSetActiveOptionNotifyOthersOnDeactivation error:nil];
    if(b&&_decodeQ){
        dispatch_block_t dClean=^{
            zfl_voip_decoder_pool_reset(&b->_decoderPool,ZFLVoipDisposeSlot,NULL);
            if(b->_videoInBuf){free(b->_videoInBuf);b->_videoInBuf=NULL;}
            if(b->_avccBuf){free(b->_avccBuf);b->_avccBuf=NULL;}
        };
        if(dispatch_get_specific(kZFLVoipDecodeQKey)==(void*)1)dClean();
        else dispatch_sync(_decodeQ,dClean);
    }else if(b){
        zfl_voip_decoder_pool_reset(&b->_decoderPool,ZFLVoipDisposeSlot,NULL);
        if(b->_videoInBuf){free(b->_videoInBuf);b->_videoInBuf=NULL;}
        if(b->_avccBuf){free(b->_avccBuf);b->_avccBuf=NULL;}
    }
    _bridge=nil;
}
- (void)dealloc{[self cleanupCall];}
- (void)voipNote:(NSNotification*)note {
    NSDictionary *ev=note.userInfo;
    NSString *k=ev[@"kind"];
    if([k isEqual:@"call_offer_terminated"])return;
    NSString *evCid=[ev[@"call_id"] isKindOfClass:[NSString class]]?ev[@"call_id"]:nil;
    if(evCid.length>0&&self.callId.length>0&&![evCid isEqual:self.callId])return;
    ZFLVoipMediaBridge *b=_bridge;
    uint64_t evGen=[ev[@"generation"] isKindOfClass:[NSNumber class]]?[ev[@"generation"] unsignedLongLongValue]:0;
    if(b&&evGen>0){
        uint64_t cur=0;
        @synchronized(b){
            if(b->_boundGen==0)b->_boundGen=evGen;
            cur=b->_boundGen;
        }
        if(cur>0&&evGen!=cur)return;
    }
    if([k isEqual:@"call_setup_ready"]){
        if((!self.callId||self.callId.length==0)&&evCid.length){
            self.callId=evCid;
            if(b)b.callId=self.callId;
        }
    }else if([k isEqual:@"call_connected"]){
        _activeDetailNote=nil;
        [self startAudioIfNeeded];
    }else if([k isEqual:@"call_audio_codec_switched"]){
        NSString *to=[ev[@"to"] isKindOfClass:[NSString class]]?ev[@"to"]:@"";
        BOOL isOpus=[to rangeOfString:@"opus" options:NSCaseInsensitiveSearch].location!=NSNotFound;
        BOOL isMlow=[to rangeOfString:@"mlow" options:NSCaseInsensitiveSearch].location!=NSNotFound;
        BOOL isPcm=[to rangeOfString:@"pcm" options:NSCaseInsensitiveSearch].location!=NSNotFound;
        BOOL usePCM=!isOpus&&(isMlow||isPcm);
        if(b)__atomic_store_n(&b->_usePCMOnly,usePCM?1:0,__ATOMIC_RELEASE);
        _activeDetailNote=isOpus?@"Connected · Opus":(isMlow?@"Connected · MLOW/PCM":@"Connected · PCM fallback");
    }else if([k isEqual:@"call_audio_codec_fixed"]){
        NSString *sending=[ev[@"sending"] isKindOfClass:[NSString class]]?ev[@"sending"]:@"";
        NSString *peerExp=[ev[@"peer_expects"] isKindOfClass:[NSString class]]?ev[@"peer_expects"]:@"";
        BOOL isOpus=[sending rangeOfString:@"opus" options:NSCaseInsensitiveSearch].location!=NSNotFound||[sending rangeOfString:@"encoded" options:NSCaseInsensitiveSearch].location!=NSNotFound;
        BOOL isMlow=[peerExp rangeOfString:@"mlow" options:NSCaseInsensitiveSearch].location!=NSNotFound;
        BOOL usePCM=!isOpus;
        if(b)__atomic_store_n(&b->_usePCMOnly,usePCM?1:0,__ATOMIC_RELEASE);
        _activeDetailNote=isOpus?@"Connected · Opus (fixed)":(isMlow?@"Connected · MLOW/PCM (fixed)":@"Connected · PCM (fixed)");
    }else if([k isEqual:@"call_audio_stalled"]){
        _activeDetailNote=@"Connected · Reconnecting audio…";
    }else if([k isEqual:@"call_audio_silent"]){
        _activeDetailNote=@"Connected · Audio quiet";
    }else if([k isEqual:@"call_group_updated"]){
        uint32_t cnt=[ev[@"participant_count"] unsignedIntValue];
        _activeDetailNote=[NSString stringWithFormat:@"Connected · %u active",cnt];
    }else if([k isEqual:@"call_video_updated"]){
        _video=[ev[@"enabled"] boolValue];
        if(_video)[self startVideoCaptureIfNeeded];else [self stopVideoCapture];
    }else if([k isEqual:@"call_ended"]||[k isEqual:@"call_failed"]){
        _activeDetailNote=nil;
        [self cleanupCall];
        [self dismissViewControllerAnimated:YES completion:nil];
    }
    [self refreshState];
}
- (void)refreshState {
    if(_cleaned)return;
    uint32_t st=0,mt=0,vd=0;
    [self.backend queryCallState:&st muted:&mt video:&vd];
    _muted=mt!=0;
    if(_bridge)__atomic_store_n(&_bridge->_muted,_muted?1:0,__ATOMIC_RELEASE);
    if(st!=ZFL_VOIP_IDLE)_sawNonIdleState=YES;
    if(vd!=0&&!_video&&_audioStarted){_video=YES;[self startVideoCaptureIfNeeded];}
    else if(vd==0&&_video&&st==ZFL_VOIP_ACTIVE){_video=NO;[self stopVideoCapture];}
    _video=vd!=0;
    BOOL ringing=(st==ZFL_VOIP_RINGING&&self.isIncoming);
    _acceptBtn.hidden=!ringing;_declineBtn.hidden=!ringing;
    _muteBtn.hidden=ringing;_videoBtn.hidden=ringing;_flipBtn.hidden=ringing||!_video;_speakerBtn.hidden=ringing;_hangupBtn.hidden=ringing;
    if(st==ZFL_VOIP_ACTIVE){
        _stateLbl.text=_activeDetailNote.length?_activeDetailNote:@"Connected";
        [self startAudioIfNeeded];
    }else if(st==ZFL_VOIP_CONNECTING){
        _stateLbl.text=@"Connecting…";
    }else if(st==ZFL_VOIP_DIALING){
        _stateLbl.text=@"Dialing…";
    }else if(st==ZFL_VOIP_RINGING){
        _stateLbl.text=self.isIncoming?@"Incoming call…":@"Ringing…";
    }else{
        _stateLbl.text=_sawNonIdleState?@"Ended":(self.isIncoming?@"Incoming call…":@"Dialing…");
    }
    [_muteBtn setTitle:_muted?@"Unmute":@"Mute" forState:UIControlStateNormal];
    [_videoBtn setTitle:_video?@"Video On":@"Video Off" forState:UIControlStateNormal];
}
- (void)acceptCall{
    [[AVAudioSession sharedInstance] requestRecordPermission:^(BOOL granted){
        dispatch_async(dispatch_get_main_queue(),^{
            if(self->_cleaned)return;
            if(!granted){
                self->_activeDetailNote=@"Microphone permission required";
                [self refreshState];
                return;
            }
            [self.backend callAction:self.isVideoCall?2:1 callId:self.callId flag:YES];
        });
    }];
}
- (void)declineCall{
    int32_t rc=[self.backend callAction:3 callId:self.callId flag:NO];
    if(rc==2){_activeDetailNote=@"Declining… retry";[self refreshState];return;}
    [self cleanupCall];[self dismissViewControllerAnimated:YES completion:nil];
}
- (void)toggleMute{[self.backend callAction:5 callId:self.callId flag:!_muted];}
- (void)toggleVideo{
    BOOL next=!_video;
    if(next&&[AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeVideo]!=AVAuthorizationStatusAuthorized){
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeVideo completionHandler:^(BOOL granted){
            dispatch_async(dispatch_get_main_queue(),^{if(granted)[self.backend callAction:6 callId:self.callId flag:YES];});
        }];
        return;
    }
    [self.backend callAction:6 callId:self.callId flag:next];
}
- (void)hangup{
    int32_t rc=[self.backend callAction:4 callId:self.callId flag:NO];
    if(rc==2){_activeDetailNote=@"Ending… retry";[self refreshState];return;}
    [self cleanupCall];[self dismissViewControllerAnimated:YES completion:nil];
}
@end

// Narrow hooks called by the existing donor controller. Other backends
// retain exactly their existing behaviour.
BOOL ZFLPersonalIsBackend(id backend){return [backend isKindOfClass:[ZFLLiveBackend class]];}
BOOL ZFLPersonalCanSend(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)&&[backend canSendTo:dialog];}
BOOL ZFLPersonalCanAttach(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)&&[backend canAttachTo:dialog];}
void ZFLPersonalPickAttachment(id backend,NSString *dialog,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend pickAttachment:dialog presenter:presenter];}
void ZFLPersonalOpenMedia(id backend,NGMessage *message,UIViewController *presenter){
    if(ZFLPersonalIsBackend(backend)&&[message isKindOfClass:[ZFLLiveMessage class]])[backend handleMessageTap:(ZFLLiveMessage*)message presenter:presenter];
}
void ZFLPersonalLongPressMessage(id backend,NGMessage *message,NSString *dialog,UIViewController *presenter){
    if(ZFLPersonalIsBackend(backend)&&[message isKindOfClass:[ZFLLiveMessage class]])[backend presentMessageMenu:(ZFLLiveMessage*)message dialog:dialog presenter:presenter];
}
void ZFLPersonalDialogMenu(id backend,NSString *dialog,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend presentDialogMenu:dialog presenter:presenter];}
void ZFLPersonalChatsMenu(id backend,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend presentChatsMenuFrom:presenter];}
void ZFLPersonalToggleVoice(id backend,NSString *dialog,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend toggleVoiceRecordingForDialog:dialog presenter:presenter];}
BOOL ZFLPersonalIsRecording(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)&&[backend isVoiceRecordingForDialog:dialog];}
void ZFLPersonalOpenStickers(id backend,NSString *dialog,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend openStickerPickerForDialog:dialog presenter:presenter];}
void ZFLPersonalLoadDraft(id backend,NSString *dialog,void(^done)(NSString*)){if(ZFLPersonalIsBackend(backend))[backend loadDraftForDialog:dialog completion:done];else if(done)done(@"");}
void ZFLPersonalSaveDraft(id backend,NSString *text,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend saveDraft:text forDialog:dialog];}
void ZFLPersonalTypingChanged(id backend,NSString *dialog,BOOL composing){if(ZFLPersonalIsBackend(backend))[backend sendChatState:composing?1:2 forDialog:dialog];}
void ZFLPersonalOpenSearch(id backend,UIViewController *presenter,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend presentSearchFrom:presenter dialog:dialog];}
void ZFLPersonalOpenControls(id backend,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend presentControlsFrom:presenter];}
void ZFLPersonalOpenAccountSwitcher(id backend,UIBarButtonItem *item,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend openAccountSwitcherFromBarItem:item presenter:presenter];}
void ZFLPersonalOpenLinkingWizard(id backend,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend openLinkingWizardFrom:presenter];}
void ZFLPersonalOpenArchiveReadOnly(id backend,NSString *account){if(ZFLPersonalIsBackend(backend))[backend openPersonalArchiveReadOnly:account];}
void ZFLPersonalNotificationVisible(id backend,NSString *dialog,BOOL visible){if(ZFLPersonalIsBackend(backend))[backend notificationVisible:dialog visible:visible];}
void ZFLPersonalHistoryOpen(id backend,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend openHistory:dialog];}
void ZFLPersonalHistoryClose(id backend,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend closeHistory:dialog];}
BOOL ZFLPersonalHistoryCanLoad(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)&&[backend canLoadHistory:dialog];}
NSString *ZFLPersonalHistoryStatus(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)?[backend historyStatus:dialog]:nil;}
void ZFLPersonalHistoryLoad(id backend,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend olderHistory:dialog];}
BOOL ZFLPersonalHistoryCanRequestPhone(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)&&[backend canRequestPhoneHistory:dialog];}
void ZFLPersonalHistoryRequestPhone(id backend,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend requestPhoneHistory:dialog];}
NSArray *ZFLPersonalFilterDialogs(id backend,NSArray *dialogs){return ZFLPersonalIsBackend(backend)?[backend filteredDialogs:dialogs]:dialogs;}
UIView *ZFLPersonalFilterBar(id backend){return ZFLPersonalIsBackend(backend)?[backend ensuredFilterBar]:nil;}
UIView *ZFLPersonalPinBanner(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)?[backend ensuredPinBannerForDialog:dialog]:nil;}
UIView *ZFLPersonalStagingStrip(id backend){return ZFLPersonalIsBackend(backend)?[backend ensuredStagingStrip]:nil;}
void ZFLPersonalOpenInfo(id backend,NSString *dialog,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend presentConversationInfoForDialog:dialog presenter:presenter];}
void ZFLPersonalCreatePoll(id backend,NSString *dialog,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend presentCreatePollForDialog:dialog presenter:presenter];}
void ZFLPersonalStartCall(id backend,NSString *dialog,BOOL video,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend startCallToDialog:dialog video:video presenter:presenter];}
void ZFLPersonalOpenTargetURL(id backend,NSString *rawTarget,UIViewController *presenter){if(ZFLPersonalIsBackend(backend))[backend openTargetURL:rawTarget presenter:presenter];}
void ZFLPersonalCopyTranscript(id backend,NSString *dialog){if(ZFLPersonalIsBackend(backend))[backend copyTranscriptForDialog:dialog];}
NSString *ZFLPersonalRestoreDraft(id backend,NSString *dialog){return ZFLPersonalIsBackend(backend)?[backend restoreLastDraftForDialog:dialog]:nil;}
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
    UIScrollView *_scroll;
    UILabel *_label;
    UITextField *_phone;
    UIButton *_pair,*_wizard,*_resume,*_stop,*_reset,*_demo,*_qualify,*_keytest,*_notifications;
    UISwitch *_direct;
    UILabel *_directLabel;
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.edgesForExtendedLayout=UIRectEdgeNone;
    self.title=@"Account";
    self.navigationItem.leftBarButtonItem=[[UIBarButtonItem alloc]initWithTitle:@"Accounts" style:UIBarButtonItemStylePlain target:self action:@selector(openAccountsPopover)];
    self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithTitle:@"Link QR" style:UIBarButtonItemStylePlain target:self action:@selector(openWizard)];
    _scroll=[[UIScrollView alloc]initWithFrame:CGRectZero];
    _scroll.alwaysBounceVertical=YES;
    [self.view addSubview:_scroll];

    _label=[[UILabel alloc]initWithFrame:CGRectZero];_label.numberOfLines=0;_label.font=[UIFont systemFontOfSize:14];[_scroll addSubview:_label];
    _phone=[[UITextField alloc]initWithFrame:CGRectZero];_phone.borderStyle=UITextBorderStyleRoundedRect;
    _phone.placeholder=@"Country code + number (digits only)";_phone.keyboardType=UIKeyboardTypePhonePad;
    _phone.autocorrectionType=UITextAutocorrectionTypeNo;[_scroll addSubview:_phone];
    _pair=[self button:@"Link new device" selector:@selector(pair)];
    _wizard=[self button:@"Linking Wizard (QR / Phone)" selector:@selector(openWizard)];
    _resume=[self button:@"Resume linked device" selector:@selector(resume)];
    _stop=[self button:@"Disconnect" selector:@selector(stop)];
    _reset=[self button:@"Quarantine & Reset Session" selector:@selector(quarantineSession)];
    [_reset setTitleColor:[UIColor colorWithRed:0.80 green:0.18 blue:0.18 alpha:1.0] forState:UIControlStateNormal];
    [_reset setTitleColor:[UIColor grayColor] forState:UIControlStateDisabled];
    _demo=[self button:@"Offline history demo" selector:@selector(openArchiveDemo)];
    _qualify=[self button:@"Qualify offline history" selector:@selector(qualifyArchiveDemo)];
    _keytest=[self button:@"Test isolated Keychain item" selector:@selector(confirmKeychainFixture)];
    _notifications=[self button:@"Enable local notifications" selector:@selector(enableNotifications)];
    _direct=[[UISwitch alloc]initWithFrame:CGRectZero];[_scroll addSubview:_direct];
    _directLabel=[[UILabel alloc]initWithFrame:CGRectZero];_directLabel.font=[UIFont systemFontOfSize:14];
    _directLabel.text=@"Enable chats and groups";[_scroll addSubview:_directLabel];
    [[NSNotificationCenter defaultCenter]addObserver:self selector:@selector(refreshNotification:) name:StatusChanged object:nil];
    [[NSNotificationCenter defaultCenter]addObserver:self selector:@selector(refreshNotification:) name:@"ZFLAppearanceDidChangeNotification" object:nil];
    [self applyTheme];
    [self refresh];
}
- (void)openAccountsPopover {
    [[ZFLLiveBackend shared] openAccountSwitcherFromBarItem:self.navigationItem.leftBarButtonItem presenter:self];
}
- (void)openWizard {
    [[ZFLLiveBackend shared] openLinkingWizardFrom:self];
}
- (void)applyTheme {
    self.view.backgroundColor=[NGTheme backgroundColor];
    _scroll.backgroundColor=[NGTheme backgroundColor];
    _label.textColor=[NGTheme primaryTextColor];
    _directLabel.textColor=[NGTheme primaryTextColor];
    _phone.backgroundColor=[NGTheme surfaceColor];
    _phone.textColor=[NGTheme primaryTextColor];
    UIColor *accent=[NGTheme accentColor];
    for(UIButton *b in @[_pair,_wizard,_resume,_stop,_demo,_qualify,_keytest,_notifications]){
        [b setTitleColor:accent forState:UIControlStateNormal];
        [b setTitleColor:[NGTheme secondaryTextColor] forState:UIControlStateDisabled];
    }
}
- (UIButton*)button:(NSString*)title selector:(SEL)action {
    UIButton *b=[UIButton buttonWithType:UIButtonTypeSystem];[b setTitle:title forState:UIControlStateNormal];
    b.titleLabel.adjustsFontSizeToFitWidth=YES;
    [b addTarget:self action:action forControlEvents:UIControlEventTouchUpInside];[_scroll addSubview:b];return b;
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    _scroll.frame=self.view.bounds;
    CGFloat contentW=MIN(MAX(0,self.view.bounds.size.width-32),560.0);
    CGFloat x=floor((self.view.bounds.size.width-contentW)*0.5);
    CGSize labelFit=[_label sizeThatFits:CGSizeMake(contentW,CGFLOAT_MAX)];
    CGFloat labelH=MAX(110.0,ceil(labelFit.height)+8.0);
    _label.frame=CGRectMake(x,12,contentW,labelH);
    CGFloat y=CGRectGetMaxY(_label.frame)+10.0;
    _phone.frame=CGRectMake(x,y,contentW,38); y+=46;
    _pair.frame=CGRectMake(x,y,contentW,44); y+=46;
    _wizard.frame=CGRectMake(x,y,contentW,44); y+=46;
    _resume.frame=CGRectMake(x,y,contentW,44); y+=46;
    _stop.frame=CGRectMake(x,y,contentW,44); y+=46;
    _reset.frame=CGRectMake(x,y,contentW,44); y+=54;
    _direct.frame=CGRectMake(x,y,51,31);
    _directLabel.frame=CGRectMake(x+62,y,MAX(0,contentW-62),31); y+=42;
    _demo.frame=CGRectMake(x,y,contentW,44); y+=46;
    _qualify.frame=CGRectMake(x,y,contentW,44); y+=46;
    _keytest.frame=CGRectMake(x,y,contentW,44); y+=46;
    _notifications.frame=CGRectMake(x,y,contentW,44); y+=60;
    _scroll.contentSize=CGSizeMake(self.view.bounds.size.width,y);
}
- (void)refreshNotification:(NSNotification*)note { [self applyTheme]; [self refresh]; }
- (void)refresh {
    ZFLLiveBackend *b=[ZFLLiveBackend shared];
    int32_t st=b.sessionStatus;
    NSString *sessionDesc=(st==1)?@"Session: Linked device stored":((st==2||st==-2)?@"Session: Incomplete or corrupt (Quarantine & Reset to link)":@"Session: Ready to link");
    NSString *fault=[b lastTerminalSummary];
    NSString *faultLine=fault.length?[NSString stringWithFormat:@"\nLast fault: %@",fault]:@"";
    _label.text=[NSString stringWithFormat:@"Experimental native client. Self-chat or chats and groups.\nEligible messages saved locally; history may be partial.\n%@\n%@%@%@",sessionDesc,b.status,faultLine,b.code?[NSString stringWithFormat:@"\nCode: %@",b.code]:@""];
    _phone.enabled=!b.active&&(st==0);
    _pair.enabled=_phone.enabled;
    _resume.enabled=!b.active&&(st==1);
    _stop.enabled=b.active;
    _reset.enabled=!b.active&&b.hasQuarantinableSession;
    _direct.enabled=!b.active;_demo.enabled=!b.active;_qualify.enabled=!b.active;_keytest.enabled=!b.active;
    [self.view setNeedsLayout];
}
- (void)quarantineSession {
    ZFLLiveBackend *b=[ZFLLiveBackend shared];
    if(b.active||!b.hasQuarantinableSession) return;
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Quarantine & Reset Session?"
        message:@"Moves zfl-session.sqlite into a timestamped quarantine folder so you can link a device cleanly. Your encrypted local message archive and Keychain identity are preserved read-only."
        preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [a addAction:[UIAlertAction actionWithTitle:@"Quarantine & Reset" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *x){
        [b quarantineAndResetSession];
    }]];
    [self presentViewController:a animated:YES completion:nil];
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
NSString *ZFLBackendModeSummary(id backend) {
    ZFLLiveBackend *live = [backend isKindOfClass:[ZFLLiveBackend class]] ? (ZFLLiveBackend *)backend : [ZFLLiveBackend shared];
    int32_t st = live.sessionStatus;
    if (live.connected) return @"Native Rust · Connected";
    if (st == 1) return @"Native Rust · Session Saved";
    if (st == 2 || st == -2) return @"Native Rust · Needs Session Reset";
    return @"Native Rust · Ready to Link";
}
void ZFLAttachAppLock(UIWindow *window){
    [[ZFLLiveBackend shared] attachAppLockToWindow:window];
}
ZFLSplitViewController *ZFLInstallProductShell(UIWindow *window, UIViewController *masterVC, UIViewController *detailVC){
    ZFLLiveBackend *backend=[ZFLLiveBackend shared];
    ZFLSplitViewController *zflSplit=[[ZFLSplitViewController alloc]initWithMasterViewController:masterVC detailViewController:detailVC];
    zflSplit.edgesForExtendedLayout=UIRectEdgeNone;
    zflSplit.navigationRail.delegate=backend;
    zflSplit.navigationRail.selectedDestination=ZFLRailDestinationChats;
    [backend setProductSplitView:zflSplit];
    if([masterVC isKindOfClass:[UINavigationController class]]){
        [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:((UINavigationController*)masterVC).navigationBar];
    }
    if([detailVC isKindOfClass:[UINavigationController class]]){
        [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:((UINavigationController*)detailVC).navigationBar];
    }
    window.rootViewController=zflSplit;
    NSDictionary *request=ZFLConsumeDiagnosticRequest();
#if ZFL_SSH_QUALIFICATION
    if(!request)ZFLSSHQualificationBegin();
#endif
    if(request){
        ZFLAccount *account=[[ZFLAccount alloc]init];account.title=@"Account";
        account.pendingDiagnostic=request;
        UINavigationController *nav=[[UINavigationController alloc]initWithRootViewController:account];
        [zflSplit presentViewController:nav animated:NO completion:^{
            dispatch_async(dispatch_get_main_queue(), ^{[account runDiagnosticWhenVisible:0];});
        }];
    }
    return zflSplit;
}
void ZFLAttachAccount(UITabBarController *tabs){
    ZFLLiveBackend *backend=[ZFLLiveBackend shared];
    if(tabs.viewControllers.count>=1&&[tabs.viewControllers[0] isKindOfClass:[UISplitViewController class]]){
        UISplitViewController *sp=(UISplitViewController*)tabs.viewControllers[0];
        if(sp.viewControllers.count>=2){
            UIViewController *masterVC=sp.viewControllers[0];
            UIViewController *detailVC=sp.viewControllers[1];
            for(UIViewController *child in @[masterVC,detailVC]){
                [child willMoveToParentViewController:nil];
                [child.view removeFromSuperview];
                [child removeFromParentViewController];
            }
            if(tabs.view.window){
                ZFLInstallProductShell(tabs.view.window,masterVC,detailVC);
                return;
            }
            ZFLSplitViewController *zflSplit=[[ZFLSplitViewController alloc]initWithMasterViewController:masterVC detailViewController:detailVC];
            zflSplit.navigationRail.delegate=backend;
            zflSplit.navigationRail.selectedDestination=ZFLRailDestinationChats;
            [backend setProductSplitView:zflSplit];
            tabs.viewControllers=@[zflSplit];
        }
    }
}
