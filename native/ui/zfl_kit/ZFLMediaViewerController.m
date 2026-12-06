#import "ZFLMediaViewerController.h"
#import "ZFLDesignTokens.h"

@interface ZFLMediaViewerController () <UIScrollViewDelegate>
@end

@implementation ZFLMediaViewerController {
    NSArray<NSDictionary *> *_items;
    NSUInteger _currentIndex;
    UIScrollView *_zoomScroll;
    UIImageView *_imageView;
    UILabel *_captionLabel;
    UIScrollView *_filmstrip;
    NSMutableArray<UIButton *> *_thumbs;
}

- (instancetype)initWithItems:(NSArray<NSDictionary *> *)items initialIndex:(NSUInteger)index {
    self = [super init];
    if (self) {
        _items = [items copy] ?: @[];
        _currentIndex = _items.count ? MIN(index, _items.count - 1) : 0;
        _thumbs = [NSMutableArray array];
        self.title = @"Media Viewer";
    }
    return self;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = [UIColor blackColor];
    self.navigationItem.leftBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(onDone:)];
    self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemAction target:self action:@selector(onShare:)];

    _zoomScroll = [[UIScrollView alloc] initWithFrame:CGRectZero];
    _zoomScroll.delegate = self;
    _zoomScroll.minimumZoomScale = 1.0;
    _zoomScroll.maximumZoomScale = 4.0;
    [self.view addSubview:_zoomScroll];

    _imageView = [[UIImageView alloc] initWithFrame:CGRectZero];
    _imageView.contentMode = UIViewContentModeScaleAspectFit;
    [_zoomScroll addSubview:_imageView];

    _captionLabel = [[UILabel alloc] initWithFrame:CGRectZero];
    _captionLabel.font = [UIFont systemFontOfSize:13.0];
    _captionLabel.textColor = [UIColor whiteColor];
    _captionLabel.textAlignment = NSTextAlignmentCenter;
    _captionLabel.numberOfLines = 2;
    [self.view addSubview:_captionLabel];

    _filmstrip = [[UIScrollView alloc] initWithFrame:CGRectZero];
    _filmstrip.backgroundColor = [p.panelColor colorWithAlphaComponent:0.85];
    [self.view addSubview:_filmstrip];

    for (NSUInteger i = 0; i < _items.count; i++) {
        UIButton *tb = [UIButton buttonWithType:UIButtonTypeCustom];
        tb.layer.cornerRadius = 6.0;
        tb.clipsToBounds = YES;
        tb.layer.borderWidth = 2.0;
        tb.tag = (NSInteger)i;
        UIImage *img = [self imageForItem:_items[i]];
        if (img) [tb setImage:img forState:UIControlStateNormal];
        tb.imageView.contentMode = UIViewContentModeScaleAspectFill;
        [tb addTarget:self action:@selector(onSelectThumb:) forControlEvents:UIControlEventTouchUpInside];
        [_filmstrip addSubview:tb];
        [_thumbs addObject:tb];
    }
    [self loadCurrentItem];
}

- (nullable UIImage *)imageForItem:(NSDictionary *)item {
    if ([item[@"image"] isKindOfClass:[UIImage class]]) return item[@"image"];
    NSString *path = [item[@"path"] isKindOfClass:[NSString class]] ? item[@"path"] : nil;
    return path.length ? [UIImage imageWithContentsOfFile:path] : nil;
}

- (void)loadCurrentItem {
    if (_currentIndex >= _items.count) return;
    NSDictionary *item = _items[_currentIndex];
    _zoomScroll.zoomScale = 1.0;
    _imageView.image = [self imageForItem:item];
    _captionLabel.text = [item[@"caption"] isKindOfClass:[NSString class]] ? item[@"caption"] : @"";
    self.title = [NSString stringWithFormat:@"%lu / %lu", (unsigned long)(_currentIndex + 1), (unsigned long)_items.count];
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    for (NSUInteger i = 0; i < _thumbs.count; i++) {
        _thumbs[i].layer.borderColor = (i == _currentIndex ? p.accentColor : [UIColor clearColor]).CGColor;
    }
}

- (void)onSelectThumb:(UIButton *)sender {
    _currentIndex = (NSUInteger)sender.tag;
    [self loadCurrentItem];
}

- (void)onDone:(id)sender {
    (void)sender;
    [self dismissViewControllerAnimated:YES completion:nil];
}

- (void)onShare:(id)sender {
    (void)sender;
    if (_currentIndex >= _items.count) return;
    NSMutableArray *shareItems = [NSMutableArray array];
    UIImage *img = [self imageForItem:_items[_currentIndex]];
    if (img) [shareItems addObject:img];
    NSString *path = [_items[_currentIndex][@"path"] isKindOfClass:[NSString class]] ? _items[_currentIndex][@"path"] : nil;
    if (!img && path.length) [shareItems addObject:[NSURL fileURLWithPath:path]];
    if (!shareItems.count) return;
    UIActivityViewController *av = [[UIActivityViewController alloc] initWithActivityItems:shareItems applicationActivities:nil];
    av.popoverPresentationController.barButtonItem = self.navigationItem.rightBarButtonItem;
    [self presentViewController:av animated:YES completion:nil];
}

- (UIView *)viewForZoomingInScrollView:(UIScrollView *)scrollView {
    return (scrollView == _zoomScroll) ? _imageView : nil;
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGFloat w = CGRectGetWidth(self.view.bounds);
    CGFloat h = CGRectGetHeight(self.view.bounds);
    CGFloat stripH = (_items.count > 1) ? 72.0 : 0.0;
    CGFloat capH = _captionLabel.text.length ? 40.0 : 0.0;
    CGFloat topY = 64.0;
    _zoomScroll.frame = CGRectMake(0.0, topY, w, MAX(120.0, h - topY - stripH - capH));
    _imageView.frame = _zoomScroll.bounds;
    _captionLabel.frame = CGRectMake(16.0, CGRectGetMaxY(_zoomScroll.frame), w - 32.0, capH);
    _filmstrip.frame = CGRectMake(0.0, h - stripH, w, stripH);
    _filmstrip.hidden = (stripH == 0.0);
    CGFloat x = 10.0;
    for (UIButton *tb in _thumbs) {
        tb.frame = CGRectMake(x, 8.0, 56.0, 56.0);
        x += 64.0;
    }
    _filmstrip.contentSize = CGSizeMake(MAX(x, w), stripH);
}

@end
