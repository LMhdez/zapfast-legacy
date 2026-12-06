#import "ZFLRichComposerView.h"
#import "ZFLCoreBridge.h"
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"

@implementation ZFLRichComposerView {
    UIView *_pillView;
    UIView *_bannerView;
    UIView *_bannerBar;
    UILabel *_bannerTitle;
    UILabel *_bannerPreview;
    UIButton *_bannerClose;
    UIScrollView *_mentionBar;
    NSMutableArray<UIButton *> *_mentionButtons;
    UIButton *_undoDraftButton;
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
        _mentionCandidates = @[];
        _mentionButtons = [NSMutableArray array];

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

        _mentionBar = [[UIScrollView alloc] init];
        _mentionBar.hidden = YES;
        _mentionBar.showsHorizontalScrollIndicator = NO;
        _mentionBar.layer.cornerRadius = 8.0;
        [self addSubview:_mentionBar];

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

        _undoDraftButton = [UIButton buttonWithType:UIButtonTypeSystem];
        _undoDraftButton.hidden = YES;
        _undoDraftButton.titleLabel.font = [UIFont systemFontOfSize:11.5 weight:UIFontWeightSemibold];
        [_undoDraftButton setTitle:@"Undo Draft" forState:UIControlStateNormal];
        _undoDraftButton.layer.cornerRadius = 10.0;
        [_undoDraftButton addTarget:self action:@selector(handleRestoreDraft) forControlEvents:UIControlEventTouchUpInside];
        _undoDraftButton.accessibilityLabel = @"Restore cleared draft";
        [_pillView addSubview:_undoDraftButton];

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
    [self refreshMentionSuggestions];
    [self updateActionState];
}

- (void)setCanRestoreDraft:(BOOL)canRestoreDraft {
    _canRestoreDraft = canRestoreDraft;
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
    _mentionBar.backgroundColor = p.surfaceColor;
    _undoDraftButton.backgroundColor = p.panelColor;
    [_undoDraftButton setTitleColor:p.accentColor forState:UIControlStateNormal];
    _readOnlyLabel.textColor = p.secondaryColor;

    for (UIButton *b in _mentionButtons) {
        b.backgroundColor = p.panelColor;
        [b setTitleColor:p.textColor forState:UIControlStateNormal];
    }

    [_attachButton setImage:[ZFLIcons imageForIcon:ZFLIconAttach size:20.0 color:p.secondaryColor] forState:UIControlStateNormal];
    [_pickerButton setImage:[ZFLIcons imageForIcon:ZFLIconEmoji size:20.0 color:p.secondaryColor] forState:UIControlStateNormal];
    [self updateActionState];
}

