#import "ZFLCallsStageViewController.h"
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"

@implementation ZFLCallsStageViewController {
    UILabel *_titleLabel;
    UILabel *_subtitleLabel;
    UILabel *_tierBadge;
    UIView *_gridContainer;
    UIView *_pipPreviewView;
    UIView *_dockView;
    UIButton *_muteBtn;
    UIButton *_camBtn;
    UIButton *_switchBtn;
    UIButton *_routeBtn;
    UIButton *_hangupBtn;
    NSArray<NSString *> *_participants;
    CGPoint _pipNormalizedOrigin;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    _pipNormalizedOrigin = CGPointMake(0.72, 0.14);
    _participants = @[];

    _titleLabel = [[UILabel alloc] init];
    _titleLabel.textAlignment = NSTextAlignmentCenter;
    [self.view addSubview:_titleLabel];

    _subtitleLabel = [[UILabel alloc] init];
    _subtitleLabel.textAlignment = NSTextAlignmentCenter;
    [self.view addSubview:_subtitleLabel];

    _tierBadge = [[UILabel alloc] init];
    _tierBadge.font = [UIFont systemFontOfSize:11.0 weight:UIFontWeightMedium];
    _tierBadge.textAlignment = NSTextAlignmentCenter;
    _tierBadge.layer.cornerRadius = 8.0;
    _tierBadge.clipsToBounds = YES;
    [self.view addSubview:_tierBadge];

    _gridContainer = [[UIView alloc] init];
    [self.view addSubview:_gridContainer];

    _pipPreviewView = [[UIView alloc] init];
    _pipPreviewView.layer.cornerRadius = 10.0;
    _pipPreviewView.layer.borderWidth = 1.5;
    UIPanGestureRecognizer *pan = [[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(handlePiPPan:)];
    [_pipPreviewView addGestureRecognizer:pan];
    [self.view addSubview:_pipPreviewView];

    _dockView = [[UIView alloc] init];
    _dockView.layer.cornerRadius = 28.0;
    [self.view addSubview:_dockView];

    _muteBtn = [self dockButtonWithTitle:@"Mute" action:@selector(handleMute) danger:NO];
    _camBtn = [self dockButtonWithTitle:@"Cam" action:@selector(handleCam) danger:NO];
    _switchBtn = [self dockButtonWithTitle:@"Flip" action:@selector(handleSwitch) danger:NO];
    _routeBtn = [self dockButtonWithTitle:@"Audio" action:@selector(handleRoute) danger:NO];
    _hangupBtn = [self dockButtonWithTitle:@"End" action:@selector(handleHangup) danger:YES];

    [self applyTheme];
}

- (UIButton *)dockButtonWithTitle:(NSString *)title action:(SEL)sel danger:(BOOL)danger {
    UIButton *b = [UIButton buttonWithType:UIButtonTypeSystem];
    b.layer.cornerRadius = ZFLMetricCallControl / 2.0;
    [b setTitle:title forState:UIControlStateNormal];
    b.titleLabel.font = [UIFont systemFontOfSize:12.0 weight:UIFontWeightSemibold];
    [b addTarget:self action:sel forControlEvents:UIControlEventTouchUpInside];
    b.tag = danger ? 99 : 0;
    [_dockView addSubview:b];
    return b;
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.windowColor;
    _titleLabel.font = [p headingFont];
    _titleLabel.textColor = p.textColor;
    _subtitleLabel.font = [p bodyFont];
    _subtitleLabel.textColor = p.secondaryColor;
    _tierBadge.backgroundColor = p.surfaceColor;
    _tierBadge.textColor = p.dimColor;
    _pipPreviewView.backgroundColor = p.surfaceColor;
    _pipPreviewView.layer.borderColor = p.accentColor.CGColor;
    _dockView.backgroundColor = p.panelColor;

    for (UIButton *b in @[_muteBtn, _camBtn, _switchBtn, _routeBtn]) {
        b.backgroundColor = p.surfaceColor;
        [b setTitleColor:p.textColor forState:UIControlStateNormal];
    }
    _hangupBtn.backgroundColor = p.dangerColor;
    [_hangupBtn setTitleColor:[UIColor whiteColor] forState:UIControlStateNormal];
}

- (void)updateCallTitle:(NSString *)title subtitle:(NSString *)subtitle participantNames:(NSArray<NSString *> *)names {
    _titleLabel.text = title;
    _subtitleLabel.text = subtitle;
    _participants = names.count > 12 ? [names subarrayWithRange:NSMakeRange(0, 12)] : ([names copy] ?: @[]);
    for (UIView *sub in _gridContainer.subviews) [sub removeFromSuperview];
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    for (NSString *n in _participants) {
        UIView *tile = [[UIView alloc] init];
        tile.backgroundColor = p.surfaceColor;
        tile.layer.cornerRadius = 12.0;
        tile.layer.borderWidth = 1.0;
        tile.layer.borderColor = p.outlineColor.CGColor;
        UILabel *lbl = [[UILabel alloc] init];
        lbl.text = n;
        lbl.textColor = p.textColor;
        lbl.textAlignment = NSTextAlignmentCenter;
        lbl.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
        [tile addSubview:lbl];
        [_gridContainer addSubview:tile];
    }
    [self.view setNeedsLayout];
}

- (void)setBitrateTierLabel:(NSString *)tierLabel {
    _tierBadge.text = tierLabel;
    _tierBadge.hidden = (tierLabel.length == 0);
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGFloat w = self.view.bounds.size.width;
    CGFloat h = self.view.bounds.size.height;
    _titleLabel.frame = CGRectMake(24.0, 22.0, w - 48.0, 28.0);
    _subtitleLabel.frame = CGRectMake(24.0, 52.0, w - 48.0, 20.0);
    _tierBadge.frame = CGRectMake(w - 134.0, 24.0, 114.0, 22.0);

    _gridContainer.frame = CGRectMake(24.0, 86.0, w - 48.0, fmax(120.0, h - 190.0));
    NSArray<UIView *> *tiles = _gridContainer.subviews;
    if (tiles.count > 0) {
        NSUInteger cols = (tiles.count == 1) ? 1 : (tiles.count <= 4 ? 2 : (tiles.count <= 9 ? 3 : 4));
        NSUInteger rows = (tiles.count + cols - 1) / cols;
        CGFloat gw = _gridContainer.bounds.size.width;
        CGFloat gh = _gridContainer.bounds.size.height;
        CGFloat gap = 10.0;
        CGFloat tw = (gw - gap * (cols - 1)) / cols;
        CGFloat th = (gh - gap * (rows - 1)) / rows;
        for (NSUInteger i = 0; i < tiles.count; i++) {
            NSUInteger r = i / cols, c = i % cols;
            tiles[i].frame = CGRectMake(c * (tw + gap), r * (th + gap), tw, th);
        }
    }

    CGFloat pipW = fmax(96.0, w * 0.24);
    CGFloat pipH = pipW * 0.75;
    _pipPreviewView.frame = CGRectMake(fmin(w - pipW - 20.0, fmax(20.0, _pipNormalizedOrigin.x * w)),
                                       fmin(h - pipH - 108.0, fmax(86.0, _pipNormalizedOrigin.y * h)),
                                       pipW, pipH);

    CGFloat dockW = 5 * ZFLMetricCallControl + 4 * 16.0 + 32.0;
    _dockView.frame = CGRectMake((w - dockW) / 2.0, h - 88.0, dockW, ZFLMetricCallControl + 16.0);
    NSArray<UIButton *> *btns = @[_muteBtn, _camBtn, _switchBtn, _routeBtn, _hangupBtn];
    for (NSUInteger i = 0; i < btns.count; i++) {
        btns[i].frame = CGRectMake(16.0 + i * (ZFLMetricCallControl + 16.0), 8.0, ZFLMetricCallControl, ZFLMetricCallControl);
    }
}

- (void)handlePiPPan:(UIPanGestureRecognizer *)pan {
    CGPoint tr = [pan translationInView:self.view];
    [pan setTranslation:CGPointZero inView:self.view];
    CGFloat w = fmax(1.0, self.view.bounds.size.width);
    CGFloat h = fmax(1.0, self.view.bounds.size.height);
    _pipNormalizedOrigin.x = fmin(0.85, fmax(0.02, _pipNormalizedOrigin.x + tr.x / w));
    _pipNormalizedOrigin.y = fmin(0.75, fmax(0.10, _pipNormalizedOrigin.y + tr.y / h));
    [self.view setNeedsLayout];
}

- (void)handleMute { [self.delegate callStageDidToggleMute:self]; }
- (void)handleCam { [self.delegate callStageDidToggleCamera:self]; }
- (void)handleSwitch { [self.delegate callStageDidSwitchCamera:self]; }
- (void)handleRoute { [self.delegate callStageDidRequestAudioRoutePicker:self fromView:_routeBtn]; }
- (void)handleHangup { [self.delegate callStageDidHangup:self]; }

@end
