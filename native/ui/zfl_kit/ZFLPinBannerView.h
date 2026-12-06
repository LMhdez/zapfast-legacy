#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLPinBannerView;

@protocol ZFLPinBannerViewDelegate <NSObject>
- (void)pinBanner:(ZFLPinBannerView *)banner didTapJumpToMessageId:(NSString *)messageId;
- (void)pinBanner:(ZFLPinBannerView *)banner didRequestUnpinMessageId:(NSString *)messageId;
@end

/// Compact themed top banner cycling up to 3 pinned messages inside an active chat.
@interface ZFLPinBannerView : UIView

@property (nonatomic, weak, nullable) id<ZFLPinBannerViewDelegate> delegate;
@property (nonatomic, copy, readonly) NSArray<NSString *> *pinnedIds;
@property (nonatomic, assign, readonly) NSUInteger activeIndex;
@property (nonatomic, copy, readonly, nullable) NSString *activeMessageId;

- (void)setPinnedIds:(NSArray<NSString *> *)pinnedIds previews:(NSDictionary<NSString *, NSString *> *)previews activeIndex:(NSUInteger)activeIndex;
- (void)reloadTheme;

@end

NS_ASSUME_NONNULL_END
