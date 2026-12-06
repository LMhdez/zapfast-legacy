#import "ZFLAccountDetailViewController.h"
#import "ZFLDesignTokens.h"

@implementation ZFLAccountDetailViewController {
    UIScrollView *_scrollView;
    UIView *_cardView;
    UILabel *_titleLabel;
    UILabel *_identityLabel;
    UILabel *_statusLabel;
    UIView *_prefsCard;
    UILabel *_directLabel;
    UISwitch *_directSwitch;
    UILabel *_autoLabel;
    UISwitch *_autoSwitch;
    UIButton *_primaryButton;
    UIButton *_switchAccountButton;
    UIButton *_quarantineButton;
    UIButton *_unlinkButton;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = @"Account";
    self.edgesForExtendedLayout = UIRectEdgeNone;

    _scrollView = [[UIScrollView alloc] init];
    _scrollView.alwaysBounceVertical = YES;
    [self.view addSubview:_scrollView];

    _cardView = [[UIView alloc] init];
    _cardView.layer.cornerRadius = 12.0;
    _cardView.layer.borderWidth = 1.0;
    [_scrollView addSubview:_cardView];

    _titleLabel = [[UILabel alloc] init];
    _titleLabel.numberOfLines = 1;
    [_cardView addSubview:_titleLabel];

    _identityLabel = [[UILabel alloc] init];
    _identityLabel.numberOfLines = 0;
    [_cardView addSubview:_identityLabel];

    _statusLabel = [[UILabel alloc] init];
    _statusLabel.numberOfLines = 0;
    [_cardView addSubview:_statusLabel];

    _prefsCard = [[UIView alloc] init];
    _prefsCard.layer.cornerRadius = 12.0;
    _prefsCard.layer.borderWidth = 1.0;
    [_scrollView addSubview:_prefsCard];

    _directLabel = [[UILabel alloc] init];
    _directLabel.text = @"Enable chats and groups";
    _directLabel.numberOfLines = 0;
    [_prefsCard addSubview:_directLabel];

    _directSwitch = [[UISwitch alloc] init];
    [_directSwitch addTarget:self action:@selector(handlePrefToggle) forControlEvents:UIControlEventValueChanged];
    [_prefsCard addSubview:_directSwitch];

    _autoLabel = [[UILabel alloc] init];
    _autoLabel.text = @"Auto-reconnect on launch";
    _autoLabel.numberOfLines = 0;
    [_prefsCard addSubview:_autoLabel];

    _autoSwitch = [[UISwitch alloc] init];
    [_autoSwitch addTarget:self action:@selector(handlePrefToggle) forControlEvents:UIControlEventValueChanged];
    [_prefsCard addSubview:_autoSwitch];

    _primaryButton = [UIButton buttonWithType:UIButtonTypeSystem];
    _primaryButton.layer.cornerRadius = 10.0;
    [_primaryButton addTarget:self action:@selector(handlePrimary) forControlEvents:UIControlEventTouchUpInside];
    [_scrollView addSubview:_primaryButton];

    _switchAccountButton = [UIButton buttonWithType:UIButtonTypeSystem];
    _switchAccountButton.layer.cornerRadius = 10.0;
    _switchAccountButton.layer.borderWidth = 1.0;
    [_switchAccountButton setTitle:@"Switch or Add Account" forState:UIControlStateNormal];
    [_switchAccountButton addTarget:self action:@selector(handleSwitchAccount) forControlEvents:UIControlEventTouchUpInside];
    [_scrollView addSubview:_switchAccountButton];

    _quarantineButton = [UIButton buttonWithType:UIButtonTypeSystem];
    _quarantineButton.layer.cornerRadius = 10.0;
    _quarantineButton.layer.borderWidth = 1.0;
    [_quarantineButton setTitle:@"Quarantine & Reset Session" forState:UIControlStateNormal];
    [_quarantineButton addTarget:self action:@selector(handleQuarantine) forControlEvents:UIControlEventTouchUpInside];
    [_scrollView addSubview:_quarantineButton];

    _unlinkButton = [UIButton buttonWithType:UIButtonTypeSystem];
    _unlinkButton.layer.cornerRadius = 10.0;
    _unlinkButton.layer.borderWidth = 1.0;
    [_unlinkButton setTitle:@"Unlink This Device" forState:UIControlStateNormal];
    [_unlinkButton addTarget:self action:@selector(handleUnlink) forControlEvents:UIControlEventTouchUpInside];
    [_scrollView addSubview:_unlinkButton];

    [self applyTheme];
    [self reloadState];
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(applyTheme)
                                                 name:ZFLThemeDidChangeNotification
                                               object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(reloadState)
                                                 name:@"ZFLLiveStatusChanged"
                                               object:nil];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.windowColor;
    _scrollView.backgroundColor = p.windowColor;

    _cardView.backgroundColor = p.panelColor;
    _cardView.layer.borderColor = p.outlineColor.CGColor;
    _titleLabel.font = [p headingFont];
    _titleLabel.textColor = p.textColor;
    _identityLabel.font = [p bodyFont];
    _identityLabel.textColor = p.secondaryColor;
    _statusLabel.font = [p bodyFont];
    _statusLabel.textColor = p.accentColor;

    _prefsCard.backgroundColor = p.panelColor;
    _prefsCard.layer.borderColor = p.outlineColor.CGColor;
    _directLabel.font = [p bodyFont];
    _directLabel.textColor = p.textColor;
    _autoLabel.font = [p bodyFont];
    _autoLabel.textColor = p.textColor;
    _directSwitch.onTintColor = p.accentColor;
    _autoSwitch.onTintColor = p.accentColor;

    _primaryButton.backgroundColor = p.accentColor;
    _primaryButton.titleLabel.font = [p buttonFont];
    [_primaryButton setTitleColor:p.onAccentColor forState:UIControlStateNormal];

    _switchAccountButton.backgroundColor = p.panelColor;
    _switchAccountButton.layer.borderColor = p.outlineColor.CGColor;
    _switchAccountButton.titleLabel.font = [p buttonFont];
    [_switchAccountButton setTitleColor:p.accentColor forState:UIControlStateNormal];

    for (UIButton *dangerBtn in @[_quarantineButton, _unlinkButton]) {
        dangerBtn.backgroundColor = p.panelColor;
        dangerBtn.layer.borderColor = p.outlineColor.CGColor;
        dangerBtn.titleLabel.font = [p buttonFont];
        [dangerBtn setTitleColor:p.dangerColor forState:UIControlStateNormal];
        [dangerBtn setTitleColor:p.dimColor forState:UIControlStateDisabled];
    }
}

