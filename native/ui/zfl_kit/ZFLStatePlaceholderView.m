#import "ZFLStatePlaceholderView.h"
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"

@implementation ZFLStatePlaceholderView {
    UIImageView *_iconView;
    UIActivityIndicatorView *_spinner;
    UILabel *_titleLabel;
    UILabel *_subtitleLabel;
    UIButton *_actionButton;
}

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        _iconView = [[UIImageView alloc] init];
        _iconView.contentMode = UIViewContentModeScaleAspectFit;
        [self addSubview:_iconView];

        _spinner = [[UIActivityIndicatorView alloc] initWithActivityIndicatorStyle:UIActivityIndicatorViewStyleWhiteLarge];
        _spinner.hidesWhenStopped = YES;
        [self addSubview:_spinner];

        _titleLabel = [[UILabel alloc] init];
        _titleLabel.textAlignment = NSTextAlignmentCenter;
        _titleLabel.numberOfLines = 0;
        [self addSubview:_titleLabel];

        _subtitleLabel = [[UILabel alloc] init];
        _subtitleLabel.textAlignment = NSTextAlignmentCenter;
        _subtitleLabel.numberOfLines = 0;
        [self addSubview:_subtitleLabel];

        _actionButton = [UIButton buttonWithType:UIButtonTypeSystem];
        _actionButton.layer.cornerRadius = 8.0;
        _actionButton.contentEdgeInsets = UIEdgeInsetsMake(8.0, 18.0, 8.0, 18.0);
        _actionButton.hidden = YES;
        [_actionButton addTarget:self action:@selector(handleAction) forControlEvents:UIControlEventTouchUpInside];
        [self addSubview:_actionButton];

        [self applyTheme];
        [[NSNotificationCenter defaultCenter] addObserver:self
                                                 selector:@selector(applyTheme)
                                                     name:ZFLThemeDidChangeNotification
                                                   object:nil];
    }
    return self;
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)configureWithKind:(ZFLPlaceholderKind)kind
                    title:(NSString *)title
                 subtitle:(nullable NSString *)subtitle
              actionTitle:(nullable NSString *)actionTitle
                 onAction:(nullable void (^)(void))onAction {
    _kind = kind;
    _titleText = [title copy];
    _subtitleText = [subtitle copy];
    _actionTitle = [actionTitle copy];
    _onAction = [onAction copy];

    _titleLabel.text = title ?: @"";
    _subtitleLabel.text = subtitle ?: @"";
    _subtitleLabel.hidden = (subtitle.length == 0);

    if (actionTitle.length > 0 && onAction != nil) {
        [_actionButton setTitle:actionTitle forState:UIControlStateNormal];
        _actionButton.hidden = NO;
    } else {
        _actionButton.hidden = YES;
    }

    if (kind == ZFLPlaceholderKindLoading) {
        _iconView.hidden = YES;
        [_spinner startAnimating];
    } else {
        [_spinner stopAnimating];
        _iconView.hidden = NO;
    }
    [self applyTheme];
    [self setNeedsLayout];
}

- (ZFLIconKind)iconForKind:(ZFLPlaceholderKind)kind {
    switch (kind) {
        case ZFLPlaceholderKindLocked: return ZFLIconLocked;
        case ZFLPlaceholderKindOffline:
        case ZFLPlaceholderKindDisconnected:
        case ZFLPlaceholderKindError: return ZFLIconAccount;
        case ZFLPlaceholderKindEmpty:
        case ZFLPlaceholderKindLoading:
        default: return ZFLIconChats;
    }
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.backgroundColor = p.panelColor;
    _titleLabel.font = [UIFont systemFontOfSize:17.0 weight:UIFontWeightSemibold];
    _titleLabel.textColor = p.textColor;
    _subtitleLabel.font = [p bodyFont];
    _subtitleLabel.textColor = p.secondaryColor;
    _spinner.color = p.accentColor;

    UIColor *iconColor = (_kind == ZFLPlaceholderKindError) ? p.dangerColor
        : ((_kind == ZFLPlaceholderKindOffline || _kind == ZFLPlaceholderKindDisconnected) ? p.warningColor : p.dimColor);
    _iconView.image = [ZFLIcons imageForIcon:[self iconForKind:_kind] size:36.0 color:iconColor];

    _actionButton.backgroundColor = p.accentColor;
    [_actionButton setTitleColor:p.onAccentColor forState:UIControlStateNormal];
    _actionButton.titleLabel.font = [p buttonFont];
}

- (void)layoutSubviews {
    [super layoutSubviews];
    CGFloat w = self.bounds.size.width;
    CGFloat h = self.bounds.size.height;
    CGFloat maxW = fmin(360.0, fmax(160.0, w - 48.0));
    CGFloat x = floor((w - maxW) * 0.5);

    CGSize titleSz = [_titleLabel sizeThatFits:CGSizeMake(maxW, 120.0)];
    CGSize subSz = _subtitleLabel.hidden ? CGSizeZero : [_subtitleLabel sizeThatFits:CGSizeMake(maxW, 160.0)];
    CGFloat btnH = _actionButton.hidden ? 0.0 : ZFLMetricMinTouchTarget;

    CGFloat totalH = 40.0 + 12.0 + titleSz.height + (subSz.height > 0 ? 8.0 + subSz.height : 0.0) + (btnH > 0 ? 16.0 + btnH : 0.0);
    CGFloat y = fmax(24.0, floor((h - totalH) * 0.44));

    CGRect iconRect = CGRectMake(floor((w - 40.0) * 0.5), y, 40.0, 40.0);
    _iconView.frame = iconRect;
    _spinner.center = CGPointMake(CGRectGetMidX(iconRect), CGRectGetMidY(iconRect));
    y += 52.0;

    _titleLabel.frame = CGRectMake(x, y, maxW, titleSz.height);
    y += titleSz.height;

    if (!_subtitleLabel.hidden) {
        y += 8.0;
        _subtitleLabel.frame = CGRectMake(x, y, maxW, subSz.height);
        y += subSz.height;
    }
    if (!_actionButton.hidden) {
        y += 16.0;
        CGSize bSz = [_actionButton sizeThatFits:CGSizeMake(maxW, btnH)];
        CGFloat bw = fmin(maxW, fmax(140.0, bSz.width));
        _actionButton.frame = CGRectMake(floor((w - bw) * 0.5), y, bw, btnH);
    }
}

- (void)handleAction {
    if (self.onAction) self.onAction();
}

@end
