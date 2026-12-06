#import "ZFLCoreBridge.h"
#import "zfl_core.h"

typedef int32_t (*ZFLCoreJSONBridgeFn)(const uint8_t *, uint32_t, uint8_t *, uint32_t, uint32_t *);

static NSDictionary *_Nullable ZFLInvokeJSONFn(ZFLCoreJSONBridgeFn fn, NSData *inputData) {
    if (!fn || !inputData.length) return nil;
    uint32_t cap = 8192;
    uint8_t stackBuf[8192];
    uint32_t written = 0;
    int32_t rc = fn((const uint8_t *)inputData.bytes, (uint32_t)inputData.length, stackBuf, cap, &written);
    NSData *outData = nil;
    if (rc == 0 && written > 0 && written <= cap) {
        outData = [NSData dataWithBytes:stackBuf length:written];
    } else if (rc == 2 && written > 0 && written <= (4u * 1024u * 1024u)) {
        NSMutableData *dyn = [NSMutableData dataWithLength:written];
        uint32_t written2 = 0;
        if (fn((const uint8_t *)inputData.bytes, (uint32_t)inputData.length, dyn.mutableBytes, written, &written2) == 0 && written2 > 0) {
            dyn.length = written2;
            outData = dyn;
        }
    }
    if (!outData.length) return nil;
    id obj = [NSJSONSerialization JSONObjectWithData:outData options:0 error:nil];
    return [obj isKindOfClass:[NSDictionary class]] ? obj : nil;
}

static NSDictionary *_Nullable ZFLCallDict(ZFLCoreJSONBridgeFn fn, NSDictionary *payload) {
    if (!payload) return nil;
    NSData *inData = [NSJSONSerialization dataWithJSONObject:payload options:0 error:nil];
    if (!inData) return nil;
    return ZFLInvokeJSONFn(fn, inData);
}

@implementation ZFLCoreBridge

+ (nullable NSDictionary *)filterChats:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_filter_chats_json, payload);
}

+ (nullable NSDictionary *)labelCatalogOp:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_label_catalog_op_json, payload);
}

+ (nullable NSDictionary *)pinBannerOp:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_pin_banner_op_json, payload);
}

+ (nullable NSDictionary *)calendarIndex:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_build_calendar_index_json, payload);
}

+ (nullable NSDictionary *)formatTranscript:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_format_transcript_json, payload);
}

+ (nullable NSDictionary *)mentionsRewrite:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_mentions_rewrite_json, payload);
}

+ (nullable NSDictionary *)buildPoll:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_poll_creation_json, payload);
}

+ (nullable NSDictionary *)layoutAlbum:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_layout_album_json, payload);
}

+ (nullable NSDictionary *)cropImageState:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_crop_image_state_json, payload);
}

+ (nullable NSDictionary *)stickerSearch:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_sticker_search_json, payload);
}

+ (nullable NSDictionary *)videoRateStep:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_video_rate_step_json, payload);
}

+ (nullable NSDictionary *)memoryBudgetCheck:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_memory_budget_check_json, payload);
}

+ (nullable NSDictionary *)privacySnapshotOp:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_privacy_snapshot_json, payload);
}

+ (nullable NSDictionary *)settingsMigrationOp:(NSDictionary *)payload {
    return ZFLCallDict(zfl_core_settings_migration_json, payload);
}

+ (nullable NSDictionary *)resolveTarget:(NSString *)target {
    if (!target.length) return nil;
    NSData *d = [target dataUsingEncoding:NSUTF8StringEncoding];
    return ZFLInvokeJSONFn(zfl_core_resolve_target_json, d);
}

+ (nullable NSDictionary *)parseVCard:(NSString *)vcardText {
    if (!vcardText.length) return nil;
    NSData *d = [vcardText dataUsingEncoding:NSUTF8StringEncoding];
    return ZFLInvokeJSONFn(zfl_core_parse_vcard_json, d);
}

+ (NSCache *)avatarCache {
    static NSCache *cache = nil;
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{
        cache = [[NSCache alloc] init];
        cache.countLimit = 48;
        cache.totalCostLimit = 8 * 1024 * 1024;
    });
    return cache;
}

+ (void)loadAvatarForURLString:(nullable NSString *)urlString completion:(void (^)(UIImage *_Nullable image))completion {
    if (!urlString.length) {
        if (completion) completion(nil);
        return;
    }
    NSData *ud = [urlString dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t sbuf[2048];
    uint32_t slen = 0;
    if (zfl_core_sanitize_link_preview_url(ud.bytes, (uint32_t)ud.length, sbuf, sizeof(sbuf), &slen) != 0 || slen == 0) {
        if (completion) completion(nil);
        return;
    }
    NSString *safeStr = [[NSString alloc] initWithBytes:sbuf length:slen encoding:NSUTF8StringEncoding];
    NSURL *url = safeStr.length ? [NSURL URLWithString:safeStr] : nil;
    if (!url) {
        if (completion) completion(nil);
        return;
    }
    NSCache *cache = [self avatarCache];
    UIImage *cached = [cache objectForKey:safeStr];
    if (cached) {
        if (completion) completion(cached);
        return;
    }
    static NSURLSession *avatarSession = nil;
    static dispatch_once_t sOnce;
    dispatch_once(&sOnce, ^{
        NSURLSessionConfiguration *cfg = [NSURLSessionConfiguration ephemeralSessionConfiguration];
        cfg.timeoutIntervalForRequest = 10.0;
        cfg.URLCache = nil;
        avatarSession = [NSURLSession sessionWithConfiguration:cfg];
    });
    [[avatarSession dataTaskWithURL:url completionHandler:^(NSData *data, NSURLResponse *resp, NSError *err) {
        (void)resp;
        UIImage *img = nil;
        if (!err && data.length > 0 && data.length <= (2u * 1024u * 1024u)) {
            UIImage *raw = [UIImage imageWithData:data];
            if (raw && raw.size.width > 0 && raw.size.height > 0) {
                // Downscale large remote avatars to 128pt max for A5 512 MB RAM budget.
                CGFloat maxSide = 128.0;
                if (raw.size.width > maxSide || raw.size.height > maxSide) {
                    CGSize target = CGSizeMake(maxSide, maxSide);
                    UIGraphicsBeginImageContextWithOptions(target, NO, 1.0);
                    [raw drawInRect:CGRectMake(0, 0, target.width, target.height)];
                    img = UIGraphicsGetImageFromCurrentImageContext();
                    UIGraphicsEndImageContext();
                } else {
                    img = raw;
                }
                if (img) {
                    NSUInteger cost = (NSUInteger)(img.size.width * img.size.height * 4.0);
                    [cache setObject:img forKey:safeStr cost:cost];
                }
            }
        }
        dispatch_async(dispatch_get_main_queue(), ^{
            if (completion) completion(img);
        });
    }] resume];
}

+ (void)purgeMemoryCaches {
    [[self avatarCache] removeAllObjects];
}

@end
