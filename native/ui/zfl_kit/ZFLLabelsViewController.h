#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLLabelsViewController;

@protocol ZFLLabelsDelegate <NSObject>
- (void)labelsViewController:(ZFLLabelsViewController *)vc didUpdateCatalog:(NSArray<NSDictionary *> *)catalog;
- (void)labelsViewController:(ZFLLabelsViewController *)vc didToggleLabelId:(NSString *)labelId assigned:(BOOL)assigned forDialog:(nullable NSString *)dialog;
@end

/// Manages up to 20 local chat labels and toggles labels assigned to the active chat.
@interface ZFLLabelsViewController : UITableViewController

@property (nonatomic, weak, nullable) id<ZFLLabelsDelegate> delegate;
@property (nonatomic, copy, nullable) NSString *targetDialog;
@property (nonatomic, copy) NSArray<NSDictionary *> *catalog;
@property (nonatomic, copy) NSSet<NSString *> *assignedLabelIds;

@end

NS_ASSUME_NONNULL_END
