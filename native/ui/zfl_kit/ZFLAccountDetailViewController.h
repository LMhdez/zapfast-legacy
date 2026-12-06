#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLAccountDetailViewController;

@protocol ZFLAccountDetailDelegate <NSObject>
- (NSDictionary *)accountDetailSnapshot;
- (void)accountDetailDidRequestReconnect:(ZFLAccountDetailViewController *)vc direct:(BOOL)direct autoConnect:(BOOL)autoConnect;
- (void)accountDetailDidRequestDisconnect:(ZFLAccountDetailViewController *)vc;
- (void)accountDetailDidRequestOpenLinking:(ZFLAccountDetailViewController *)vc;
- (void)accountDetailDidRequestQuarantineReset:(ZFLAccountDetailViewController *)vc;
- (void)accountDetailDidRequestUnlinkDevice:(ZFLAccountDetailViewController *)vc;
- (void)accountDetailDidRequestAccountSwitcher:(ZFLAccountDetailViewController *)vc sourceView:(UIView *)sourceView;
- (void)accountDetail:(ZFLAccountDetailViewController *)vc didUpdateDirectConsent:(BOOL)direct autoConnect:(BOOL)autoConnect;
@end

/// Integrated product Account & Session Recovery controller (A14-006).
/// Exposes Reconnect/Disconnect for linked sessions, Quarantine & Reset for corrupt/unlinked sessions,
/// and Linking Wizard only for unlinked accounts. Never shows technical diagnostics.
@interface ZFLAccountDetailViewController : UIViewController

@property (nonatomic, weak, nullable) id<ZFLAccountDetailDelegate> delegate;

- (void)reloadState;

@end

NS_ASSUME_NONNULL_END
