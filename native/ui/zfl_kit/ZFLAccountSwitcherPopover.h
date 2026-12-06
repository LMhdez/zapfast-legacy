#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@interface ZFLAccountSummaryItem : NSObject
@property (nonatomic, copy) NSString *accountId;
@property (nonatomic, copy) NSString *displayName;
@property (nonatomic, copy, nullable) NSString *subtitle;
@property (nonatomic, assign, getter=isActive) BOOL active;
@property (nonatomic, assign, getter=isConnected) BOOL connected;
@property (nonatomic, assign) NSUInteger unreadCount;
@end

@class ZFLAccountSwitcherPopover;

@protocol ZFLAccountSwitcherDelegate <NSObject>
- (void)accountSwitcher:(ZFLAccountSwitcherPopover *)vc didSelectAccountId:(NSString *)accountId;
- (void)accountSwitcherDidRequestAddAccount:(ZFLAccountSwitcherPopover *)vc;
@optional
- (void)accountSwitcherDidRequestManageActiveAccount:(ZFLAccountSwitcherPopover *)vc;
@end

/// 280pt Multi-Account Switcher Popover (TASK-0008 / VIS-0005).
@interface ZFLAccountSwitcherPopover : UITableViewController

@property (nonatomic, weak, nullable) id<ZFLAccountSwitcherDelegate> delegate;
- (void)updateAccounts:(NSArray<ZFLAccountSummaryItem *> *)accounts;

@end

NS_ASSUME_NONNULL_END
