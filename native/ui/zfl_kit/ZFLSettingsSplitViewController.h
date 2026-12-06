#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

/// Searchable 8-Section Settings Controller w/ 640pt readable iPad column (TASK-0035 / VIS-0065).
@interface ZFLSettingsSplitViewController : UIViewController <UITableViewDataSource, UITableViewDelegate, UISearchBarDelegate>

@property (nonatomic, copy, nullable) void (^onSelectSettingId)(NSString *settingId);
- (void)reloadCatalog;

@end

NS_ASSUME_NONNULL_END
