#import <UIKit/UIKit.h>
#import "ZFLNavigationRailView.h"

NS_ASSUME_NONNULL_BEGIN

/// Responsive 3-Pane (Landscape >= 620pt: 52pt Rail + 300..520pt Master + Fluid Detail)
/// and 1-Pane (Portrait / Narrow: pushed navigation + compact bottom bar) iPad root shell (TASK-0012).
@interface ZFLSplitViewController : UIViewController <ZFLNavigationRailDelegate>

@property (nonatomic, strong, readonly) ZFLNavigationRailView *navigationRail;
@property (nonatomic, assign, readonly, getter=isCompactSidebar) BOOL compactSidebar;
@property (nonatomic, assign) CGFloat masterWidth;

- (instancetype)initWithMasterViewController:(UIViewController *)master
                        detailViewController:(UIViewController *)detail;
- (void)setMasterViewController:(UIViewController *)master;
- (void)setDetailViewController:(UIViewController *)detail animated:(BOOL)animated;
- (void)setCompactSidebar:(BOOL)compact animated:(BOOL)animated;

@end

NS_ASSUME_NONNULL_END
