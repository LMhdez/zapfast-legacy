#import "ZFLGiphy.h"
#import <AVFoundation/AVFoundation.h>
#import <Security/Security.h>
#import <math.h>
#import <string.h>
#import <sys/stat.h>
#import <unistd.h>
#import "zfl_core.h"

static NSMutableDictionary *GiphyKeyQuery(void) {
    return [@{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
        (__bridge id)kSecAttrService:@"com.lmhdez.zapfast-legacy.giphy.v1",
        (__bridge id)kSecAttrAccount:@"api-key",
        (__bridge id)kSecAttrAccessGroup:@"com.lmhdez.zapfast-legacy.preview"} mutableCopy];
}

NSString *ZFLReadGiphyKey(void) {
    NSMutableDictionary *query=GiphyKeyQuery();
    query[(__bridge id)kSecReturnData]=@YES;
    CFTypeRef value=NULL;
    if(SecItemCopyMatching((__bridge CFDictionaryRef)query,&value)!=errSecSuccess)return nil;
    NSData *data=CFBridgingRelease(value);
    if(![data isKindOfClass:[NSData class]]||data.length>128)return nil;
    return [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
}

BOOL ZFLWriteGiphyKey(NSString *key) {
    NSMutableDictionary *query=GiphyKeyQuery();
    if(!key.length){
        OSStatus removed=SecItemDelete((__bridge CFDictionaryRef)query);
        return removed==errSecSuccess||removed==errSecItemNotFound;
    }
    NSCharacterSet *valid=[NSCharacterSet characterSetWithCharactersInString:@"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"];
    if(key.length>128||[key rangeOfCharacterFromSet:valid.invertedSet].location!=NSNotFound)return NO;
    NSData *data=[key dataUsingEncoding:NSUTF8StringEncoding];
    OSStatus status=SecItemUpdate((__bridge CFDictionaryRef)query,
        (__bridge CFDictionaryRef)@{(__bridge id)kSecValueData:data});
    if(status==errSecItemNotFound){
        query[(__bridge id)kSecValueData]=data;
        query[(__bridge id)kSecAttrAccessible]=(__bridge id)kSecAttrAccessibleWhenUnlockedThisDeviceOnly;
        status=SecItemAdd((__bridge CFDictionaryRef)query,NULL);
    }
    return status==errSecSuccess;
}

static BOOL AllowedVideo(NSString *url) {
    NSData *bytes=[url dataUsingEncoding:NSUTF8StringEncoding];
    return bytes.length<=2048&&zfl_core_giphy_media_allowed(bytes.bytes,(uint32_t)bytes.length)==1;
}

@interface ZFLGiphyRequest () <NSURLSessionDataDelegate,NSURLSessionDownloadDelegate>
@end

@implementation ZFLGiphyRequest {
    NSURLSession *_session;
    NSURLSessionTask *_task;
    NSMutableData *_payload;
    uint64_t _limit;
    uint32_t _offset;
    BOOL _finished;
    void (^_catalog)(NSDictionary *,NSString *);
    void (^_video)(NSURL *,NSString *);
}
- (void)start:(NSURL*)url download:(BOOL)download {
    NSURLSessionConfiguration *configuration=[NSURLSessionConfiguration ephemeralSessionConfiguration];
    configuration.URLCache=nil;configuration.HTTPCookieStorage=nil;
    configuration.HTTPShouldSetCookies=NO;
    configuration.requestCachePolicy=NSURLRequestReloadIgnoringLocalCacheData;
    configuration.timeoutIntervalForRequest=15;
    configuration.timeoutIntervalForResource=35;
    NSOperationQueue *queue=[[NSOperationQueue alloc] init];
    queue.maxConcurrentOperationCount=1;
    _session=[NSURLSession sessionWithConfiguration:configuration delegate:self delegateQueue:queue];
    _task=download?[_session downloadTaskWithURL:url]:[_session dataTaskWithURL:url];
    [_task resume];
}
+ (instancetype)catalogWithKey:(NSString *)key query:(NSString *)query offset:(uint32_t)offset
                    completion:(void (^)(NSDictionary *,NSString *))completion {
    if(!key.length||offset>4999)return nil;
    NSURLComponents *parts=[[NSURLComponents alloc] init];
    parts.scheme=@"https";parts.host=@"api.giphy.com";
    parts.path=query.length?@"/v1/gifs/search":@"/v1/gifs/trending";
    NSMutableArray *params=[@[[NSURLQueryItem queryItemWithName:@"api_key" value:key],
        [NSURLQueryItem queryItemWithName:@"rating" value:@"pg"],
        [NSURLQueryItem queryItemWithName:@"limit" value:@"24"],
        [NSURLQueryItem queryItemWithName:@"offset" value:[NSString stringWithFormat:@"%u",offset]]] mutableCopy];
    if(query.length)[params addObject:[NSURLQueryItem queryItemWithName:@"q" value:query.length>100?[query substringToIndex:100]:query]];
    parts.queryItems=params;
    if(!parts.URL)return nil;
    ZFLGiphyRequest *request=[[self alloc] init];
    request->_catalog=[completion copy];request->_offset=offset;request->_limit=262144;
    request->_payload=[NSMutableData data];
    [request start:parts.URL download:NO];
    return request;
}
+ (instancetype)videoWithURL:(NSString *)url size:(uint64_t)size completion:(void (^)(NSURL *,NSString *))completion {
    if(!AllowedVideo(url)||size==0||size>8*1024*1024)return nil;
    ZFLGiphyRequest *request=[[self alloc] init];
    request->_video=[completion copy];request->_limit=size;
    [request start:[NSURL URLWithString:url] download:YES];
    return request;
}
- (void)cancel { [_task cancel]; }
- (void)finishPage:(NSDictionary*)page file:(NSURL*)file error:(NSString*)error {
    if(_finished)return;
    _finished=YES;
    void (^catalog)(NSDictionary *,NSString *)=_catalog;
    void (^video)(NSURL *,NSString *)=_video;
    _catalog=nil;_video=nil;_payload=nil;
    [_session invalidateAndCancel];
    _session=nil;_task=nil;
    dispatch_async(dispatch_get_main_queue(),^{if(catalog)catalog(page,error);if(video)video(file,error);});
}
- (void)URLSession:(NSURLSession*)session task:(NSURLSessionTask*)task willPerformHTTPRedirection:(NSHTTPURLResponse*)response
        newRequest:(NSURLRequest*)request completionHandler:(void (^)(NSURLRequest*))completionHandler {
    // The catalog URL contains the user key. Never send it to a redirected destination.
    completionHandler(nil);
}
- (void)URLSession:(NSURLSession*)session dataTask:(NSURLSessionDataTask*)task didReceiveResponse:(NSURLResponse*)response
 completionHandler:(void (^)(NSURLSessionResponseDisposition))completionHandler {
    NSInteger status=[response isKindOfClass:[NSHTTPURLResponse class]]?[(NSHTTPURLResponse*)response statusCode]:0;
    if(status!=200||response.expectedContentLength>(int64_t)_limit){
        completionHandler(NSURLSessionResponseCancel);
        [self finishPage:nil file:nil error:(status==401||status==403)?@"GIPHY rejected the API key.":@"GIPHY results are unavailable."];
        return;
    }
    completionHandler(NSURLSessionResponseAllow);
}
- (void)URLSession:(NSURLSession*)session dataTask:(NSURLSessionDataTask*)task didReceiveData:(NSData*)data {
    if(_finished)return;
    if(data.length>_limit-_payload.length){
        [self finishPage:nil file:nil error:@"GIPHY returned an oversized catalog."];
        return;
    }
    [_payload appendData:data];
}
- (void)URLSession:(NSURLSession*)session downloadTask:(NSURLSessionDownloadTask*)task
 didWriteData:(int64_t)written totalBytesWritten:(int64_t)total totalBytesExpectedToWrite:(int64_t)expected {
    if(total>(int64_t)_limit||expected>(int64_t)_limit){
        [self finishPage:nil file:nil error:@"The GIF rendition exceeds its advertised size."];
    }
}
- (void)URLSession:(NSURLSession*)session downloadTask:(NSURLSessionDownloadTask*)task didFinishDownloadingToURL:(NSURL*)url {
    if(_finished)return;
    NSHTTPURLResponse *http=(NSHTTPURLResponse*)task.response;
    NSNumber *size=nil;
    [url getResourceValue:&size forKey:NSURLFileSizeKey error:NULL];
    if(![http isKindOfClass:[NSHTTPURLResponse class]]||http.statusCode!=200||
       ![http.MIMEType isEqualToString:@"video/mp4"]||size.unsignedLongLongValue!=_limit){
        [self finishPage:nil file:nil error:@"The GIF video response was invalid."];return;
    }
    NSFileHandle *handle=[NSFileHandle fileHandleForReadingFromURL:url error:NULL];
    NSData *header=[handle readDataOfLength:12];[handle closeFile];
    if(header.length<12||memcmp((const uint8_t*)header.bytes+4,"ftyp",4)!=0){
        [self finishPage:nil file:nil error:@"The GIF is not a compatible MP4 rendition."];return;
    }
    NSString *directory=[NSTemporaryDirectory() stringByAppendingPathComponent:[@"zfl-gif-" stringByAppendingString:NSUUID.UUID.UUIDString]];
    if(mkdir(directory.fileSystemRepresentation,0700)!=0){
        [self finishPage:nil file:nil error:@"Private GIF storage is unavailable."];return;
    }
    NSURL *file=[NSURL fileURLWithPath:[directory stringByAppendingPathComponent:@"GIF.mp4"]];
    if(![[NSFileManager defaultManager] moveItemAtURL:url toURL:file error:NULL]){
        rmdir(directory.fileSystemRepresentation);
        [self finishPage:nil file:nil error:@"The GIF could not be saved for preview."];return;
    }
    chmod(file.fileSystemRepresentation,0600);
    [self finishPage:nil file:file error:nil];
}
- (void)URLSession:(NSURLSession*)session task:(NSURLSessionTask*)task didCompleteWithError:(NSError*)error {
    if(_finished)return;
    if(error||!_catalog){
        [self finishPage:nil file:nil error:@"The GIF request could not be completed."];return;
    }
    NSMutableData *out=[NSMutableData dataWithLength:65536];
    uint32_t written=0;
    int32_t rc=zfl_core_giphy_page(_payload.bytes,(uint32_t)_payload.length,_offset,out.mutableBytes,(uint32_t)out.length,&written);
    if(rc==0&&written<=out.length){
        out.length=written;
        id page=[NSJSONSerialization JSONObjectWithData:out options:0 error:NULL];
        if([page isKindOfClass:[NSDictionary class]]){[self finishPage:page file:nil error:nil];return;}
    }
    [self finishPage:nil file:nil error:@"The GIF catalog could not be read."];
}
@end

@implementation ZFLGifPreview {
    NSURL *_file;
    AVURLAsset *_asset;
    AVPlayer *_player;
    AVPlayerLayer *_layer;
    BOOL _canPlay;
}
- (instancetype)initWithFile:(NSURL *)file title:(NSString *)title {
    if((self=[super init])){_file=file;self.title=title.length?title:@"GIF";}
    return self;
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor=UIColor.blackColor;
    self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc] initWithTitle:@"Send GIF"
        style:UIBarButtonItemStyleDone target:self action:@selector(send)];
    self.navigationItem.rightBarButtonItem.enabled=NO;
    AVURLAsset *asset=_asset=[AVURLAsset URLAssetWithURL:_file options:nil];
    __weak ZFLGifPreview *weakSelf=self;
    [asset loadValuesAsynchronouslyForKeys:@[@"tracks",@"duration"] completionHandler:^{
        BOOL loaded=[asset statusOfValueForKey:@"tracks" error:NULL]==AVKeyValueStatusLoaded&&
                    [asset statusOfValueForKey:@"duration" error:NULL]==AVKeyValueStatusLoaded;
        AVAssetTrack *track=loaded?[asset tracksWithMediaType:AVMediaTypeVideo].firstObject:nil;
        CGSize size=track.naturalSize;
        double seconds=loaded?CMTimeGetSeconds(asset.duration):0;
        BOOL playable=track&&isfinite(seconds)&&seconds>0&&seconds<=30&&
            size.width>0&&size.height>0&&size.width<=480&&size.height<=480;
        dispatch_async(dispatch_get_main_queue(),^{
            if(playable)[weakSelf preparePlayer:asset];
            else [weakSelf showUnavailable];
        });
    }];
}
- (void)showUnavailable {
    if(!_file)return;
    UILabel *label=[[UILabel alloc] initWithFrame:CGRectInset(self.view.bounds,16,16)];
    label.autoresizingMask=UIViewAutoresizingFlexibleWidth|UIViewAutoresizingFlexibleHeight;
    label.text=@"This GIF cannot be played on this device.";
    label.textColor=UIColor.whiteColor;label.numberOfLines=0;label.textAlignment=NSTextAlignmentCenter;
    [self.view addSubview:label];
}
- (void)preparePlayer:(AVAsset*)asset {
    if(!_file)return;
    _player=[AVPlayer playerWithPlayerItem:[AVPlayerItem playerItemWithAsset:asset]];
    _player.muted=YES;
    _layer=[AVPlayerLayer playerLayerWithPlayer:_player];
    _layer.videoGravity=AVLayerVideoGravityResizeAspect;
    _layer.frame=self.view.bounds;
    [self.view.layer addSublayer:_layer];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(loop:) name:AVPlayerItemDidPlayToEndTimeNotification object:_player.currentItem];
    _canPlay=YES;
    self.navigationItem.rightBarButtonItem.enabled=YES;
    if(self.view.window)[_player play];
}
- (void)viewDidLayoutSubviews { [super viewDidLayoutSubviews];_layer.frame=self.view.bounds; }
- (void)viewDidAppear:(BOOL)animated { [super viewDidAppear:animated];if(_canPlay)[_player play]; }
- (void)viewWillDisappear:(BOOL)animated { [super viewWillDisappear:animated];[_player pause]; }
- (void)loop:(NSNotification*)note { if(self.view.window&&_canPlay){[_player seekToTime:kCMTimeZero];[_player play];} }
- (void)send {
    if(_canPlay&&_file&&self.sendFile){[_player pause];self.sendFile(_file);}
}
- (void)stopPreview {
    _canPlay=NO;
    [_asset cancelLoading];_asset=nil;
    [_player pause];[_player replaceCurrentItemWithPlayerItem:nil];
    [_layer removeFromSuperlayer];_layer=nil;
    self.navigationItem.rightBarButtonItem.enabled=NO;
    if(_file){unlink(_file.fileSystemRepresentation);rmdir(_file.URLByDeletingLastPathComponent.fileSystemRepresentation);_file=nil;}
}
- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
    [_player pause];
    if(_file){unlink(_file.fileSystemRepresentation);rmdir(_file.URLByDeletingLastPathComponent.fileSystemRepresentation);}
}
@end
