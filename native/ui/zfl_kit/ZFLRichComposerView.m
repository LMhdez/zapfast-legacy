#import "ZFLRichComposerView.h"
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"

@implementation ZFLRichComposerView {
    UIView *_pillView;
    UIView *_bannerView;
    UIView *_bannerBar;
    UILabel *_bannerTitle;
    UILabel *_bannerPreview;
    UIButton *_bannerClose;
    UIButton *_attachButton;
    UIButton *_pickerButton;
    UITextView *_textView;
    UILabel *_placeholderLabel;
    UIButton *_actionButton;
    UILabel *_readOnlyLabel;
}

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        _enterSendsMessage = YES;

        _bannerView = [[UIView alloc] init];
        _bannerView.hidden = YES;
        _bannerView.layer.cornerRadius = 8.0;
        [self addSubview:_bannerView];

        _bannerBar = [[UIView alloc] init];
        [_bannerView addSubview:_bannerBar];

        _bannerTitle = [[UILabel alloc] init];
        _bannerTitle.font = [UIFont systemFontOfSize:12.0 weight:UIFontWeightSemibold];
        [_bannerView addSubview:_bannerTitle];

        _bannerPreview = [[UILabel alloc] init];
        _bannerPreview.font = [UIFont systemFontOfSize:12.0];
        [_bannerView addSubview:_bannerPreview];

        _bannerClose = [UIButton buttonWithType:UIButtonTypeSystem];
        [_bannerClose setTitle:@"✕" forState:UIControlStateNormal];
        [_bannerClose addTarget:self action:@selector(handleDismissBanner) forControlEvents:UIControlEventTouchUpInside];
        [_bannerView addSubview:_bannerClose];

        _pillView = [[UIView alloc] init];
        _pillView.layer.cornerRadius = ZFLMetricComposerRadius;
        _pillView.layer.borderWidth = 1.0;
        [self addSubview:_pillView];

        _attachButton = [UIButton buttonWithType:UIButtonTypeCustom];
        _attachButton.accessibilityLabel = @"Attach media or document";
        [_attachButton addTarget:self action:@selector(handleAttach) forControlEvents:UIControlEventTouchUpInside];
        [_pillView addSubview:_attachButton];

        _pickerButton = [UIButton buttonWithType:UIButtonTypeCustom];
        _pickerButton.accessibilityLabel = @"Emoji and Stickers";
        [_pickerButton addTarget:self action:@selector(handlePicker) forControlEvents:UIControlEventTouchUpInside];
        [_pillView addSubview:_pickerButton];

        _textView = [[UITextView alloc] init];
        _textView.backgroundColor = [UIColor clearColor];
        _textView.delegate = self;
        _textView.textContainerInset = UIEdgeInsetsMake(8.0, 4.0, 8.0, 4.0);
        [_pillView addSubview:_textView];

        _placeholderLabel = [[UILabel alloc] init];
        _placeholderLabel.text = @"Message";
        _placeholderLabel.userInteractionEnabled = NO;
        [_pillView addSubview:_placeholderLabel];

        _actionButton = [UIButton buttonWithType:UIButtonTypeCustom];
        _actionButton.layer.cornerRadius = ZFLMetricComposerControl / 2.0;
        [_actionButton addTarget:self action:@selector(handlePrimaryAction) forControlEvents:UIControlEventTouchUpInside];
        [_pillView addSubview:_actionButton];

        _readOnlyLabel = [[UILabel alloc] init];
        _readOnlyLabel.hidden = YES;
        _readOnlyLabel.textAlignment = NSTextAlignmentCenter;
        _readOnlyLabel.font = [UIFont systemFontOfSize:13.0];
        [self addSubview:_readOnlyLabel];

        [self reloadTheme];
        [[NSNotificationCenter defaultCenter] addObserver:self
                                                 selector:@selector(reloadTheme)
                                                     name:ZFLThemeDidChangeNotification
                                                   object:nil];
    }
    return self;
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (NSString *)text { return _textView.text ?: @""; }

- (void)setText:(NSString *)text {
    _textView.text = text ?: @"";
    [self updateActionState];
}

- (void)setReplyBannerTitle:(nullable NSString *)title preview:(nullable NSString *)preview isEdit:(BOOL)isEdit {
    BOOL show = (title.length > 0 || preview.length > 0);
    _bannerView.hidden = !show;
    _bannerTitle.text = isEdit ? [NSString stringWithFormat:@"Editing: %@", title ?: @"Message"] : (title ?: @"");
    _bannerPreview.text = preview ?: @"";
    [self setNeedsLayout];
}

- (void)setReadOnlyReason:(nullable NSString *)reason {
    _readOnlyBannerActive = (reason.length > 0);
    _pillView.hidden = _readOnlyBannerActive;
    _readOnlyLabel.hidden = !_readOnlyBannerActive;
    _readOnlyLabel.text = reason ?: @"";
    [self setNeedsLayout];
}

