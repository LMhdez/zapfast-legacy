#import "ZFLSettingsDetailViewController.h"
#import "ZFLCoreBridge.h"

@implementation ZFLSettingsDetailViewController {
    NSArray<NSDictionary *> *_sections;
}

- (instancetype)init {
    self = [super initWithStyle:UITableViewStyleGrouped];
    if (self) {
        _selectedSettingId = @"themes";
        _snapshotState = @{};
        _sections = @[];
    }
    return self;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.tableView.tableFooterView = [[UIView alloc] initWithFrame:CGRectZero];
    [self rebuildRows];
    [self applyTheme];
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(applyTheme)
                                                 name:ZFLThemeDidChangeNotification
                                               object:nil];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.windowColor;
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    [[ZFLThemeManager sharedManager] applyThemeToTableView:self.tableView grouped:YES empty:(_sections.count == 0)];
    [self.tableView reloadData];
}

- (void)showSettingId:(NSString *)settingId snapshotState:(NSDictionary *)snapshotState {
    _selectedSettingId = settingId.length > 0 ? [settingId copy] : @"themes";
    _snapshotState = [snapshotState copy] ?: @{};
    [self rebuildRows];
    [self.tableView reloadData];
}

- (void)rebuildRows {
    NSString *sid = _selectedSettingId ?: @"themes";
    NSDictionary *state = _snapshotState ?: @{};
    ZFLThemePalette *currentPalette = [ZFLThemeManager sharedManager].currentPalette;
    BOOL compact = [state[@"compact"] boolValue];
    BOOL notifOn = state[@"notificationsEnabled"] ? [state[@"notificationsEnabled"] boolValue] : YES;
    BOOL notifPreview = state[@"notificationsPreview"] ? [state[@"notificationsPreview"] boolValue] : YES;
    BOOL autoReconnect = state[@"autoReconnect"] ? [state[@"autoReconnect"] boolValue] : YES;
    NSDictionary *privacy = [state[@"privacy"] isKindOfClass:[NSDictionary class]] ? state[@"privacy"] : @{};
    NSMutableArray<NSDictionary *> *secs = [NSMutableArray array];

    if ([sid isEqualToString:@"profile"]) {
        self.title = @"Account & Profile";
        NSString *acctName = state[@"accountName"] ?: @"No active account";
        NSString *acctJid = state[@"accountJid"] ?: @"Not linked";
        NSString *conn = state[@"connectionState"] ?: @"Disconnected";
        [secs addObject:@{
            @"title": @"Active Account",
            @"rows": @[
                @{@"title": acctName, @"subtitle": acctJid, @"action": @"none"},
                @{@"title": @"Session Status", @"subtitle": conn, @"action": @"none"},
                @{@"title": @"Manage Accounts & Recovery", @"subtitle": @"Switch, reconnect, or link another account", @"action": @"account_manager"},
            ]
        }];
    } else if ([sid isEqualToString:@"themes"]) {
        self.title = @"Theme, Wallpaper & Density";
        NSMutableArray<NSDictionary *> *themeRows = [NSMutableArray array];
        NSArray<ZFLThemePalette *> *builtins = [ZFLThemePalette allBuiltInPalettes];
        for (NSUInteger idx = 0; idx < builtins.count; idx++) {
            ZFLThemePalette *pal = builtins[idx];
            BOOL selected = [currentPalette.name isEqualToString:pal.name];
            NSString *kindLabel = pal.isDark ? @"Dark palette" : @"Light palette";
            [themeRows addObject:@{
                @"title": pal.name,
                @"subtitle": kindLabel,
                @"action": [NSString stringWithFormat:@"theme_idx:%lu", (unsigned long)idx],
                @"checked": @(selected),
            }];
        }
        [themeRows addObject:@{
            @"title": @"Import Custom Theme JSON",
            @"subtitle": @"Paste a custom palette JSON",
            @"action": @"theme_custom",
        }];
        [secs addObject:@{
            @"title": @"Theme Palette",
            @"rows": themeRows,
        }];
        NSString *wall = state[@"wallpaper"] ?: @"Default";
        [secs addObject:@{
            @"title": @"Chat Appearance",
            @"rows": @[
                @{@"title": @"Compact Message Density", @"subtitle": compact ? @"Compact rows enabled" : @"Standard bubble spacing", @"action": @"toggle_compact", @"checked": @(compact)},
                @{@"title": [NSString stringWithFormat:@"Chat Wallpaper (%@)", wall], @"subtitle": @"Cycle chat background tint", @"action": @"cycle_wallpaper"},
            ]
        }];
    } else if ([sid isEqualToString:@"privacy"]) {
        self.title = @"Privacy";
        NSDictionary *snapState = [state[@"privacySnapshot"] isKindOfClass:[NSDictionary class]] ? state[@"privacySnapshot"] : nil;
        NSDictionary *resp = snapState
            ? [ZFLCoreBridge privacySnapshotOp:@{@"op": @"catalog", @"snapshot": snapState}]
            : [ZFLCoreBridge privacySnapshotOp:@{@"op": @"apply_fetch", @"fetched": privacy, @"failed": @(privacy.count == 0 && [state[@"privacyFetchFailed"] boolValue])}];
        NSArray *cats = [resp[@"categories"] isKindOfClass:[NSArray class]] ? resp[@"categories"] : @[];
        NSMutableArray *rows = [NSMutableArray array];
        [rows addObject:@{
            @"title": ([state[@"privacyLoaded"] boolValue] ? @"Refresh Server Privacy Settings" : @"Fetch Server Privacy Settings"),
            @"subtitle": ([state[@"privacyFetchFailed"] boolValue] ? @"Last fetch failed — tap to retry" : @"Sync 7 WhatsApp privacy categories"),
            @"action": @"privacy_refresh",
        }];
        for (NSDictionary *c in cats) {
            NSString *wire = [c[@"wire"] isKindOfClass:[NSString class]] ? c[@"wire"] : @"last";
            NSString *label = [c[@"label"] isKindOfClass:[NSString class]] ? c[@"label"] : wire;
            NSString *vlabel = [c[@"value_label"] isKindOfClass:[NSString class]] ? c[@"value_label"] : @"Loading…";
            BOOL pending = [c[@"pending"] boolValue];
            [rows addObject:@{
                @"title": label,
                @"subtitle": (pending ? [NSString stringWithFormat:@"%@ (updating…)", vlabel] : vlabel),
                @"action": [NSString stringWithFormat:@"privacy:%@", wire],
                @"choices": ([c[@"choices"] isKindOfClass:[NSArray class]] ? c[@"choices"] : @[]),
            }];
        }
        [rows addObject:@{@"title": @"Blocked Contacts", @"subtitle": state[@"blockedSummary"] ?: @"Manage blocked JIDs", @"action": @"blocked_contacts"}];
        [secs addObject:@{@"title": @"Server Privacy Settings", @"rows": rows}];
    } else if ([sid isEqualToString:@"notifications"]) {
        self.title = @"Notifications";
        [secs addObject:@{
            @"title": @"Alerts & Throttling",
            @"rows": @[
                @{@"title": @"Enable Local Notifications", @"subtitle": notifOn ? @"Enabled (10-min anti-burst throttle active)" : @"Muted", @"action": @"toggle_notif", @"checked": @(notifOn)},
                @{@"title": @"Show Message Previews", @"subtitle": notifPreview ? @"Sender & excerpt shown when unlocked" : @"Content hidden", @"action": @"toggle_notif_preview", @"checked": @(notifPreview)},
            ]
        }];
    } else if ([sid isEqualToString:@"applock"]) {
        self.title = @"App Lock & Chat Lock";
        [secs addObject:@{
            @"title": @"Device & Chat Passcode Protection",
            @"rows": @[
                @{@"title": @"App Lock Passcode & Timeout", @"subtitle": state[@"appLockSummary"] ?: @"Configure PBKDF2 lock & idle timeout", @"action": @"applock"},
                @{@"title": @"Locked Chats Passcode Gate", @"subtitle": state[@"chatLockSummary"] ?: @"Independent PBKDF2 gate for Locked Chats filter", @"action": @"chatlock"},
            ]
        }];
    } else if ([sid isEqualToString:@"export"]) {
        self.title = @"Storage & Export";
        [secs addObject:@{
            @"title": @"Archive & Cache",
            @"rows": @[
                @{@"title": @"Export Chats to ZIP", @"subtitle": @"Streaming cancellable ZIP archive", @"action": @"export_zip"},
                @{@"title": @"Export Portable Settings JSON", @"subtitle": @"Versioned settings backup without secrets", @"action": @"export_settings"},
                @{@"title": @"Clear Media Cache", @"subtitle": state[@"cacheSummary"] ?: @"Evict decoded thumbnails & temporary media", @"action": @"clear_cache"},
            ]
        }];
    } else if ([sid isEqualToString:@"giphy-key"]) {
        self.title = @"GIPHY Search";
        [secs addObject:@{
            @"title": @"GIF Provider",
            @"rows": @[
                @{@"title": @"Set GIPHY API Key", @"subtitle": state[@"giphyConfigured"] ? @"Configured in Keychain" : @"Not configured", @"action": @"giphy_key"},
            ]
        }];
    } else if ([sid isEqualToString:@"proxy"]) {
        self.title = @"Linked Devices & Proxy";
        [secs addObject:@{
            @"title": @"Connectivity Policy",
            @"rows": @[
                @{@"title": @"Auto-Connect Existing Session on Launch", @"subtitle": autoReconnect ? @"Authorized for linked sessions" : @"Manual connect only", @"action": @"toggle_autoreconnect", @"checked": @(autoReconnect)},
                @{@"title": @"Configure SOCKS5 / HTTP Proxy", @"subtitle": state[@"proxySummary"] ?: @"Direct connection", @"action": @"configure_proxy"},
                @{@"title": @"Manage Accounts & Session Recovery", @"subtitle": @"Reconnect, pause, or link accounts", @"action": @"account_manager"},
            ]
        }];
    } else if ([sid isEqualToString:@"shortcuts"]) {
        self.title = @"Keyboard Shortcuts";
        NSDictionary *scRes = [ZFLCoreBridge settingsMigrationOp:@{@"op": @"shortcuts"}];
        NSArray *items = [scRes[@"shortcuts"] isKindOfClass:[NSArray class]] ? scRes[@"shortcuts"] : @[];
        NSMutableArray *rows = [NSMutableArray array];
        for (NSDictionary *sc in items) {
            NSString *mod = [sc[@"modifiers"] isKindOfClass:[NSString class]] ? sc[@"modifiers"] : @"";
            NSString *k = [sc[@"key"] isKindOfClass:[NSString class]] ? [sc[@"key"] uppercaseString] : @"";
            NSString *combo = mod.length ? [NSString stringWithFormat:@"%@ + %@", mod, k] : k;
            [rows addObject:@{@"title": combo, @"subtitle": sc[@"title"] ?: @"", @"action": @"none"}];
        }
        [secs addObject:@{
            @"title": @"iPad Hardware Keyboard Shortcuts",
            @"rows": rows,
        }];
    } else {
        self.title = @"Diagnostics";
        [secs addObject:@{
            @"title": @"Support & Technical Controls",
            @"rows": @[
                @{@"title": @"Open Technical Engine Diagnostics", @"subtitle": @"Redacted snapshot, archive integrity & connection controls", @"action": @"technical_diagnostics"},
            ]
        }];
    }
    _sections = [secs copy];
}