- (void)updateActionState {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    NSString *trimmed = [_textView.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    BOOL hasText = trimmed.length > 0;
    _placeholderLabel.hidden = _textView.text.length > 0;
    _undoDraftButton.hidden = hasText || !_canRestoreDraft || _readOnlyBannerActive;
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

- (void)refreshMentionSuggestions {
    for (UIButton *b in _mentionButtons) [b removeFromSuperview];
    [_mentionButtons removeAllObjects];

    NSString *txt = _textView.text ?: @"";
    NSRange atRange = [txt rangeOfString:@"@" options:NSBackwardsSearch];
    if (atRange.location == NSNotFound) {
        _mentionBar.hidden = YES;
        [self setNeedsLayout];
        return;
    }
    NSString *token = [txt substringFromIndex:atRange.location + 1];
    if ([token containsString:@" "] || [token containsString:@"\n"]) {
        _mentionBar.hidden = YES;
        [self setNeedsLayout];
        return;
    }

    NSMutableArray<NSDictionary *> *matches = [NSMutableArray array];
    NSDictionary *allCheck = [ZFLCoreBridge mentionsRewrite:@{@"op": @"query_matches", @"alias": @"everyone", @"query": token}];
    if ([allCheck[@"query_matches"] boolValue]) {
        [matches addObject:@{@"insert": @"@all ", @"title": @"@all (everyone)"}];
    }
    NSString *needle = token.lowercaseString;
    for (NSDictionary *cand in _mentionCandidates) {
        NSString *name = [cand[@"name"] isKindOfClass:[NSString class]] ? cand[@"name"] : @"";
        NSString *uid = [cand[@"id"] isKindOfClass:[NSString class]] ? cand[@"id"] : @"";
        if (!name.length && !uid.length) continue;
        if (!needle.length || [name.lowercaseString containsString:needle] || [uid.lowercaseString containsString:needle]) {
            NSString *handle = name.length ? name : [[uid componentsSeparatedByString:@"@"] firstObject];
            [matches addObject:@{@"insert": [NSString stringWithFormat:@"@%@ ", handle], @"title": [NSString stringWithFormat:@"@%@", handle]}];
        }
        if (matches.count >= 8) break;
    }

    _mentionBar.hidden = (matches.count == 0);
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    CGFloat x = 6.0;
    for (NSUInteger i = 0; i < matches.count; i++) {
        NSDictionary *m = matches[i];
        UIButton *btn = [UIButton buttonWithType:UIButtonTypeSystem];
        [btn setTitle:m[@"title"] forState:UIControlStateNormal];
        btn.titleLabel.font = [UIFont systemFontOfSize:12.0 weight:UIFontWeightSemibold];
        btn.backgroundColor = p.panelColor;
        [btn setTitleColor:p.textColor forState:UIControlStateNormal];
        btn.layer.cornerRadius = 11.0;
        btn.contentEdgeInsets = UIEdgeInsetsMake(3.0, 10.0, 3.0, 10.0);
        [btn sizeToFit];
        CGRect f = btn.frame;
        btn.frame = CGRectMake(x, 4.0, MAX(54.0, f.size.width + 6.0), 26.0);
        x += CGRectGetWidth(btn.frame) + 6.0;
        btn.accessibilityHint = m[@"insert"];
        [btn addTarget:self action:@selector(onTapMentionCandidate:) forControlEvents:UIControlEventTouchUpInside];
        [_mentionBar addSubview:btn];
        [_mentionButtons addObject:btn];
    }
    _mentionBar.contentSize = CGSizeMake(MAX(x, 120.0), 34.0);
    [self setNeedsLayout];
}

- (void)onTapMentionCandidate:(UIButton *)sender {
    NSString *ins = sender.accessibilityHint ?: @"";
    NSString *txt = _textView.text ?: @"";
    NSRange atRange = [txt rangeOfString:@"@" options:NSBackwardsSearch];
    if (atRange.location != NSNotFound && ins.length) {
        NSString *prefix = [txt substringToIndex:atRange.location];
        _textView.text = [prefix stringByAppendingString:ins];
        [self refreshMentionSuggestions];
        [self updateActionState];
        [self.delegate richComposer:self didChangeText:_textView.text ?: @""];
    }
}

- (CGFloat)preferredHeightForWidth:(CGFloat)width {
    if (_readOnlyBannerActive) return 52.0;
    CGFloat innerW = fmax(120.0, width - 28.0 - 120.0);
    CGSize sz = [_textView sizeThatFits:CGSizeMake(innerW, 132.0)];
    CGFloat pillH = fmax(48.0, fmin(132.0, sz.height + 8.0));
    CGFloat bannerH = _bannerView.hidden ? 0.0 : 48.0;
    CGFloat mentionH = _mentionBar.hidden ? 0.0 : 38.0;
    return pillH + bannerH + mentionH + 16.0;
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
    if (!_mentionBar.hidden) {
        _mentionBar.frame = CGRectMake(14.0, y, w - 28.0, 34.0);
        y += 38.0;
    }
    CGFloat pillH = fmax(48.0, h - y - 8.0);
    _pillView.frame = CGRectMake(14.0, y, w - 28.0, pillH);
    CGFloat pw = _pillView.bounds.size.width;
    _attachButton.frame = CGRectMake(6.0, pillH - 42.0, ZFLMetricComposerControl, ZFLMetricComposerControl);
    _pickerButton.frame = CGRectMake(42.0, pillH - 42.0, ZFLMetricComposerControl, ZFLMetricComposerControl);
    _actionButton.frame = CGRectMake(pw - 42.0, pillH - 42.0, ZFLMetricComposerControl, ZFLMetricComposerControl);
    CGFloat undoW = _undoDraftButton.hidden ? 0.0 : 82.0;
    _undoDraftButton.frame = CGRectMake(pw - 42.0 - undoW - 4.0, pillH - 36.0, undoW, 26.0);
    CGFloat textEnd = _undoDraftButton.hidden ? 128.0 : (128.0 + undoW + 6.0);
    _textView.frame = CGRectMake(82.0, 4.0, MAX(60.0, pw - textEnd), pillH - 8.0);
    _placeholderLabel.frame = CGRectMake(86.0, 12.0, MAX(60.0, pw - textEnd - 8.0), 22.0);
}

- (void)textViewDidChange:(UITextView *)textView {
    [self refreshMentionSuggestions];
    [self updateActionState];
    [self.delegate richComposer:self didChangeText:textView.text ?: @""];
}

- (BOOL)textView:(UITextView *)textView shouldChangeTextInRange:(NSRange)range replacementText:(NSString *)text {
    (void)range;
    if (_enterSendsMessage && [text isEqualToString:@"\n"]) {
        [self handlePrimaryAction];
        return NO;
    }
    return YES;
}

- (void)handlePrimaryAction {
    NSString *trimmed = [_textView.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    if (trimmed.length > 0) {
        NSDictionary *rewritten = [ZFLCoreBridge mentionsRewrite:@{@"text": _textView.text ?: @"", @"alias": @"everyone"}];
        NSString *payload = [rewritten[@"text"] isKindOfClass:[NSString class]] ? rewritten[@"text"] : [_textView.text copy];
        _textView.text = @"";
        [self refreshMentionSuggestions];
        [self updateActionState];
        [self.delegate richComposer:self didSubmitText:payload];
    } else {
        [self.delegate richComposerDidTapVoiceButton:self];
    }
}

- (void)handleRestoreDraft {
    if ([self.delegate respondsToSelector:@selector(richComposerDidTapRestoreDraft:)]) {
        [self.delegate richComposerDidTapRestoreDraft:self];
    }
}

- (void)handleAttach { [self.delegate richComposerDidTapAttach:self]; }
- (void)handlePicker { [self.delegate richComposerDidTapStickerPicker:self]; }
- (void)handleDismissBanner { [self.delegate richComposerDidDismissBanner:self]; }

@end
