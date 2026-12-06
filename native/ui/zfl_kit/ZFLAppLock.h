#import <UIKit/UIKit.h>

@interface ZFLAppLock : NSObject
@property(nonatomic, readonly, getter=isBlockingContent) BOOL blockingContent;
@property(nonatomic, readonly, getter=isConfigured) BOOL configured;
@property(nonatomic, copy) void (^onLock)(void);
@property(nonatomic, copy) void (^onUnlock)(void);
@property(nonatomic, copy) BOOL (^requestConfirmedUnlink)(void);
- (void)attachToWindow:(UIWindow *)window;
- (BOOL)lockIfConfigured;
- (void)presentSettingsFrom:(UIViewController *)presenter;
- (void)confirmedUnlinkFinished:(BOOL)success;
@end
