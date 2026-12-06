#import "ZFLStagingStripView.h"
#import "ZFLDesignTokens.h"

@implementation ZFLStagingStripView {
    UIScrollView *_scroll;
    UIButton *_sendAllBtn;
    NSMutableArray<UIView *> *_cards;
    NSArray<NSDictionary *> *_items;
    UIView *_topRule;
}

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        _cards = [NSMutableArray array];
        _items = @[];
        _scroll = [[UIScrollView alloc] initWithFrame:CGRectZero];
        _scroll.showsHorizontalScrollIndicator = NO;
        [self addSubview:_scroll];

        _sendAllBtn = [UIButton buttonWithType:UIButtonTypeSystem];
        _sendAllBtn.layer.cornerRadius = 14.0;
        _sendAllBtn.titleLabel.font = [UIFont systemFontOfSize:12.5 weight:UIFontWeightSemibold];
        [_sendAllBtn setTitle:@"Send All" forState:UIControlStateNormal];
        [_sendAllBtn addTarget:self action:@selector(onSendAll:) forControlEvents:UIControlEventTouchUpInside];
        _sendAllBtn.accessibilityLabel = @"Send all staged attachments";
        [self addSubview:_sendAllBtn];

        _topRule = [[UIView alloc] initWithFrame:CGRectZero];
        [self addSubview:_topRule];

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

- (void)setStagedItems:(NSArray<NSDictionary *> *)items {
    _items = [items copy] ?: @[];
    for (UIView *c in _cards) [c removeFromSuperview];
    [_cards removeAllObjects];

    self.hidden = (_items.count == 0);
    [_sendAllBtn setTitle:[NSString stringWithFormat:@"Send (%lu)", (unsigned long)_items.count] forState:UIControlStateNormal];

    for (NSUInteger i = 0; i < _items.count; i++) {
        NSDictionary *item = _items[i];
        UIView *card = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 72.0, 64.0)];
        card.layer.cornerRadius = 8.0;
        card.clipsToBounds = YES;
        card.layer.borderWidth = 1.0;

        UIImage *img = [item[@"image"] isKindOfClass:[UIImage class]] ? item[@"image"] : nil;
        NSString *title = [item[@"title"] isKindOfClass:[NSString class]] ? item[@"title"] : @"File";
        if (img) {
            UIImageView *iv = [[UIImageView alloc] initWithFrame:card.bounds];
            iv.contentMode = UIViewContentModeScaleAspectFill;
            iv.image = img;
            [card addSubview:iv];
        } else {
            UILabel *lbl = [[UILabel alloc] initWithFrame:CGRectInset(card.bounds, 4.0, 4.0)];
            lbl.font = [UIFont systemFontOfSize:10.5 weight:UIFontWeightMedium];
            lbl.numberOfLines = 3;
            lbl.textAlignment = NSTextAlignmentCenter;
            lbl.text = title;
            lbl.tag = 99;
            [card addSubview:lbl];
        }

        UIButton *rm = [UIButton buttonWithType:UIButtonTypeCustom];
        rm.frame = CGRectMake(50.0, 2.0, 20.0, 20.0);
        rm.backgroundColor = [[UIColor blackColor] colorWithAlphaComponent:0.65];
        rm.layer.cornerRadius = 10.0;
        [rm setTitle:@"×" forState:UIControlStateNormal];
        [rm setTitleColor:[UIColor whiteColor] forState:UIControlStateNormal];
        rm.titleLabel.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightBold];
        rm.tag = (NSInteger)i;
        [rm addTarget:self action:@selector(onRemove:) forControlEvents:UIControlEventTouchUpInside];
        rm.accessibilityLabel = [NSString stringWithFormat:@"Remove %@", title];
        [card addSubview:rm];

        if (img) {
            UIButton *ed = [UIButton buttonWithType:UIButtonTypeCustom];
            ed.frame = CGRectMake(2.0, 42.0, 36.0, 20.0);
            ed.backgroundColor = [[UIColor blackColor] colorWithAlphaComponent:0.65];
            ed.layer.cornerRadius = 6.0;
            [ed setTitle:@"Edit" forState:UIControlStateNormal];
            [ed setTitleColor:[UIColor whiteColor] forState:UIControlStateNormal];
            ed.titleLabel.font = [UIFont systemFontOfSize:10.0 weight:UIFontWeightSemibold];
            ed.tag = (NSInteger)i;
            [ed addTarget:self action:@selector(onEdit:) forControlEvents:UIControlEventTouchUpInside];
            ed.accessibilityLabel = [NSString stringWithFormat:@"Crop or rotate %@", title];
            [card addSubview:ed];
        }

        [_scroll addSubview:card];
        [_cards addObject:card];
    }
    [self reloadTheme];
    [self setNeedsLayout];
}

- (void)onRemove:(UIButton *)sender {
    [self.delegate stagingStrip:self didTapRemoveAtIndex:(NSUInteger)sender.tag];
}

- (void)onEdit:(UIButton *)sender {
    [self.delegate stagingStrip:self didTapEditAtIndex:(NSUInteger)sender.tag];
}

- (void)onSendAll:(id)sender {
    (void)sender;
    [self.delegate stagingStripDidTapSendAll:self];
}

- (void)reloadTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.backgroundColor = p.panelColor;
    _scroll.backgroundColor = p.panelColor;
    _topRule.backgroundColor = p.outlineColor;
    _sendAllBtn.backgroundColor = p.accentColor;
    [_sendAllBtn setTitleColor:p.onAccentColor forState:UIControlStateNormal];
    for (UIView *c in _cards) {
        c.backgroundColor = p.surfaceColor;
        c.layer.borderColor = p.outlineColor.CGColor;
        UILabel *lbl = (UILabel *)[c viewWithTag:99];
        if ([lbl isKindOfClass:[UILabel class]]) lbl.textColor = p.textColor;
    }
}

- (void)layoutSubviews {
    [super layoutSubviews];
    CGFloat w = CGRectGetWidth(self.bounds);
    CGFloat h = CGRectGetHeight(self.bounds);
    _topRule.frame = CGRectMake(0, 0, w, 0.5);
    CGFloat sendW = 84.0;
    _sendAllBtn.frame = CGRectMake(MAX(0.0, w - sendW - 10.0), floor((h - 32.0) * 0.5), sendW, 32.0);
    _scroll.frame = CGRectMake(8.0, 0.0, MAX(0.0, CGRectGetMinX(_sendAllBtn.frame) - 16.0), h);
    CGFloat x = 4.0;
    for (UIView *c in _cards) {
        c.frame = CGRectMake(x, floor((h - 64.0) * 0.5), 72.0, 64.0);
        x += 80.0;
    }
    _scroll.contentSize = CGSizeMake(MAX(x, CGRectGetWidth(_scroll.bounds)), h);
}

@end
