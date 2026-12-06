#import "ZFLImageCropEditorController.h"
#import "ZFLCoreBridge.h"
#import "ZFLDesignTokens.h"

@implementation ZFLImageCropEditorController {
    UIImage *_sourceImage;
    UIImageView *_previewView;
    UIView *_cropBoxView;
    UIButton *_rotateBtn;
    UIButton *_resetBtn;
    NSMutableArray<UIView *> *_handles;
    double _left;
    double _top;
    double _right;
    double _bottom;
    NSInteger _quarterTurns;
}

- (instancetype)initWithImage:(UIImage *)image {
    self = [super init];
    if (self) {
        _sourceImage = image;
        _left = 0.0;
        _top = 0.0;
        _right = 1.0;
        _bottom = 1.0;
        _quarterTurns = 0;
        _handles = [NSMutableArray array];
        self.title = @"Edit Photo";
    }
    return self;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.navigationItem.leftBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemCancel target:self action:@selector(onCancel:)];
    self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc] initWithTitle:@"Apply" style:UIBarButtonItemStyleDone target:self action:@selector(onApply:)];

    _previewView = [[UIImageView alloc] initWithFrame:CGRectZero];
    _previewView.contentMode = UIViewContentModeScaleAspectFit;
    _previewView.image = _sourceImage;
    [self.view addSubview:_previewView];

    _cropBoxView = [[UIView alloc] initWithFrame:CGRectZero];
    _cropBoxView.layer.borderColor = [UIColor whiteColor].CGColor;
    _cropBoxView.layer.borderWidth = 2.0;
    _cropBoxView.backgroundColor = [[UIColor whiteColor] colorWithAlphaComponent:0.08];
    [self.view addSubview:_cropBoxView];

    // 8 draggable handles (corners + edge midpoints).
    for (NSInteger i = 0; i < 8; i++) {
        UIView *h = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 18.0, 18.0)];
        h.layer.cornerRadius = 9.0;
        h.layer.borderWidth = 1.5;
        h.layer.borderColor = [UIColor whiteColor].CGColor;
        h.tag = i;
        UIPanGestureRecognizer *pan = [[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(onDragHandle:)];
        [h addGestureRecognizer:pan];
        [_cropBoxView addSubview:h];
        [_handles addObject:h];
    }

    _rotateBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    [_rotateBtn setTitle:@"Rotate 90°" forState:UIControlStateNormal];
    _rotateBtn.layer.cornerRadius = 10.0;
    [_rotateBtn addTarget:self action:@selector(onRotate:) forControlEvents:UIControlEventTouchUpInside];
    [self.view addSubview:_rotateBtn];

    _resetBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    [_resetBtn setTitle:@"Reset" forState:UIControlStateNormal];
    _resetBtn.layer.cornerRadius = 10.0;
    [_resetBtn addTarget:self action:@selector(onReset:) forControlEvents:UIControlEventTouchUpInside];
    [self.view addSubview:_resetBtn];

    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
    [self applyTheme];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.windowColor;
    _rotateBtn.backgroundColor = p.surfaceColor;
    [_rotateBtn setTitleColor:p.textColor forState:UIControlStateNormal];
    _resetBtn.backgroundColor = p.surfaceColor;
    [_resetBtn setTitleColor:p.accentColor forState:UIControlStateNormal];
    for (UIView *h in _handles) h.backgroundColor = p.accentColor;
    if (self.navigationController) {
        [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    }
}

- (NSDictionary *)currentStateDict {
    return @{
        @"left": @(_left),
        @"top": @(_top),
        @"right": @(_right),
        @"bottom": @(_bottom),
        @"quarter_turns": @(_quarterTurns),
    };
}

- (void)onRotate:(id)sender {
    (void)sender;
    NSDictionary *res = [ZFLCoreBridge cropImageState:@{@"op": @"rotate_cw", @"state": [self currentStateDict]}];
    if ([res[@"state"] isKindOfClass:[NSDictionary class]]) {
        _quarterTurns = [res[@"state"][@"quarter_turns"] integerValue];
        _previewView.transform = CGAffineTransformMakeRotation((CGFloat)_quarterTurns * (CGFloat)M_PI_2);
    }
}

- (void)onReset:(id)sender {
    (void)sender;
    NSDictionary *res = [ZFLCoreBridge cropImageState:@{@"op": @"reset", @"state": [self currentStateDict]}];
    NSDictionary *st = res[@"state"];
    if ([st isKindOfClass:[NSDictionary class]]) {
        _left = [st[@"left"] doubleValue];
        _top = [st[@"top"] doubleValue];
        _right = [st[@"right"] doubleValue];
        _bottom = [st[@"bottom"] doubleValue];
        _quarterTurns = [st[@"quarter_turns"] integerValue];
        _previewView.transform = CGAffineTransformIdentity;
        [self.view setNeedsLayout];
    }
}

