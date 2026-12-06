#import "ZFLChatFilterBar.h"
#import "ZFLDesignTokens.h"

@implementation ZFLChatFilterBar {
    UIScrollView *_scrollView;
    NSMutableArray<UIButton *> *_buttons;
    NSArray<NSDictionary *> *_labels;
    UIButton *_manageLabelsButton;
    ZFLChatFilterChipKind _selectedChip;
    NSString *_selectedLabelId;
}

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        _buttons = [NSMutableArray array];
        _labels = @[];
        _selectedChip = ZFLChatFilterChipAll;
        _scrollView = [[UIScrollView alloc] initWithFrame:self.bounds];
        _scrollView.showsHorizontalScrollIndicator = NO;
        _scrollView.alwaysBounceHorizontal = YES;
        [self addSubview:_scrollView];

        _manageLabelsButton = [UIButton buttonWithType:UIButtonTypeSystem];
        [_manageLabelsButton setTitle:@"Labels ▾" forState:UIControlStateNormal];
        _manageLabelsButton.titleLabel.font = [UIFont systemFontOfSize:12.0 weight:UIFontWeightMedium];
        _manageLabelsButton.layer.cornerRadius = 13.0;
        _manageLabelsButton.contentEdgeInsets = UIEdgeInsetsMake(4.0, 10.0, 4.0, 10.0);
        [_manageLabelsButton addTarget:self action:@selector(onManageLabels:) forControlEvents:UIControlEventTouchUpInside];
        _manageLabelsButton.accessibilityLabel = @"Manage chat labels";
        [self addSubview:_manageLabelsButton];

        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(onThemeDidChange:) name:ZFLThemeDidChangeNotification object:nil];
        [self rebuildChips];
        [self reloadTheme];
    }
    return self;
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)onThemeDidChange:(NSNotification *)note {
    (void)note;
    [self reloadTheme];
}

- (void)setCustomLabels:(NSArray<NSDictionary *> *)labels {
    _labels = [labels copy] ?: @[];
    [self rebuildChips];
    [self reloadTheme];
    [self setNeedsLayout];
}

- (void)selectChip:(ZFLChatFilterChipKind)chip labelId:(nullable NSString *)labelId {
    _selectedChip = chip;
    _selectedLabelId = [labelId copy];
    [self reloadTheme];
}

- (void)rebuildChips {
    for (UIButton *b in _buttons) {
        [b removeFromSuperview];
    }
    [_buttons removeAllObjects];

    NSArray<NSDictionary *> *builtins = @[
        @{@"title": @"All", @"chip": @(ZFLChatFilterChipAll)},
        @{@"title": @"Unread", @"chip": @(ZFLChatFilterChipUnread)},
        @{@"title": @"Favorites", @"chip": @(ZFLChatFilterChipFavorites)},
        @{@"title": @"Groups", @"chip": @(ZFLChatFilterChipGroups)},
        @{@"title": @"Archived", @"chip": @(ZFLChatFilterChipArchived)},
        @{@"title": @"Locked", @"chip": @(ZFLChatFilterChipLocked)},
    ];

    NSInteger tag = 0;
    for (NSDictionary *entry in builtins) {
        UIButton *btn = [UIButton buttonWithType:UIButtonTypeCustom];
        [btn setTitle:entry[@"title"] forState:UIControlStateNormal];
        btn.titleLabel.font = [UIFont systemFontOfSize:12.5 weight:UIFontWeightSemibold];
        btn.layer.cornerRadius = 14.0;
        btn.layer.borderWidth = 1.0;
        btn.contentEdgeInsets = UIEdgeInsetsMake(5.0, 12.0, 5.0, 12.0);
        btn.tag = [entry[@"chip"] integerValue];
        btn.accessibilityIdentifier = [NSString stringWithFormat:@"zfl.filter.%@", entry[@"title"]];
        [btn addTarget:self action:@selector(onChipTapped:) forControlEvents:UIControlEventTouchUpInside];
        [_scrollView addSubview:btn];
        [_buttons addObject:btn];
        tag++;
    }
    (void)tag;

    NSInteger idx = 100;
    for (NSDictionary *lbl in _labels) {
        NSString *name = [lbl[@"name"] isKindOfClass:[NSString class]] ? lbl[@"name"] : @"Label";
        UIButton *btn = [UIButton buttonWithType:UIButtonTypeCustom];
        [btn setTitle:[NSString stringWithFormat:@"• %@", name] forState:UIControlStateNormal];
        btn.titleLabel.font = [UIFont systemFontOfSize:12.5 weight:UIFontWeightMedium];
        btn.layer.cornerRadius = 14.0;
        btn.layer.borderWidth = 1.0;
        btn.contentEdgeInsets = UIEdgeInsetsMake(5.0, 12.0, 5.0, 12.0);
        btn.tag = idx++;
        [btn addTarget:self action:@selector(onLabelTapped:) forControlEvents:UIControlEventTouchUpInside];
        [_scrollView addSubview:btn];
        [_buttons addObject:btn];
    }
}