- (void)reloadState {
    NSDictionary *snap = [self.delegate accountDetailSnapshot] ?: @{};
    NSString *label = [snap[@"label"] isKindOfClass:[NSString class]] ? snap[@"label"] : @"Account";
    NSString *account = [snap[@"account"] isKindOfClass:[NSString class]] ? snap[@"account"] : nil;
    NSString *status = [snap[@"status"] isKindOfClass:[NSString class]] ? snap[@"status"] : @"";
    NSInteger sessionStatus = [snap[@"session_status"] integerValue];
    BOOL connected = [snap[@"connected"] boolValue];
    BOOL active = [snap[@"active"] boolValue];
    BOOL requiresQuarantine = [snap[@"requires_quarantine"] boolValue];
    BOOL directConsent = [snap[@"direct_consent"] boolValue];
    BOOL autoConnect = [snap[@"auto_connect"] boolValue];

    _titleLabel.text = label;
    _identityLabel.text = account.length ? account : (sessionStatus == 1 ? @"Linked session" : @"Not linked");
    _statusLabel.text = status;

    _directSwitch.on = directConsent;
    _autoSwitch.on = autoConnect;
    _directSwitch.enabled = !active;
    _autoSwitch.enabled = (sessionStatus == 1 && !requiresQuarantine);

    BOOL isLinked = (sessionStatus == 1 && !requiresQuarantine);
    _prefsCard.hidden = !isLinked;

    if (connected || active) {
        [_primaryButton setTitle:@"Disconnect" forState:UIControlStateNormal];
        _primaryButton.tag = 1;
    } else if (requiresQuarantine) {
        [_primaryButton setTitle:@"Quarantine & Reset Session" forState:UIControlStateNormal];
        _primaryButton.tag = 2;
    } else if (isLinked) {
        [_primaryButton setTitle:@"Reconnect" forState:UIControlStateNormal];
        _primaryButton.tag = 3;
    } else {
        [_primaryButton setTitle:@"Link This Device" forState:UIControlStateNormal];
        _primaryButton.tag = 4;
    }

    _quarantineButton.hidden = !(sessionStatus == 1 || sessionStatus == 2 || sessionStatus == -2 || requiresQuarantine);
    _quarantineButton.enabled = !active;
    _unlinkButton.hidden = !connected;
    _unlinkButton.enabled = connected;
    [self.view setNeedsLayout];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    _scrollView.frame = self.view.bounds;
    CGFloat w = self.view.bounds.size.width;
    CGFloat colW = fmin(540.0, fmax(220.0, w - 32.0));
    CGFloat x = floor((w - colW) * 0.5);
    CGFloat y = 20.0;

    CGSize idSz = [_identityLabel sizeThatFits:CGSizeMake(colW - 32.0, 80.0)];
    CGSize stSz = [_statusLabel sizeThatFits:CGSizeMake(colW - 32.0, 120.0)];
    CGFloat cardH = 16.0 + 28.0 + 6.0 + idSz.height + 10.0 + stSz.height + 16.0;
    _cardView.frame = CGRectMake(x, y, colW, cardH);
    _titleLabel.frame = CGRectMake(16.0, 16.0, colW - 32.0, 28.0);
    _identityLabel.frame = CGRectMake(16.0, 50.0, colW - 32.0, idSz.height);
    _statusLabel.frame = CGRectMake(16.0, 60.0 + idSz.height, colW - 32.0, stSz.height);
    y += cardH + 16.0;

    if (!_prefsCard.hidden) {
        _prefsCard.frame = CGRectMake(x, y, colW, 108.0);
        _directLabel.frame = CGRectMake(16.0, 12.0, colW - 92.0, 32.0);
        _directSwitch.frame = CGRectMake(colW - 67.0, 12.0, 51.0, 31.0);
        _autoLabel.frame = CGRectMake(16.0, 60.0, colW - 92.0, 32.0);
        _autoSwitch.frame = CGRectMake(colW - 67.0, 60.0, 51.0, 31.0);
        y += 124.0;
    }

    _primaryButton.frame = CGRectMake(x, y, colW, ZFLMetricMinTouchTarget);
    y += ZFLMetricMinTouchTarget + 12.0;

    _switchAccountButton.frame = CGRectMake(x, y, colW, ZFLMetricMinTouchTarget);
    y += ZFLMetricMinTouchTarget + 12.0;

    if (!_quarantineButton.hidden) {
        _quarantineButton.frame = CGRectMake(x, y, colW, ZFLMetricMinTouchTarget);
        y += ZFLMetricMinTouchTarget + 12.0;
    }
    if (!_unlinkButton.hidden) {
        _unlinkButton.frame = CGRectMake(x, y, colW, ZFLMetricMinTouchTarget);
        y += ZFLMetricMinTouchTarget + 12.0;
    }
    _scrollView.contentSize = CGSizeMake(w, y + 20.0);
}

