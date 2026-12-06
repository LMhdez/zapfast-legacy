#import "ZFLNavigationRailView.h"
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"

@implementation ZFLNavigationRailView {
    NSMutableDictionary<NSNumber *, UIButton *> *_buttons;
    NSMutableDictionary<NSNumber *, UIView *> *_plates;
    NSMutableDictionary<NSNumber *, UILabel *> *_badges;
    UIView *_divider;
    UIView *_rightBorder;
    UIButton *_avatarButton;
    UILabel *_avatarLabel;
    UIView *_statusDot;
}

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        _buttons = [NSMutableDictionary dictionary];
        _plates = [NSMutableDictionary dictionary];
        _badges = [NSMutableDictionary dictionary];
        [self buildItems];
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

- (void)buildItems {
    NSArray<NSNumber *> *topDestinations = @[
        @(ZFLRailDestinationChats),
        @(ZFLRailDestinationCalls),
        @(ZFLRailDestinationStarred),
        @(ZFLRailDestinationArchived),
        @(ZFLRailDestinationLocked),
    ];
    for (NSNumber *dest in topDestinations) {
        [self addItemForDestination:[dest integerValue]];
    }

    _divider = [[UIView alloc] init];
    [self addSubview:_divider];

    [self addItemForDestination:ZFLRailDestinationSettings];

    _avatarButton = [UIButton buttonWithType:UIButtonTypeCustom];
    _avatarButton.layer.cornerRadius = ZFLMetricRailAvatar / 2.0;
    _avatarButton.clipsToBounds = YES;
    _avatarButton.accessibilityLabel = @"Account Switcher";
    [_avatarButton addTarget:self action:@selector(handleAccountTap:) forControlEvents:UIControlEventTouchUpInside];
    UILongPressGestureRecognizer *lp = [[UILongPressGestureRecognizer alloc] initWithTarget:self action:@selector(handleAccountLongPress:)];
    [_avatarButton addGestureRecognizer:lp];
    [self addSubview:_avatarButton];

    _avatarLabel = [[UILabel alloc] init];
    _avatarLabel.textAlignment = NSTextAlignmentCenter;
    _avatarLabel.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightSemibold];
    _avatarLabel.text = @"Z";
    [_avatarButton addSubview:_avatarLabel];

    _statusDot = [[UIView alloc] init];
    _statusDot.layer.cornerRadius = 4.5;
    _statusDot.layer.borderWidth = 1.5;
    [self addSubview:_statusDot];

    _rightBorder = [[UIView alloc] init];
    [self addSubview:_rightBorder];
}

- (void)addItemForDestination:(ZFLRailDestination)dest {
    UIView *plate = [[UIView alloc] init];
    plate.layer.cornerRadius = 10.0;
    plate.userInteractionEnabled = NO;
    [self addSubview:plate];
    _plates[@(dest)] = plate;

    UIButton *btn = [UIButton buttonWithType:UIButtonTypeCustom];
    btn.tag = dest;
    btn.accessibilityLabel = [self accessibilityLabelForDestination:dest];
    [btn addTarget:self action:@selector(handleItemTap:) forControlEvents:UIControlEventTouchUpInside];
    [self addSubview:btn];
    _buttons[@(dest)] = btn;

    UILabel *badge = [[UILabel alloc] init];
    badge.font = [UIFont systemFontOfSize:10.0 weight:UIFontWeightBold];
    badge.textAlignment = NSTextAlignmentCenter;
    badge.layer.cornerRadius = 8.0;
    badge.clipsToBounds = YES;
    badge.hidden = YES;
    [self addSubview:badge];
    _badges[@(dest)] = badge;
}

- (NSString *)accessibilityLabelForDestination:(ZFLRailDestination)dest {
    switch (dest) {
        case ZFLRailDestinationChats: return @"Chats";
        case ZFLRailDestinationCalls: return @"Calls";
        case ZFLRailDestinationStarred: return @"Starred";
        case ZFLRailDestinationArchived: return @"Archived";
        case ZFLRailDestinationLocked: return @"Locked Chats";
        case ZFLRailDestinationSettings: return @"Settings";
        case ZFLRailDestinationAccount: return @"Account";
    }
}

- (ZFLIconKind)iconForDestination:(ZFLRailDestination)dest {
    switch (dest) {
        case ZFLRailDestinationChats: return ZFLIconChats;
        case ZFLRailDestinationCalls: return ZFLIconCalls;
        case ZFLRailDestinationStarred: return ZFLIconStarred;
        case ZFLRailDestinationArchived: return ZFLIconArchived;
        case ZFLRailDestinationLocked: return ZFLIconLocked;
        case ZFLRailDestinationSettings: return ZFLIconSettings;
        case ZFLRailDestinationAccount: return ZFLIconAccount;
    }
}