- (void)onChipTapped:(UIButton *)sender {
    _selectedChip = (ZFLChatFilterChipKind)sender.tag;
    _selectedLabelId = nil;
    [self reloadTheme];
    [self.delegate chatFilterBar:self didSelectChip:_selectedChip labelId:nil];
}

- (void)onLabelTapped:(UIButton *)sender {
    NSInteger idx = sender.tag - 100;
    if (idx >= 0 && (NSUInteger)idx < _labels.count) {
        NSString *lid = [_labels[(NSUInteger)idx][@"id"] isKindOfClass:[NSString class]] ? _labels[(NSUInteger)idx][@"id"] : nil;
        if (lid.length) {
            _selectedLabelId = [lid copy];
            _selectedChip = ZFLChatFilterChipAll;
            [self reloadTheme];
            [self.delegate chatFilterBar:self didSelectChip:_selectedChip labelId:_selectedLabelId];
        }
    }
}

- (void)onManageLabels:(id)sender {
    (void)sender;
    [self.delegate chatFilterBarDidRequestManageLabels:self];
}

- (void)reloadTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.backgroundColor = p.panelColor;
    _scrollView.backgroundColor = p.panelColor;
    _manageLabelsButton.backgroundColor = p.surfaceColor;
    [_manageLabelsButton setTitleColor:p.accentColor forState:UIControlStateNormal];

    for (UIButton *btn in _buttons) {
        BOOL active = NO;
        if (btn.tag >= 100) {
            NSInteger idx = btn.tag - 100;
            if (idx >= 0 && (NSUInteger)idx < _labels.count) {
                NSString *lid = _labels[(NSUInteger)idx][@"id"];
                active = (_selectedLabelId.length && [lid isEqualToString:_selectedLabelId]);
            }
        } else {
            active = (!_selectedLabelId.length && btn.tag == _selectedChip);
        }
        btn.backgroundColor = active ? p.accentColor : p.surfaceColor;
        btn.layer.borderColor = (active ? p.accentColor : p.outlineColor).CGColor;
        [btn setTitleColor:(active ? p.onAccentColor : p.textColor) forState:UIControlStateNormal];
    }
}

- (void)layoutSubviews {
    [super layoutSubviews];
    CGFloat w = CGRectGetWidth(self.bounds);
    CGFloat h = CGRectGetHeight(self.bounds);
    CGFloat manageW = 74.0;
    _manageLabelsButton.frame = CGRectMake(MAX(0.0, w - manageW - 8.0), floor((h - 28.0) * 0.5), manageW, 28.0);
    _scrollView.frame = CGRectMake(0.0, 0.0, MAX(0.0, w - manageW - 14.0), h);

    CGFloat x = 10.0;
    for (UIButton *btn in _buttons) {
        CGSize fit = [btn sizeThatFits:CGSizeMake(220.0, 28.0)];
        CGFloat bw = MAX(48.0, fit.width);
        btn.frame = CGRectMake(x, floor((h - 28.0) * 0.5), bw, 28.0);
        x += bw + 6.0;
    }
    _scrollView.contentSize = CGSizeMake(MAX(x + 6.0, CGRectGetWidth(_scrollView.bounds)), h);
}

@end
