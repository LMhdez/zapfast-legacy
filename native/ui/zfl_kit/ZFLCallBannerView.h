#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLCallBannerView;

@protocol ZFLCallBannerDelegate <NSObject>
- (void)callBannerDidTapReturnToCall:(ZFLCallBannerView *)banner;
- (void)callBannerDidTapHangup:(ZFLCallBannerView *)banner;
@end

/// Minimized floating/docked Call Strip shown across chats when an active call is minimized (TASK-0032).
@interface ZFLCallBannerView : UIView

@property (nonatomic, weak, nullable) id<ZFLCallBannerDelegate> delegate;

- (void)updateWithTitle:(NSString *)title subtitle:(NSString *)subtitle;
- (void)reloadTheme;

@end

NS_ASSUME_NONNULL_END