- (void)layoutSubviews {
    [super layoutSubviews];
    CGFloat w = self.bounds.size.width;
    CGFloat h = self.bounds.size.height;
    CGFloat y = 14.0;
    NSArray<NSNumber *> *top = @[
        @(ZFLRailDestinationChats),
        @(ZFLRailDestinationCalls),
        @(ZFLRailDestinationStarred),
        @(ZFLRailDestinationArchived),
        @(ZFLRailDestinationLocked),
    ];
    for (NSNumber *dest in top) {
        [self layoutItem:[dest integerValue] atY:y width:w];
        y += ZFLMetricRailCell + 4.0;
    }

    _divider.frame = CGRectMake((w - 24.0) / 2.0, y + 4.0, 24.0, 1.0);

    CGFloat bottomY = h - 16.0 - ZFLMetricRailAvatar;
    _avatarButton.frame = CGRectMake((w - ZFLMetricRailAvatar) / 2.0, bottomY, ZFLMetricRailAvatar, ZFLMetricRailAvatar);
    _avatarLabel.frame = _avatarButton.bounds;
    _statusDot.frame = CGRectMake(CGRectGetMaxX(_avatarButton.frame) - 8.0, CGRectGetMaxY(_avatarButton.frame) - 8.0, 9.0, 9.0);

    CGFloat settingsY = bottomY - 12.0 - ZFLMetricRailCell;
    [self layoutItem:ZFLRailDestinationSettings atY:settingsY width:w];
    _rightBorder.frame = CGRectMake(w - 1.0, 0.0, 1.0, h);
}

- (void)layoutItem:(ZFLRailDestination)dest atY:(CGFloat)y width:(CGFloat)w {
    UIView *plate = _plates[@(dest)];
    UIButton *btn = _buttons[@(dest)];
    UILabel *badge = _badges[@(dest)];
    plate.frame = CGRectMake((w - ZFLMetricRailPlate) / 2.0, y + (ZFLMetricRailCell - ZFLMetricRailPlate) / 2.0,
                             ZFLMetricRailPlate, ZFLMetricRailPlate);
    btn.frame = CGRectMake(0.0, y, w, ZFLMetricRailCell);
    CGFloat bw = badge.text.length > 2 ? 22.0 : 16.0;
    badge.frame = CGRectMake(CGRectGetMaxX(plate.frame) - bw / 2.0 - 2.0, plate.frame.origin.y - 3.0, bw, 16.0);
}

- (void)setSelectedDestination:(ZFLRailDestination)selectedDestination {
    _selectedDestination = selectedDestination;
    [self reloadTheme];
}

- (void)setBadgeCount:(NSUInteger)count forDestination:(ZFLRailDestination)destination {
    UILabel *badge = _badges[@(destination)];
    if (!badge) return;
    if (count == 0) {
        badge.hidden = YES;
        badge.text = @"";
    } else {
        badge.hidden = NO;
        badge.text = count > 99 ? @"99+" : [NSString stringWithFormat:@"%lu", (unsigned long)count];
    }
    [self setNeedsLayout];
}

- (void)setAccountInitials:(NSString *)initials avatarImage:(nullable UIImage *)avatar connected:(BOOL)connected {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    if (avatar) {
        [_avatarButton setImage:avatar forState:UIControlStateNormal];
        _avatarLabel.hidden = YES;
    } else {
        [_avatarButton setImage:nil forState:UIControlStateNormal];
        _avatarLabel.hidden = NO;
        _avatarLabel.text = initials.length > 0 ? [[initials substringToIndex:1] uppercaseString] : @"Z";
    }
    _statusDot.backgroundColor = connected ? p.accentColor : p.warningColor;
}

- (void)reloadTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.backgroundColor = p.panelColor;
    _divider.backgroundColor = p.outlineColor;
    _rightBorder.backgroundColor = p.outlineColor;
    _avatarButton.backgroundColor = p.surfaceColor;
    _avatarLabel.textColor = p.textColor;
    _statusDot.layer.borderColor = p.panelColor.CGColor;

    for (NSNumber *key in _buttons) {
        ZFLRailDestination dest = [key integerValue];
        BOOL selected = (dest == _selectedDestination);
        UIView *plate = _plates[key];
        UIButton *btn = _buttons[key];
        UILabel *badge = _badges[key];
        plate.backgroundColor = selected ? p.surfaceActiveColor : [UIColor clearColor];
        UIColor *iconColor = selected ? p.accentColor : p.secondaryColor;
        [btn setImage:[ZFLIcons imageForIcon:[self iconForDestination:dest] size:ZFLMetricRailIcon color:iconColor]
             forState:UIControlStateNormal];
        badge.backgroundColor = p.accentColor;
        badge.textColor = p.onAccentColor;
    }
}

- (void)handleItemTap:(UIButton *)sender {
    ZFLRailDestination dest = (ZFLRailDestination)sender.tag;
    [self setSelectedDestination:dest];
    [self.delegate navigationRail:self didSelectDestination:dest];
}

- (void)handleAccountTap:(id)sender {
    [self setSelectedDestination:ZFLRailDestinationAccount];
    [self.delegate navigationRail:self didSelectDestination:ZFLRailDestinationAccount];
}

- (void)handleAccountLongPress:(UILongPressGestureRecognizer *)gr {
    if (gr.state == UIGestureRecognizerStateBegan) {
        [self.delegate navigationRail:self didLongPressAccountFromRect:_avatarButton.frame];
    }
}

@end
