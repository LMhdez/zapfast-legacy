#import "ZFLCallBannerView.h"
#import "ZFLDesignTokens.h"

@implementation ZFLCallBannerView {
    UILabel *_titleLbl;
    UIButton *_hangupBtn;
}

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        _titleLbl = [[UILabel alloc] initWithFrame:CGRectZero];
        _titleLbl.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightSemibold];
        [self addSubview:_titleLbl];

        _hangupBtn = [UIButton buttonWithType:UIButtonTypeSystem];
        [_hangupBtn setTitle:@"End" forState:UIControlStateNormal];
        _hangupBtn.titleLabel.font = [UIFont systemFontOfSize:12.5 weight:UIFontWeightBold];
        _hangupBtn.layer.cornerRadius = 12.0;
        [_hangupBtn addTarget:self action:@selector(onHangup:) forControlEvents:UIControlEventTouchUpInside];
        _hangupBtn.accessibilityLabel = @"End active call";
        [self addSubview:_hangupBtn];

        UITapGestureRecognizer *tap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(onTapReturn:)];
        [self addGestureRecognizer:tap];
        self.accessibilityLabel = @"Return to active call";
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

- (void)updateWithTitle:(NSString *)title subtitle:(NSString *)subtitle {
    NSString *sub = subtitle.length ? subtitle : @"Ongoing call";
    _titleLbl.text = [NSString stringWithFormat:@"Active Call · %@ · %@ (tap to return)", title.length ? title : @"Peer", sub];
}

- (void)onTapReturn:(id)sender {
    (void)sender;
    [self.delegate callBannerDidTapReturnToCall:self];
}

- (void)onHangup:(id)sender {
    (void)sender;
    [self.delegate callBannerDidTapHangup:self];
}

- (void)reloadTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.backgroundColor = p.accentColor;
    _titleLbl.textColor = p.onAccentColor;
    _hangupBtn.backgroundColor = p.dangerColor;
    [_hangupBtn setTitleColor:[UIColor whiteColor] forState:UIControlStateNormal];
}

- (void)layoutSubviews {
    [super layoutSubviews];
    CGFloat w = CGRectGetWidth(self.bounds);
    CGFloat h = CGRectGetHeight(self.bounds);
    _hangupBtn.frame = CGRectMake(MAX(0.0, w - 66.0), floor((h - 26.0) * 0.5), 54.0, 26.0);
    _titleLbl.frame = CGRectMake(14.0, 0.0, MAX(60.0, CGRectGetMinX(_hangupBtn.frame) - 22.0), h);
}

@end
