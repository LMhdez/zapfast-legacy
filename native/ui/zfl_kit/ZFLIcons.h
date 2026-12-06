#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

typedef NS_ENUM(NSInteger, ZFLIconKind) {
    ZFLIconChats = 0,
    ZFLIconCalls,
    ZFLIconStarred,
    ZFLIconArchived,
    ZFLIconLocked,
    ZFLIconSettings,
    ZFLIconAccount,
    ZFLIconSearch,
    ZFLIconPin,
    ZFLIconMute,
    ZFLIconTrash,
    ZFLIconForward,
    ZFLIconReply,
    ZFLIconEdit,
    ZFLIconCopy,
    ZFLIconCamera,
    ZFLIconMic,
    ZFLIconAttach,
    ZFLIconEmoji,
    ZFLIconSticker,
    ZFLIconGif,
    ZFLIconPoll,
    ZFLIconLocation,
    ZFLIconContact,
    ZFLIconDocument,
    ZFLIconSend,
    ZFLIconClockPending,
    ZFLIconCheckSingle,
    ZFLIconCheckDouble,
    ZFLIconPhone,
    ZFLIconVideo,
    ZFLIconBack,
    ZFLIconMore,
    ZFLIconChevronRight,
    ZFLIconQR,
};

typedef NS_ENUM(NSInteger, ZFLReceiptVisualState) {
    ZFLReceiptVisualNone = 0,
    ZFLReceiptVisualPending = 1,
    ZFLReceiptVisualSent = 2,
    ZFLReceiptVisualDelivered = 3,
    ZFLReceiptVisualRead = 4,
    ZFLReceiptVisualPlayed = 5,
};

@interface ZFLIcons : NSObject

+ (UIImage *)imageForIcon:(ZFLIconKind)kind size:(CGFloat)size color:(UIColor *)color;
+ (nullable UIImage *)receiptTickImageForState:(ZFLReceiptVisualState)state
                                    normalTint:(UIColor *)normalTint
                                      readTint:(UIColor *)readTint;
+ (UIImage *)qrCodeImageFromMatrixJSON:(NSArray<NSArray<NSNumber *> *> *)rows
                             dimension:(CGFloat)dimension
                               darkHex:(UIColor *)darkColor
                              lightHex:(UIColor *)lightColor;

@end

NS_ASSUME_NONNULL_END
