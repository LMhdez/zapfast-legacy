#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@interface ZFLCoreBridge : NSObject

+ (nullable NSDictionary *)filterChats:(NSDictionary *)payload;
+ (nullable NSDictionary *)labelCatalogOp:(NSDictionary *)payload;
+ (nullable NSDictionary *)pinBannerOp:(NSDictionary *)payload;
+ (nullable NSDictionary *)calendarIndex:(NSDictionary *)payload;
+ (nullable NSDictionary *)formatTranscript:(NSDictionary *)payload;
+ (nullable NSDictionary *)mentionsRewrite:(NSDictionary *)payload;
+ (nullable NSDictionary *)buildPoll:(NSDictionary *)payload;
+ (nullable NSDictionary *)layoutAlbum:(NSDictionary *)payload;
+ (nullable NSDictionary *)cropImageState:(NSDictionary *)payload;
+ (nullable NSDictionary *)stickerSearch:(NSDictionary *)payload;
+ (nullable NSDictionary *)videoRateStep:(NSDictionary *)payload;
+ (nullable NSDictionary *)memoryBudgetCheck:(NSDictionary *)payload;
+ (nullable NSDictionary *)privacySnapshotOp:(NSDictionary *)payload;
+ (nullable NSDictionary *)settingsMigrationOp:(NSDictionary *)payload;
+ (nullable NSDictionary *)resolveTarget:(NSString *)target;
+ (nullable NSDictionary *)parseVCard:(NSString *)vcardText;

/// Shared bounded avatar image cache (capped at 48 entries / ~8 MB for iPad2,4 512 MB RAM budget).
+ (NSCache *)avatarCache;
+ (void)loadAvatarForURLString:(nullable NSString *)urlString completion:(void (^)(UIImage *_Nullable image))completion;
+ (void)purgeMemoryCaches;

@end

NS_ASSUME_NONNULL_END
