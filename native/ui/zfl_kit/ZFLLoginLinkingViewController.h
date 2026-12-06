#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

typedef NS_ENUM(NSInteger, ZFLLinkingMode) {
    ZFLLinkingModeQR = 0,
    ZFLLinkingModePhoneCode = 1,
};

@class ZFLLoginLinkingViewController;

@protocol ZFLLoginLinkingDelegate <NSObject>
- (void)loginLinking:(ZFLLoginLinkingViewController *)vc didRequestPhoneCodeForNumber:(NSString *)e164;
- (void)loginLinkingDidRequestRefreshQR:(ZFLLoginLinkingViewController *)vc;
- (void)loginLinkingDidRequestStartOver:(ZFLLoginLinkingViewController *)vc;
@end

/// Dedicated Login & Companion Linking UIKit Card matching SHOT-05/06 (TASK-0014 / SMOKE-05 UX).
@interface ZFLLoginLinkingViewController : UIViewController

@property (nonatomic, weak, nullable) id<ZFLLoginLinkingDelegate> delegate;
@property (nonatomic, assign) ZFLLinkingMode mode;

- (void)displayQRMatrix:(NSArray<NSArray<NSNumber *> *> *)matrix statusText:(NSString *)statusText;
- (void)displayPhonePairingCode:(NSString *)eightCharCode statusText:(NSString *)statusText;
- (void)displaySyncProgress:(float)fraction label:(NSString *)label;
- (void)displayErrorMessage:(NSString *)friendlyMessage;
- (void)configureAccountContextTitle:(nullable NSString *)title subtitle:(nullable NSString *)subtitle cancelTitle:(nullable NSString *)cancelTitle;

@end

NS_ASSUME_NONNULL_END
