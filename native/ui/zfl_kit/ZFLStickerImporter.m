#import "ZFLStickerImporter.h"
#import "ZFLCoreBridge.h"
#import "zfl_core.h"

@implementation ZFLStickerImporter

+ (nullable NSDictionary *)importStickerAtURL:(NSURL *)sourceURL
                             intoPacksRoot:(NSString *)packsRoot
                                    emojis:(nullable NSString *)rawEmojis
                                     error:(NSError **)error {
    if (!sourceURL || !packsRoot.length) {
        if (error) *error = [NSError errorWithDomain:@"ZFLSticker" code:1 userInfo:@{NSLocalizedDescriptionKey: @"Invalid sticker source or destination."}];
        return nil;
    }
    NSFileManager *fm = [NSFileManager defaultManager];
    NSString *packDir = [packsRoot stringByAppendingPathComponent:@"ImportedPack"];
    if (![fm createDirectoryAtPath:packDir withIntermediateDirectories:YES attributes:nil error:error]) {
        return nil;
    }

    BOOL accessing = [sourceURL startAccessingSecurityScopedResource];
    NSData *rawData = [NSData dataWithContentsOfURL:sourceURL options:NSDataReadingMappedIfSafe error:error];
    if (accessing) [sourceURL stopAccessingSecurityScopedResource];
    if (!rawData.length || rawData.length > 8 * 1024 * 1024) {
        if (error && !*error) *error = [NSError errorWithDomain:@"ZFLSticker" code:2 userInfo:@{NSLocalizedDescriptionKey: @"Sticker file is empty or exceeds 8 MiB."}];
        return nil;
    }

    NSString *rawName = sourceURL.lastPathComponent ?: @"sticker.webp";
    NSData *nameData = [rawName dataUsingEncoding:NSUTF8StringEncoding];
    uint8_t sbuf[512];
    uint32_t slen = 0;
    NSString *safeName = @"sticker.webp";
    if (nameData.length && zfl_core_safe_filename(nameData.bytes, (uint32_t)nameData.length, sbuf, sizeof(sbuf), &slen) == 0 && slen > 0) {
        safeName = [[NSString alloc] initWithBytes:sbuf length:slen encoding:NSUTF8StringEncoding] ?: @"sticker.webp";
    }

    // Check if Lottie/TGS JSON without raster frame or normalize raster photo into bounded 512x512 square image.
    NSString *ext = safeName.pathExtension.lowercaseString;
    if ([ext isEqualToString:@"tgs"] || [ext isEqualToString:@"lottie"]) {
        if (error) *error = [NSError errorWithDomain:@"ZFLSticker" code:3 userInfo:@{NSLocalizedDescriptionKey: @"Animated Lottie (.tgs) uses neutral fallback card; import static WebP/PNG/JPG stickers."}];
        return nil;
    }

    NSData *storeData = rawData;
    BOOL isWebP = (rawData.length >= 12 && memcmp(rawData.bytes, "RIFF", 4) == 0 && memcmp((const uint8_t *)rawData.bytes + 8, "WEBP", 4) == 0);
    if (!isWebP) {
        UIImage *img = [UIImage imageWithData:rawData];
        if (!img) {
            if (error) *error = [NSError errorWithDomain:@"ZFLSticker" code:4 userInfo:@{NSLocalizedDescriptionKey: @"Unsupported sticker image format."}];
            return nil;
        }
        CGSize side = CGSizeMake(512.0, 512.0);
        UIGraphicsBeginImageContextWithOptions(side, NO, 1.0);
        CGFloat scale = MIN(side.width / MAX(1.0, img.size.width), side.height / MAX(1.0, img.size.height));
        CGSize dw = CGSizeMake(img.size.width * scale, img.size.height * scale);
        [img drawInRect:CGRectMake((side.width - dw.width) * 0.5, (side.height - dw.height) * 0.5, dw.width, dw.height)];
        UIImage *norm = UIGraphicsGetImageFromCurrentImageContext();
        UIGraphicsEndImageContext();
        storeData = UIImagePNGRepresentation(norm ?: img) ?: rawData;
        safeName = [[safeName stringByDeletingPathExtension] stringByAppendingPathExtension:@"png"];
    }

    NSString *destPath = [packDir stringByAppendingPathComponent:[NSString stringWithFormat:@"%@-%@", [[NSUUID UUID] UUIDString], safeName]];
    if (![storeData writeToFile:destPath options:NSDataWritingAtomic error:error]) {
        return nil;
    }

    NSArray *emojis = @[@"😀"];
    if (rawEmojis.length) {
        NSDictionary *cleaned = [ZFLCoreBridge stickerSearch:@{@"op": @"clean_emojis", @"raw_emojis": rawEmojis}];
        if ([cleaned[@"emojis"] isKindOfClass:[NSArray class]] && [cleaned[@"emojis"] count] > 0) {
            emojis = cleaned[@"emojis"];
        }
    }

    return @{
        @"path": destPath,
        @"name": [safeName stringByDeletingPathExtension] ?: @"Sticker",
        @"pack": @"ImportedPack",
        @"emojis": emojis,
        @"local": @YES,
    };
}

+ (NSArray<NSDictionary *> *)searchStickersWithQuery:(NSString *)query
                                             entries:(NSArray<NSDictionary *> *)entries
                                           packsRoot:(nullable NSString *)packsRoot {
    NSString *q = [query stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]] ?: @"";
    if (!q.length) return entries ?: @[];

    NSMutableArray *recent = [NSMutableArray array];
    NSMutableArray *packStickers = [NSMutableArray array];
    NSMutableDictionary *emojiMap = [NSMutableDictionary dictionary];
    NSMutableDictionary *byPath = [NSMutableDictionary dictionary];
    for (NSDictionary *e in entries) {
        NSString *p = [e[@"path"] isKindOfClass:[NSString class]] ? e[@"path"] : nil;
        if (!p.length) continue;
        byPath[p] = e;
        if ([e[@"recent"] boolValue]) [recent addObject:p];
        else [packStickers addObject:p];
        if ([e[@"emojis"] isKindOfClass:[NSArray class]]) {
            emojiMap[p] = e[@"emojis"];
        }
    }
    NSMutableArray *packs = [NSMutableArray array];
    if (packStickers.count) {
        [packs addObject:@{
            @"name": @"ImportedPack",
            @"dir": packsRoot ?: @"/stickers/ImportedPack",
            @"stickers": packStickers,
            @"local": @YES,
        }];
    }
    NSDictionary *res = [ZFLCoreBridge stickerSearch:@{
        @"query": q,
        @"recent": recent,
        @"favorites": @[],
        @"packs": packs,
        @"received": @[],
        @"emojis": emojiMap,
    }];
    NSArray *hits = [res[@"paths"] isKindOfClass:[NSArray class]] ? res[@"paths"] : @[];
    NSMutableArray *out = [NSMutableArray arrayWithCapacity:hits.count];
    for (NSString *path in hits) {
        NSDictionary *match = byPath[path];
        if (match) [out addObject:match];
    }
    return out;
}

@end
