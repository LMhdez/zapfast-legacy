#import "ZFLPinBannerView.h"
#import "ZFLCoreBridge.h"
#import "ZFLDesignTokens.h"

@implementation ZFLPinBannerView {
    UIView *_accentBar;
    UILabel *_titleLabel;
    UILabel *_previewLabel;
    UIButton *_unpinButton;
    UIView *_bottomRule;
    NSArray<NSString *> *_pinnedIds;
    NSDictionary<NSString *, NSString *> *_previews;
    NSUInteger _activeIndex;
}

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        _pinnedIds = @[];
        _previews = @{};
        _accentBar = [[UIView alloc] initWithFrame:CGRectZero];
        [self addSubview:_accentBar];

        _titleLabel = [[UILabel alloc] initWithFrame:CGRectZero];
        _titleLabel.font = [UIFont systemFontOfSize:11.0 weight:UIFontWeightSemibold];
        [self addSubview:_titleLabel];

        _previewLabel = [[UILabel alloc] initWithFrame:CGRectZero];
        _previewLabel.font = [UIFont systemFontOfSize:12.5];
        _previewLabel.lineBreakMode = NSLineBreakByTruncatingTail;
        [self addSubview:_previewLabel];

        _unpinButton = [UIButton buttonWithType:UIButtonTypeSystem];
        [_unpinButton setTitle:@"Unpin" forState:UIControlStateNormal];
        _unpinButton.titleLabel.font = [UIFont systemFontOfSize:11.5 weight:UIFontWeightMedium];
        [_unpinButton addTarget:self action:@selector(onUnpin:) forControlEvents:UIControlEventTouchUpInside];
        _unpinButton.accessibilityLabel = @"Unpin active pinned message";
        [self addSubview:_unpinButton];

        _bottomRule = [[UIView alloc] initWithFrame:CGRectZero];
        [self addSubview:_bottomRule];

        UITapGestureRecognizer *tap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(onTapBanner:)];
        [self addGestureRecognizer:tap];
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(onTheme:) name:ZFLThemeDidChangeNotification object:nil];
        [self reloadTheme];
    }
    return self;
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)onTheme:(NSNotification *)note {
    (void)note;
    [self reloadTheme];
}

- (nullable NSString *)activeMessageId {
    if (_pinnedIds.count == 0) return nil;
    NSUInteger idx = _activeIndex % _pinnedIds.count;
    return _pinnedIds[idx];
}

- (void)setPinnedIds:(NSArray<NSString *> *)pinnedIds previews:(NSDictionary<NSString *, NSString *> *)previews activeIndex:(NSUInteger)activeIndex {
    _pinnedIds = [pinnedIds copy] ?: @[];
    _previews = [previews copy] ?: @{};
    _activeIndex = _pinnedIds.count ? (activeIndex % _pinnedIds.count) : 0;
    [self updateText];
}

- (void)updateText {
    if (_pinnedIds.count == 0) {
        self.hidden = YES;
        return;
    }
    self.hidden = NO;
    NSUInteger idx = _activeIndex % _pinnedIds.count;
    NSString *mid = _pinnedIds[idx];
    NSString *preview = [_previews[mid] isKindOfClass:[NSString class]] ? _previews[mid] : @"Pinned message";
    _titleLabel.text = [NSString stringWithFormat:@"Pinned %lu of %lu (tap to jump/cycle)", (unsigned long)(idx + 1), (unsigned long)_pinnedIds.count];
    _previewLabel.text = preview.length ? preview : @"Pinned message";
}

- (void)onTapBanner:(UITapGestureRecognizer *)gr {
    (void)gr;
    NSString *currentId = self.activeMessageId;
    if (!currentId.length) return;
    [self.delegate pinBanner:self didTapJumpToMessageId:currentId];
    if (_pinnedIds.count > 1) {
        NSDictionary *res = [ZFLCoreBridge pinBannerOp:@{
            @"op": @"cycle",
            @"pinned_ids": _pinnedIds,
            @"active_index": @(_activeIndex),
        }];
        if ([res[@"active_index"] isKindOfClass:[NSNumber class]]) {
            _activeIndex = [res[@"active_index"] unsignedIntegerValue];
            [self updateText];
        }
    }
}

- (void)onUnpin:(id)sender {
    (void)sender;
    NSString *currentId = self.activeMessageId;
    if (currentId.length) {
        [self.delegate pinBanner:self didRequestUnpinMessageId:currentId];
    }
}

- (void)reloadTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.backgroundColor = p.panelColor;
    _accentBar.backgroundColor = p.accentColor;
    _titleLabel.textColor = p.accentColor;
    _previewLabel.textColor = p.textColor;
    [_unpinButton setTitleColor:p.secondaryColor forState:UIControlStateNormal];
    _bottomRule.backgroundColor = p.outlineColor;
}

- (void)layoutSubviews {
    [super layoutSubviews];
    CGFloat w = CGRectGetWidth(self.bounds);
    CGFloat h = CGRectGetHeight(self.bounds);
    _accentBar.frame = CGRectMake(10.0, 6.0, 3.0, MAX(12.0, h - 12.0));
    CGFloat unpinW = 52.0;
    _unpinButton.frame = CGRectMake(MAX(0.0, w - unpinW - 8.0), floor((h - 28.0) * 0.5), unpinW, 28.0);
    CGFloat textX = 20.0;
    CGFloat textW = MAX(80.0, CGRectGetMinX(_unpinButton.frame) - textX - 6.0);
    _titleLabel.frame = CGRectMake(textX, 4.0, textW, 14.0);
    _previewLabel.frame = CGRectMake(textX, 18.0, textW, 16.0);
    _bottomRule.frame = CGRectMake(0.0, MAX(0.0, h - 0.5), w, 0.5);
}

@end
