#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

/// Fullscreen pinch-zoom media viewer with bottom thumbnail filmstrip and Save/Share button (TASK-0027).
@interface ZFLMediaViewerController : UIViewController

/// Array of dictionaries: {"image": UIImage (optional), "path": NSString (optional), "caption": NSString (optional)}.
- (instancetype)initWithItems:(NSArray<NSDictionary *> *)items initialIndex:(NSUInteger)index;

@end

NS_ASSUME_NONNULL_END