- (void)reloadTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.backgroundColor = p.panelColor;
    _pillView.backgroundColor = p.surfaceColor;
    _pillView.layer.borderColor = p.outlineColor.CGColor;
    _textView.font = [p bodyFont];
    _textView.textColor = p.textColor;
    _textView.tintColor = p.accentColor;
    _textView.keyboardAppearance = [ZFLThemeManager sharedManager].keyboardAppearance;
    _placeholderLabel.font = [p bodyFont];
    _placeholderLabel.textColor = p.dimColor;
    _bannerView.backgroundColor = p.surfaceColor;
    _bannerBar.backgroundColor = p.accentColor;
    _bannerTitle.textColor = p.accentColor;
    _bannerPreview.textColor = p.secondaryColor;
    [_bannerClose setTitleColor:p.secondaryColor forState:UIControlStateNormal];
    _readOnlyLabel.textColor = p.secondaryColor;

    [_attachButton setImage:[ZFLIcons imageForIcon:ZFLIconAttach size:20.0 color:p.secondaryColor] forState:UIControlStateNormal];
    [_pickerButton setImage:[ZFLIcons imageForIcon:ZFLIconEmoji size:20.0 color:p.secondaryColor] forState:UIControlStateNormal];
    [self updateActionState];
}

- (void)updateActionState {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    NSString *trimmed = [_textView.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    BOOL hasText = trimmed.length > 0;
    _placeholderLabel.hidden = _textView.text.length > 0;
    if (hasText) {
        _actionButton.backgroundColor = p.accentColor;
        _actionButton.accessibilityLabel = @"Send message";
        [_actionButton setImage:[ZFLIcons imageForIcon:ZFLIconSend size:18.0 color:p.onAccentColor] forState:UIControlStateNormal];
    } else {
        _actionButton.backgroundColor = [UIColor clearColor];
        _actionButton.accessibilityLabel = @"Record voice note";
        [_actionButton setImage:[ZFLIcons imageForIcon:ZFLIconMic size:20.0 color:p.secondaryColor] forState:UIControlStateNormal];
    }
}

- (CGFloat)preferredHeightForWidth:(CGFloat)width {
    if (_readOnlyBannerActive) return 52.0;
    CGFloat innerW = fmax(120.0, width - 28.0 - 120.0);
    CGSize sz = [_textView sizeThatFits:CGSizeMake(innerW, 132.0)];
    CGFloat pillH = fmax(48.0, fmin(132.0, sz.height + 8.0));
    CGFloat bannerH = _bannerView.hidden ? 0.0 : 48.0;
    return pillH + bannerH + 16.0;
}

- (void)layoutSubviews {
    [super layoutSubviews];
    CGFloat w = self.bounds.size.width;
    CGFloat h = self.bounds.size.height;
    if (_readOnlyBannerActive) {
        _readOnlyLabel.frame = CGRectInset(self.bounds, 16.0, 8.0);
        return;
    }
    CGFloat y = 8.0;
    if (!_bannerView.hidden) {
        _bannerView.frame = CGRectMake(14.0, y, w - 28.0, 42.0);
        _bannerBar.frame = CGRectMake(0.0, 0.0, 4.0, 42.0);
        _bannerTitle.frame = CGRectMake(10.0, 4.0, _bannerView.bounds.size.width - 44.0, 16.0);
        _bannerPreview.frame = CGRectMake(10.0, 21.0, _bannerView.bounds.size.width - 44.0, 16.0);
        _bannerClose.frame = CGRectMake(_bannerView.bounds.size.width - 34.0, 4.0, 30.0, 34.0);
        y += 48.0;
    }
    CGFloat pillH = fmax(48.0, h - y - 8.0);
    _pillView.frame = CGRectMake(14.0, y, w - 28.0, pillH);
    CGFloat pw = _pillView.bounds.size.width;
    _attachButton.frame = CGRectMake(6.0, pillH - 42.0, ZFLMetricComposerControl, ZFLMetricComposerControl);
    _pickerButton.frame = CGRectMake(42.0, pillH - 42.0, ZFLMetricComposerControl, ZFLMetricComposerControl);
    _actionButton.frame = CGRectMake(pw - 42.0, pillH - 42.0, ZFLMetricComposerControl, ZFLMetricComposerControl);
    _textView.frame = CGRectMake(82.0, 4.0, pw - 128.0, pillH - 8.0);
    _placeholderLabel.frame = CGRectMake(86.0, 12.0, pw - 136.0, 22.0);
}

- (void)textViewDidChange:(UITextView *)textView {
    [self updateActionState];
    [self.delegate richComposer:self didChangeText:textView.text ?: @""];
}

- (BOOL)textView:(UITextView *)textView shouldChangeTextInRange:(NSRange)range replacementText:(NSString *)text {
    if (_enterSendsMessage && [text isEqualToString:@"\n"]) {
        [self handlePrimaryAction];
        return NO;
    }
    return YES;
}

- (void)handlePrimaryAction {
    NSString *trimmed = [_textView.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    if (trimmed.length > 0) {
        NSString *payload = [_textView.text copy];
        _textView.text = @"";
        [self updateActionState];
        [self.delegate richComposer:self didSubmitText:payload];
    } else {
        [self.delegate richComposerDidTapVoiceButton:self];
    }
}

- (void)handleAttach { [self.delegate richComposerDidTapAttach:self]; }
- (void)handlePicker { [self.delegate richComposerDidTapStickerPicker:self]; }
- (void)handleDismissBanner { [self.delegate richComposerDidDismissBanner:self]; }

@end