- (NSInteger)numberOfSectionsInTableView:(UITableView *)tableView {
    return (NSInteger)_sections.count;
}

- (nullable NSString *)tableView:(UITableView *)tableView titleForHeaderInSection:(NSInteger)section {
    return _sections[(NSUInteger)section][@"title"];
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    NSArray *rows = _sections[(NSUInteger)section][@"rows"];
    return (NSInteger)rows.count;
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:@"sd"];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"sd"];
    }
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:YES];
    NSDictionary *row = _sections[(NSUInteger)indexPath.section][@"rows"][(NSUInteger)indexPath.row];
    cell.textLabel.text = row[@"title"];
    cell.textLabel.textColor = p.textColor;
    cell.detailTextLabel.text = row[@"subtitle"];
    cell.detailTextLabel.textColor = p.secondaryColor;
    NSString *action = row[@"action"] ?: @"none";
    if ([row objectForKey:@"checked"]) {
        cell.accessoryType = [row[@"checked"] boolValue] ? UITableViewCellAccessoryCheckmark : UITableViewCellAccessoryNone;
        cell.tintColor = p.accentColor;
    } else if (![action isEqualToString:@"none"]) {
        cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
    } else {
        cell.accessoryType = UITableViewCellAccessoryNone;
    }
    return cell;
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    NSDictionary *row = _sections[(NSUInteger)indexPath.section][@"rows"][(NSUInteger)indexPath.row];
    NSString *action = row[@"action"] ?: @"none";
    if ([action hasPrefix:@"theme_idx:"]) {
        NSInteger idx = [[action substringFromIndex:10] integerValue];
        [self.delegate settingsDetail:self didSelectBuiltInTheme:(ZFLBuiltInTheme)idx];
    } else if ([action isEqualToString:@"theme_custom"]) {
        UIAlertController *alert = [UIAlertController alertControllerWithTitle:@"Custom Theme JSON"
                                                                       message:@"Paste custom theme tokens JSON."
                                                                preferredStyle:UIAlertControllerStyleAlert];
        [alert addTextFieldWithConfigurationHandler:^(UITextField *tf) {
            tf.placeholder = @"{\"accent\":\"#25D366\"}";
        }];
        [alert addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
        [alert addAction:[UIAlertAction actionWithTitle:@"Apply" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
            NSString *json = alert.textFields.firstObject.text ?: @"";
            [self.delegate settingsDetail:self didApplyCustomThemeJSON:json];
        }]];
        [self presentViewController:alert animated:YES completion:nil];
        return;
    } else if ([action isEqualToString:@"toggle_compact"]) {
        BOOL next = ![_snapshotState[@"compact"] boolValue];
        NSMutableDictionary *m = [_snapshotState mutableCopy] ?: [NSMutableDictionary dictionary];
        m[@"compact"] = @(next);
        _snapshotState = m;
        [self.delegate settingsDetail:self didSetCompactDensity:next];
    } else if ([action isEqualToString:@"cycle_wallpaper"]) {
        NSArray *walls = @[@"Default", @"Slate", @"Sand", @"Forest"];
        NSString *cur = _snapshotState[@"wallpaper"] ?: @"Default";
        NSUInteger idx = [walls indexOfObject:cur];
        NSString *next = walls[(idx == NSNotFound) ? 0 : ((idx + 1) % walls.count)];
        NSMutableDictionary *m = [_snapshotState mutableCopy] ?: [NSMutableDictionary dictionary];
        m[@"wallpaper"] = next;
        _snapshotState = m;
        [self.delegate settingsDetail:self didSelectWallpaperName:next];
    } else if ([action isEqualToString:@"privacy_refresh"]) {
        if ([self.delegate respondsToSelector:@selector(settingsDetailDidRequestRefreshPrivacy:)]) {
            [self.delegate settingsDetailDidRequestRefreshPrivacy:self];
        }
        return;
    } else if ([action hasPrefix:@"privacy:"]) {
        NSString *cat = [action substringFromIndex:8];
        NSArray *choices = [row[@"choices"] isKindOfClass:[NSArray class]] ? row[@"choices"] : @[];
        if (!choices.count) {
            choices = @[
                @{@"wire": @"all", @"label": @"Everyone"},
                @{@"wire": @"contacts", @"label": @"My contacts"},
                @{@"wire": @"none", @"label": @"Nobody"},
            ];
        }
        UIAlertController *sheet = [UIAlertController alertControllerWithTitle:row[@"title"]
                                                                       message:@"Synced with WhatsApp privacy settings"
                                                                preferredStyle:UIAlertControllerStyleActionSheet];
        for (NSDictionary *ch in choices) {
            NSString *wireVal = [ch[@"wire"] isKindOfClass:[NSString class]] ? ch[@"wire"] : @"";
            NSString *lbl = [ch[@"label"] isKindOfClass:[NSString class]] ? ch[@"label"] : wireVal;
            if (!wireVal.length) continue;
            [sheet addAction:[UIAlertAction actionWithTitle:lbl style:UIAlertActionStyleDefault handler:^(UIAlertAction *act) {
                (void)act;
                NSMutableDictionary *m = [_snapshotState mutableCopy] ?: [NSMutableDictionary dictionary];
                NSMutableDictionary *mp = [_snapshotState[@"privacy"] isKindOfClass:[NSDictionary class]] ? [_snapshotState[@"privacy"] mutableCopy] : [NSMutableDictionary dictionary];
                mp[cat] = wireVal;
                m[@"privacy"] = mp;
                _snapshotState = m;
                [self.delegate settingsDetail:self didUpdatePrivacyCategory:cat value:wireVal];
                [self rebuildRows];
                [self.tableView reloadData];
            }]];
        }
        [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
        sheet.popoverPresentationController.sourceView = self.tableView;
        sheet.popoverPresentationController.sourceRect = [self.tableView rectForRowAtIndexPath:indexPath];
        [self presentViewController:sheet animated:YES completion:nil];
        return;
    } else if ([action isEqualToString:@"blocked_contacts"]) {
        [self.delegate settingsDetailDidRequestBlockedContacts:self];
    } else if ([action isEqualToString:@"toggle_notif"]) {
        BOOL on = !(_snapshotState[@"notificationsEnabled"] ? [_snapshotState[@"notificationsEnabled"] boolValue] : YES);
        BOOL prev = _snapshotState[@"notificationsPreview"] ? [_snapshotState[@"notificationsPreview"] boolValue] : YES;
        NSMutableDictionary *m = [_snapshotState mutableCopy] ?: [NSMutableDictionary dictionary];
        m[@"notificationsEnabled"] = @(on);
        _snapshotState = m;
        [self.delegate settingsDetail:self didSetNotificationsEnabled:on preview:prev];
    } else if ([action isEqualToString:@"toggle_notif_preview"]) {
        BOOL on = _snapshotState[@"notificationsEnabled"] ? [_snapshotState[@"notificationsEnabled"] boolValue] : YES;
        BOOL prev = !(_snapshotState[@"notificationsPreview"] ? [_snapshotState[@"notificationsPreview"] boolValue] : YES);
        NSMutableDictionary *m = [_snapshotState mutableCopy] ?: [NSMutableDictionary dictionary];
        m[@"notificationsPreview"] = @(prev);
        _snapshotState = m;
        [self.delegate settingsDetail:self didSetNotificationsEnabled:on preview:prev];
    } else if ([action isEqualToString:@"toggle_autoreconnect"]) {
        BOOL next = !(_snapshotState[@"autoReconnect"] ? [_snapshotState[@"autoReconnect"] boolValue] : YES);
        NSMutableDictionary *m = [_snapshotState mutableCopy] ?: [NSMutableDictionary dictionary];
        m[@"autoReconnect"] = @(next);
        _snapshotState = m;
        [self.delegate settingsDetail:self didSetAutoReconnect:next];
    } else if ([action isEqualToString:@"applock"]) {
        [self.delegate settingsDetailDidRequestAppLockSettings:self];
    } else if ([action isEqualToString:@"chatlock"]) {
        if ([self.delegate respondsToSelector:@selector(settingsDetailDidRequestChatLockSettings:)]) {
            [self.delegate settingsDetailDidRequestChatLockSettings:self];
        }
    } else if ([action isEqualToString:@"export_zip"]) {
        [self.delegate settingsDetailDidRequestExportChatsZip:self];
    } else if ([action isEqualToString:@"export_settings"]) {
        [self.delegate settingsDetailDidRequestExportSettingsJson:self];
    } else if ([action isEqualToString:@"clear_cache"]) {
        [self.delegate settingsDetailDidRequestClearCache:self];
    } else if ([action isEqualToString:@"giphy_key"]) {
        [self.delegate settingsDetailDidRequestEditGiphyKey:self];
    } else if ([action isEqualToString:@"configure_proxy"]) {
        [self.delegate settingsDetailDidRequestConfigureProxy:self];
    } else if ([action isEqualToString:@"account_manager"]) {
        [self.delegate settingsDetailDidRequestAccountManagement:self];
    } else if ([action isEqualToString:@"technical_diagnostics"]) {
        [self.delegate settingsDetailDidRequestTechnicalDiagnostics:self];
    }
    [self rebuildRows];
    [self.tableView reloadData];
}

@end
