#import "ZFLLoginLinkingViewController.h"
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"

@implementation ZFLLoginLinkingViewController {
    UIScrollView *_scrollView;
    UIView *_cardView;
    UILabel *_titleLabel;
    UILabel *_subtitleLabel;
    UISegmentedControl *_modeSegment;
    UIImageView *_qrImageView;
    UITextField *_phoneField;
    UILabel *_codeDisplayLabel;
    UIButton *_primaryButton;
    UIButton *_startOverButton;
    UIProgressView *_syncProgress;
    UILabel *_statusLabel;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    _scrollView = [[UIScrollView alloc] init];
    _scrollView.alwaysBounceVertical = YES;
    [self.view addSubview:_scrollView];

    _cardView = [[UIView alloc] init];
    _cardView.layer.cornerRadius = 14.0;
    _cardView.layer.borderWidth = 1.0;
    [_scrollView addSubview:_cardView];

    _titleLabel = [[UILabel alloc] init];
    _titleLabel.text = @"Link with WhatsApp";
    _titleLabel.textAlignment = NSTextAlignmentCenter;
    [_cardView addSubview:_titleLabel];

    _subtitleLabel = [[UILabel alloc] init];
    _subtitleLabel.text = @"Open WhatsApp on your phone → Linked Devices → Link a Device";
    _subtitleLabel.numberOfLines = 0;
    _subtitleLabel.textAlignment = NSTextAlignmentCenter;
    [_cardView addSubview:_subtitleLabel];

    _modeSegment = [[UISegmentedControl alloc] initWithItems:@[@"QR Code", @"Phone Number"]];
    _modeSegment.selectedSegmentIndex = 0;
    [_modeSegment addTarget:self action:@selector(handleModeChange:) forControlEvents:UIControlEventValueChanged];
    [_cardView addSubview:_modeSegment];

    _qrImageView = [[UIImageView alloc] init];
    _qrImageView.contentMode = UIViewContentModeScaleAspectFit;
    _qrImageView.layer.cornerRadius = 8.0;
    _qrImageView.clipsToBounds = YES;
    [_cardView addSubview:_qrImageView];

    _phoneField = [[UITextField alloc] init];
    _phoneField.placeholder = @"+1 555 000 0000";
    _phoneField.keyboardType = UIKeyboardTypePhonePad;
    _phoneField.borderStyle = UITextBorderStyleRoundedRect;
    _phoneField.hidden = YES;
    [_cardView addSubview:_phoneField];

    _codeDisplayLabel = [[UILabel alloc] init];
    _codeDisplayLabel.textAlignment = NSTextAlignmentCenter;
    _codeDisplayLabel.font = [UIFont fontWithName:@"Menlo-Bold" size:24.0] ?: [UIFont boldSystemFontOfSize:24.0];
    _codeDisplayLabel.hidden = YES;
    [_cardView addSubview:_codeDisplayLabel];

    _primaryButton = [UIButton buttonWithType:UIButtonTypeSystem];
    _primaryButton.layer.cornerRadius = 8.0;
    [_primaryButton addTarget:self action:@selector(handlePrimaryButton) forControlEvents:UIControlEventTouchUpInside];
    [_cardView addSubview:_primaryButton];

    _startOverButton = [UIButton buttonWithType:UIButtonTypeSystem];
    [_startOverButton setTitle:@"Start Over" forState:UIControlStateNormal];
    [_startOverButton addTarget:self action:@selector(handleStartOver) forControlEvents:UIControlEventTouchUpInside];
    [_cardView addSubview:_startOverButton];

    _syncProgress = [[UIProgressView alloc] initWithProgressViewStyle:UIProgressViewStyleDefault];
    _syncProgress.hidden = YES;
    [_cardView addSubview:_syncProgress];

    _statusLabel = [[UILabel alloc] init];
    _statusLabel.numberOfLines = 0;
    _statusLabel.textAlignment = NSTextAlignmentCenter;
    [_cardView addSubview:_statusLabel];

    [self applyTheme];
    [self updateModeVisibility];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.windowColor;
    _cardView.backgroundColor = p.panelColor;
    _cardView.layer.borderColor = p.outlineColor.CGColor;
    _titleLabel.font = [p headingFont];
    _titleLabel.textColor = p.textColor;
    _subtitleLabel.font = [p bodyFont];
    _subtitleLabel.textColor = p.secondaryColor;
    _modeSegment.tintColor = p.accentColor;
    _phoneField.backgroundColor = p.surfaceColor;
    _phoneField.textColor = p.textColor;
    _phoneField.tintColor = p.accentColor;
    _phoneField.keyboardAppearance = [ZFLThemeManager sharedManager].keyboardAppearance;
    _phoneField.borderStyle = UITextBorderStyleNone;
    _phoneField.layer.cornerRadius = 8.0;
    _phoneField.layer.borderWidth = 1.0;
    _phoneField.layer.borderColor = p.outlineColor.CGColor;
    if (!_phoneField.leftView) {
        _phoneField.leftView = [[UIView alloc] initWithFrame:CGRectMake(0.0, 0.0, 10.0, 1.0)];
        _phoneField.leftViewMode = UITextFieldViewModeAlways;
    }
    _phoneField.attributedPlaceholder = [[NSAttributedString alloc]
        initWithString:@"+1 555 000 0000"
            attributes:@{NSForegroundColorAttributeName: p.dimColor}];
    _primaryButton.backgroundColor = p.accentColor;
    [_primaryButton setTitleColor:p.onAccentColor forState:UIControlStateNormal];
    [_startOverButton setTitleColor:p.dangerColor forState:UIControlStateNormal];
    _codeDisplayLabel.textColor = p.accentColor;
    _statusLabel.font = [p smallFont];
    _statusLabel.textColor = p.secondaryColor;
    _syncProgress.progressTintColor = p.accentColor;
}

