#import "ZFLVoiceBarView.h"
#import "ZFLDesignTokens.h"

@implementation ZFLVoiceBarView {
    UIButton *_playButton;
    UIButton *_jumpButton;
    UIButton *_speedButton;
    UIButton *_closeButton;
    UIProgressView *_progressView;
    UIView *_bottomRule;
    NSString *_dialogId;
    NSString *_messageId;
}

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        _playButton = [UIButton buttonWithType:UIButtonTypeSystem];
        _playButton.titleLabel.font = [UIFont systemFontOfSize:14.0 weight:UIFontWeightBold];
        [_playButton setTitle:@"▶" forState:UIControlStateNormal];
        [_playButton addTarget:self action:@selector(onPlay:) forControlEvents:UIControlEventTouchUpInside];
        _playButton.accessibilityLabel = @"Play or pause voice note";
        [self addSubview:_playButton];

        _jumpButton = [UIButton buttonWithType:UIButtonTypeSystem];
        _jumpButton.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
        _jumpButton.titleLabel.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightMedium];
        _jumpButton.titleLabel.lineBreakMode = NSLineBreakByTruncatingTail;
        [_jumpButton addTarget:self action:@selector(onJump:) forControlEvents:UIControlEventTouchUpInside];
        _jumpButton.accessibilityLabel = @"Jump to voice note chat";
        [self addSubview:_jumpButton];

        _speedButton = [UIButton buttonWithType:UIButtonTypeSystem];
        _speedButton.layer.cornerRadius = 11.0;
        _speedButton.titleLabel.font = [UIFont systemFontOfSize:11.5 weight:UIFontWeightSemibold];
        [_speedButton setTitle:@"1x" forState:UIControlStateNormal];
        [_speedButton addTarget:self action:@selector(onSpeed:) forControlEvents:UIControlEventTouchUpInside];
        _speedButton.accessibilityLabel = @"Cycle voice playback speed";
        [self addSubview:_speedButton];

        _closeButton = [UIButton buttonWithType:UIButtonTypeSystem];
        _closeButton.titleLabel.font = [UIFont systemFontOfSize:14.0 weight:UIFontWeightSemibold];
        [_closeButton setTitle:@"✕" forState:UIControlStateNormal];
        [_closeButton addTarget:self action:@selector(onClose:) forControlEvents:UIControlEventTouchUpInside];
        _closeButton.accessibilityLabel = @"Dismiss voice player bar";
        [self addSubview:_closeButton];

        _progressView = [[UIProgressView alloc] initWithProgressViewStyle:UIProgressViewStyleBar];
        [self addSubview:_progressView];

        _bottomRule = [[UIView alloc] initWithFrame:CGRectZero];
        [self addSubview:_bottomRule];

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

- (void)updateWithTitle:(NSString *)title
               dialogId:(nullable NSString *)dialogId
              messageId:(nullable NSString *)messageId
                playing:(BOOL)playing
              speedRate:(float)speedRate
               progress:(float)progress {
    _dialogId = [dialogId copy];
    _messageId = [messageId copy];
    [_playButton setTitle:(playing ? @"❚❚" : @"▶") forState:UIControlStateNormal];
    [_jumpButton setTitle:(title.length ? title : @"Voice Message") forState:UIControlStateNormal];
    NSString *spd = (speedRate >= 1.9f) ? @"2x" : ((speedRate >= 1.4f) ? @"1.5x" : @"1x");
    [_speedButton setTitle:spd forState:UIControlStateNormal];
    _progressView.progress = MAX(0.0f, MIN(1.0f, progress));
}

- (void)onPlay:(id)s { (void)s; [self.delegate voiceBarDidTogglePlayPause:self]; }
- (void)onSpeed:(id)s { (void)s; [self.delegate voiceBarDidCycleSpeed:self]; }
- (void)onJump:(id)s { (void)s; [self.delegate voiceBarDidTapJumpToChat:self]; }
- (void)onClose:(id)s { (void)s; [self.delegate voiceBarDidTapClose:self]; }

- (void)reloadTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.backgroundColor = p.panelColor;
    [_playButton setTitleColor:p.accentColor forState:UIControlStateNormal];
    [_jumpButton setTitleColor:p.textColor forState:UIControlStateNormal];
    _speedButton.backgroundColor = p.surfaceColor;
    [_speedButton setTitleColor:p.textColor forState:UIControlStateNormal];
    [_closeButton setTitleColor:p.secondaryColor forState:UIControlStateNormal];
    _progressView.progressTintColor = p.accentColor;
    _progressView.trackTintColor = p.outlineColor;
    _bottomRule.backgroundColor = p.outlineColor;
}

- (void)layoutSubviews {
    [super layoutSubviews];
    CGFloat w = CGRectGetWidth(self.bounds);
    CGFloat h = CGRectGetHeight(self.bounds);
    _playButton.frame = CGRectMake(8.0, 4.0, 34.0, h - 10.0);
    _closeButton.frame = CGRectMake(MAX(0.0, w - 36.0), 4.0, 30.0, h - 10.0);
    _speedButton.frame = CGRectMake(MAX(0.0, CGRectGetMinX(_closeButton.frame) - 48.0), floor((h - 24.0) * 0.5), 42.0, 24.0);
    CGFloat jx = CGRectGetMaxX(_playButton.frame) + 6.0;
    _jumpButton.frame = CGRectMake(jx, 4.0, MAX(60.0, CGRectGetMinX(_speedButton.frame) - jx - 8.0), h - 10.0);
    _progressView.frame = CGRectMake(0.0, MAX(0.0, h - 3.0), w, 2.0);
    _bottomRule.frame = CGRectMake(0.0, MAX(0.0, h - 0.5), w, 0.5);
}

@end
