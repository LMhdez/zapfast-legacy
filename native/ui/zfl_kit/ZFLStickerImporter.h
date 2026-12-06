#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

/// Autonomous .wastickers/WebP/Photo sticker pack importer, metadata cleaner, and indexed library searcher (TASK-0029).
@interface ZFLStickerImporter : NSObject

/// Imports a selected .webp, .png/.jpg image, or .wastickers pack directory into the per-account sticker packs directory
/// without desktop IPC, validating file limits and returning structured entry dictionaries.
+ (nullable NSDictionary *)importStickerAtURL:(NSURL *)sourceURL
                             intoPacksRoot:(NSString *)packsRoot
                                    emojis:(nullable NSString *)rawEmojis
                                     error:(NSError **)error;

/// Searches recent/favorites/packs stickers using zfl_core_sticker_search_json (emoji + English shortcode + accent-folded pack name).
+ (NSArray<NSDictionary *> *)searchStickersWithQuery:(NSString *)query
                                             entries:(NSArray<NSDictionary *> *)entries
                                           packsRoot:(nullable NSString *)packsRoot;

@end

NS_ASSUME_NONNULL_END
