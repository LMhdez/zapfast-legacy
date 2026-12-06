#import <UIKit/UIKit.h>
#import "ZFLDesignTokens.h"

NS_ASSUME_NONNULL_BEGIN

@class ZFLSettingsDetailViewController;

@protocol ZFLSettingsDetailDelegate <NSObject>
- (void)settingsDetail:(ZFLSettingsDetailViewController *)vc didSelectBuiltInTheme:(ZFLBuiltInTheme)theme;
- (void)settingsDetail:(ZFLSettingsDetailViewController *)vc didApplyCustomThemeJSON:(NSString *)customJSON;
- (void)settingsDetail:(ZFLSettingsDetailViewController *)vc didSetCompactDensity:(BOOL)compact;
- (void)settingsDetail:(ZFLSettingsDetailViewController *)vc didSelectWallpaperName:(NSString *)wallpaperName;
- (void)settingsDetail:(ZFLSettingsDetailViewController *)vc didSetNotificationsEnabled:(BOOL)enabled preview:(BOOL)preview;
- (void)settingsDetail:(ZFLSettingsDetailViewController *)vc didSetAutoReconnect:(BOOL)autoReconnect;
- (void)settingsDetail:(ZFLSettingsDetailViewController *)vc didUpdatePrivacyCategory:(NSString *)category value:(NSString *)value;
- (void)settingsDetailDidRequestBlockedContacts:(ZFLSettingsDetailViewController *)vc;
- (void)settingsDetailDidRequestAppLockSettings:(ZFLSettingsDetailViewController *)vc;
- (void)settingsDetailDidRequestExportChatsZip:(ZFLSettingsDetailViewController *)vc;
- (void)settingsDetailDidRequestExportSettingsJson:(ZFLSettingsDetailViewController *)vc;
- (void)settingsDetailDidRequestClearCache:(ZFLSettingsDetailViewController *)vc;
- (void)settingsDetailDidRequestEditGiphyKey:(ZFLSettingsDetailViewController *)vc;
- (void)settingsDetailDidRequestConfigureProxy:(ZFLSettingsDetailViewController *)vc;
- (void)settingsDetailDidRequestAccountManagement:(ZFLSettingsDetailViewController *)vc;
- (void)settingsDetailDidRequestTechnicalDiagnostics:(ZFLSettingsDetailViewController *)vc;
@optional
- (void)settingsDetailDidRequestRefreshPrivacy:(ZFLSettingsDetailViewController *)vc;
- (void)settingsDetailDidRequestChatLockSettings:(ZFLSettingsDetailViewController *)vc;
@end

/// Authoritative detail controller for the unified Settings destination (A14-001 / A14-006 / A14-008).
@interface ZFLSettingsDetailViewController : UITableViewController

@property (nonatomic, weak, nullable) id<ZFLSettingsDetailDelegate> delegate;
@property (nonatomic, copy) NSString *selectedSettingId;
@property (nonatomic, copy) NSDictionary *snapshotState;

- (void)showSettingId:(NSString *)settingId snapshotState:(NSDictionary *)snapshotState;
- (void)applyTheme;

@end

NS_ASSUME_NONNULL_END
