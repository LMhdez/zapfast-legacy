#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLStagingStripView;

@protocol ZFLStagingStripDelegate <NSObject>
- (void)stagingStrip:(ZFLStagingStripView *)strip didTapRemoveAtIndex:(NSUInteger)index;
- (void)stagingStrip:(ZFLStagingStripView *)strip didTapEditAtIndex:(NSUInteger)index;
- (void)stagingStripDidTapSendAll:(ZFLStagingStripView *)strip;
@end

/// Inline horizontal staging strip above the composer for photos, videos, and documents (TASK-0027).
@interface ZFLStagingStripView : UIView

@property (nonatomic, weak, nullable) id<ZFLStagingStripDelegate> delegate;

/// Each item dictionary: {"id": NSString, "title": NSString, "kind": "photo"|"video"|"file", "image": UIImage (optional)}.
- (void)setStagedItems:(NSArray<NSDictionary *> *)items;
- (void)reloadTheme;

@end

NS_ASSUME_NONNULL_END