- (void)configureAccountContextTitle:(nullable NSString *)title subtitle:(nullable NSString *)subtitle cancelTitle:(nullable NSString *)cancelTitle {
    _titleLabel.text = title.length > 0 ? title : @"Link with WhatsApp";
    _subtitleLabel.text = subtitle.length > 0 ? subtitle : @"Open WhatsApp on your phone → Linked Devices → Link a Device";
    [_startOverButton setTitle:(cancelTitle.length > 0 ? cancelTitle : @"Start Over") forState:UIControlStateNormal];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    _scrollView.frame = self.view.bounds;
    CGFloat cardW = fmin(420.0, self.view.bounds.size.width - 32.0);
    CGFloat cardH = 480.0;
    CGFloat cy = fmax(24.0, (self.view.bounds.size.height - cardH) / 2.0);
    _cardView.frame = CGRectMake((self.view.bounds.size.width - cardW) / 2.0, cy, cardW, cardH);
    _scrollView.contentSize = CGSizeMake(self.view.bounds.size.width, cy + cardH + 24.0);

    CGFloat pad = 22.0;
    CGFloat iw = cardW - pad * 2;
    _titleLabel.frame = CGRectMake(pad, 20.0, iw, 28.0);
    _subtitleLabel.frame = CGRectMake(pad, 54.0, iw, 38.0);
    _modeSegment.frame = CGRectMake(pad, 102.0, iw, 32.0);
    _qrImageView.frame = CGRectMake((cardW - 210.0) / 2.0, 148.0, 210.0, 210.0);
    _phoneField.frame = CGRectMake(pad, 168.0, iw, 38.0);
    _codeDisplayLabel.frame = CGRectMake(pad, 220.0, iw, 44.0);
    _primaryButton.frame = CGRectMake(pad, 372.0, iw, 40.0);
    _startOverButton.frame = CGRectMake(pad, 418.0, iw / 2.0, 32.0);
    _syncProgress.frame = CGRectMake(pad, 356.0, iw, 4.0);
    _statusLabel.frame = CGRectMake(pad, 450.0, iw, 24.0);
}

- (void)updateModeVisibility {
    BOOL qr = (_mode == ZFLLinkingModeQR);
    _qrImageView.hidden = !qr;
    _phoneField.hidden = qr;
    _codeDisplayLabel.hidden = qr || _codeDisplayLabel.text.length == 0;
    [_primaryButton setTitle:qr ? @"Refresh QR" : @"Request Linking Code" forState:UIControlStateNormal];
}

- (void)displayQRMatrix:(NSArray<NSArray<NSNumber *> *> *)matrix statusText:(NSString *)statusText {
    _mode = ZFLLinkingModeQR;
    _modeSegment.selectedSegmentIndex = 0;
    [self updateModeVisibility];
    _syncProgress.hidden = YES;
    _qrImageView.image = [ZFLIcons qrCodeImageFromMatrixJSON:matrix
                                                 dimension:210.0
                                                   darkHex:[UIColor blackColor]
                                                  lightHex:[UIColor whiteColor]];
    _statusLabel.textColor = [ZFLThemeManager sharedManager].currentPalette.secondaryColor;
    _statusLabel.text = statusText;
}

- (void)displayPhonePairingCode:(NSString *)eightCharCode statusText:(NSString *)statusText {
    _mode = ZFLLinkingModePhoneCode;
    _modeSegment.selectedSegmentIndex = 1;
    _codeDisplayLabel.text = eightCharCode;
    [self updateModeVisibility];
    _syncProgress.hidden = YES;
    _statusLabel.textColor = [ZFLThemeManager sharedManager].currentPalette.secondaryColor;
    _statusLabel.text = statusText;
}

- (void)displaySyncProgress:(float)fraction label:(NSString *)label {
    _syncProgress.hidden = NO;
    _syncProgress.progress = fminf(1.0f, fmaxf(0.0f, fraction));
    _statusLabel.textColor = [ZFLThemeManager sharedManager].currentPalette.secondaryColor;
    _statusLabel.text = label;
}

- (void)displayErrorMessage:(NSString *)friendlyMessage {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    _statusLabel.textColor = p.dangerColor;
    _statusLabel.text = friendlyMessage;
}

- (void)handleModeChange:(UISegmentedControl *)sender {
    _mode = sender.selectedSegmentIndex == 0 ? ZFLLinkingModeQR : ZFLLinkingModePhoneCode;
    [self updateModeVisibility];
}

- (void)handlePrimaryButton {
    if (_mode == ZFLLinkingModeQR) {
        [self.delegate loginLinkingDidRequestRefreshQR:self];
    } else {
        [self.delegate loginLinking:self didRequestPhoneCodeForNumber:_phoneField.text ?: @""];
    }
}

- (void)handleStartOver {
    [self.delegate loginLinkingDidRequestStartOver:self];
}

@end