- (void)handlePrefToggle {
    [self.delegate accountDetail:self didUpdateDirectConsent:_directSwitch.isOn autoConnect:_autoSwitch.isOn];
}

- (void)handlePrimary {
    switch (_primaryButton.tag) {
        case 1:
            [self.delegate accountDetailDidRequestDisconnect:self];
            break;
        case 2:
            [self handleQuarantine];
            break;
        case 3:
            [self.delegate accountDetailDidRequestReconnect:self direct:_directSwitch.isOn autoConnect:_autoSwitch.isOn];
            break;
        case 4:
        default:
            [self.delegate accountDetailDidRequestOpenLinking:self];
            break;
    }
}

- (void)handleSwitchAccount {
    [self.delegate accountDetailDidRequestAccountSwitcher:self sourceView:_switchAccountButton];
}

- (void)handleQuarantine {
    UIAlertController *a = [UIAlertController alertControllerWithTitle:@"Quarantine & Reset Session?"
        message:@"Moves zfl-session.sqlite into a timestamped quarantine folder so you can link a device cleanly. Your encrypted local message archive and Keychain identity are preserved."
        preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [a addAction:[UIAlertAction actionWithTitle:@"Quarantine & Reset" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *x) {
        [self.delegate accountDetailDidRequestQuarantineReset:self];
    }]];
    [self presentViewController:a animated:YES completion:nil];
}

- (void)handleUnlink {
    UIAlertController *a = [UIAlertController alertControllerWithTitle:@"Unlink This Device?"
        message:@"Revokes this linked device from WhatsApp. Local history remains preserved on this iPad."
        preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [a addAction:[UIAlertAction actionWithTitle:@"Unlink" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *x) {
        [self.delegate accountDetailDidRequestUnlinkDevice:self];
    }]];
    [self presentViewController:a animated:YES completion:nil];
}

@end