- (void)onDragHandle:(UIPanGestureRecognizer *)pan {
    CGRect area = _previewView.frame;
    if (CGRectGetWidth(area) <= 10.0 || CGRectGetHeight(area) <= 10.0) return;
    CGPoint tr = [pan translationInView:_previewView];
    [pan setTranslation:CGPointZero inView:_previewView];
    double dx = tr.x / CGRectGetWidth(area);
    double dy = tr.y / CGRectGetHeight(area);
    double nl = _left, nt = _top, nr = _right, nb = _bottom;
    NSInteger tag = pan.view.tag;
    if (tag == 0 || tag == 3 || tag == 6) nl = MAX(0.0, MIN(_right - 0.08, nl + dx));
    if (tag == 2 || tag == 5 || tag == 7) nr = MIN(1.0, MAX(_left + 0.08, nr + dx));
    if (tag == 0 || tag == 1 || tag == 2) nt = MAX(0.0, MIN(_bottom - 0.08, nt + dy));
    if (tag == 4 || tag == 6 || tag == 7) nb = MIN(1.0, MAX(_top + 0.08, nb + dy));
    NSDictionary *res = [ZFLCoreBridge cropImageState:@{
        @"op": @"set_crop",
        @"state": [self currentStateDict],
        @"crop": @[@(nl), @(nt), @(nr), @(nb)],
    }];
    if ([res[@"ok"] boolValue] && [res[@"state"] isKindOfClass:[NSDictionary class]]) {
        _left = [res[@"state"][@"left"] doubleValue];
        _top = [res[@"state"][@"top"] doubleValue];
        _right = [res[@"state"][@"right"] doubleValue];
        _bottom = [res[@"state"][@"bottom"] doubleValue];
        [self.view setNeedsLayout];
    }
}

- (UIImage *)renderEditedImage {
    if (!_sourceImage) return _sourceImage;
    UIImage *base = _sourceImage;
    if (_quarterTurns % 4 != 0) {
        CGSize orig = base.size;
        BOOL swap = (_quarterTurns % 2) == 1;
        CGSize rotSize = swap ? CGSizeMake(orig.height, orig.width) : orig;
        UIGraphicsBeginImageContextWithOptions(rotSize, NO, base.scale);
        CGContextRef ctx = UIGraphicsGetCurrentContext();
        CGContextTranslateCTM(ctx, rotSize.width * 0.5, rotSize.height * 0.5);
        CGContextRotateCTM(ctx, (CGFloat)_quarterTurns * (CGFloat)M_PI_2);
        [base drawInRect:CGRectMake(-orig.width * 0.5, -orig.height * 0.5, orig.width, orig.height)];
        base = UIGraphicsGetImageFromCurrentImageContext() ?: base;
        UIGraphicsEndImageContext();
    }
    CGImageRef cg = base.CGImage;
    if (!cg) return base;
    size_t pw = CGImageGetWidth(cg);
    size_t ph = CGImageGetHeight(cg);
    CGRect cropRect = CGRectMake(floor(_left * pw), floor(_top * ph),
                                 MAX(16.0, floor((_right - _left) * pw)),
                                 MAX(16.0, floor((_bottom - _top) * ph)));
    CGImageRef cropped = CGImageCreateWithImageInRect(cg, cropRect);
    if (!cropped) return base;
    UIImage *out = [UIImage imageWithCGImage:cropped scale:base.scale orientation:UIImageOrientationUp];
    CGImageRelease(cropped);
    return out;
}

- (void)onApply:(id)sender {
    (void)sender;
    UIImage *edited = [self renderEditedImage];
    [self.delegate imageCropEditor:self didFinishWithImage:edited editState:[self currentStateDict]];
}

- (void)onCancel:(id)sender {
    (void)sender;
    [self.delegate imageCropEditorDidCancel:self];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGFloat w = CGRectGetWidth(self.view.bounds);
    CGFloat h = CGRectGetHeight(self.view.bounds);
    CGFloat topY = 74.0;
    CGFloat barH = 56.0;
    CGRect area = CGRectMake(24.0, topY, MAX(80.0, w - 48.0), MAX(120.0, h - topY - barH - 20.0));
    _previewView.frame = area;
    _rotateBtn.frame = CGRectMake(24.0, h - barH, 110.0, 38.0);
    _resetBtn.frame = CGRectMake(MAX(140.0, w - 114.0), h - barH, 90.0, 38.0);

    CGRect box = CGRectMake(area.origin.x + _left * area.size.width,
                            area.origin.y + _top * area.size.height,
                            MAX(28.0, (_right - _left) * area.size.width),
                            MAX(28.0, (_bottom - _top) * area.size.height));
    _cropBoxView.frame = box;
    CGFloat bw = CGRectGetWidth(box);
    CGFloat bh = CGRectGetHeight(box);
    CGPoint pts[8] = {
        CGPointMake(0, 0), CGPointMake(bw * 0.5, 0), CGPointMake(bw, 0),
        CGPointMake(0, bh * 0.5), CGPointMake(bw * 0.5, bh),
        CGPointMake(bw, bh * 0.5), CGPointMake(0, bh), CGPointMake(bw, bh)
    };
    for (NSUInteger i = 0; i < _handles.count && i < 8; i++) {
        _handles[i].center = pts[i];
    }
}

@end
