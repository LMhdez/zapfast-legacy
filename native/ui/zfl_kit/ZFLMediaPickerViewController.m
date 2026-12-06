#import "ZFLMediaPickerViewController.h"
#import "ZFLCoreBridge.h"
#import "ZFLDesignTokens.h"

@implementation ZFLMediaPickerViewController {
    UISegmentedControl *_tabs;
    UITextField *_searchField;
    UICollectionView *_grid;
    UIButton *_importButton;
    NSArray<NSString *> *_emojis;
    NSArray<NSDictionary *> *_stickers;
    NSArray<NSDictionary *> *_gifs;
    UILabel *_gifStatus;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.preferredContentSize = CGSizeMake(420.0, 400.0);
    _emojis = @[@"❤️", @"😂", @"👍", @"😮", @"😢", @"🙏", @"🔥", @"🎉", @"😍", @"🤔", @"👏", @"🦆"];
    _stickers = @[];
    _gifs = @[];
    _gifStatus=[[UILabel alloc] init];
    _gifStatus.font=[UIFont systemFontOfSize:11];
    _gifStatus.textColor=[ZFLThemeManager sharedManager].currentPalette.secondaryColor;
    _gifStatus.textAlignment=NSTextAlignmentCenter;
    _gifStatus.hidden=YES;
    [self.view addSubview:_gifStatus];

    _tabs = [[UISegmentedControl alloc] initWithItems:@[@"Emoji", @"GIF", @"Stickers"]];
    _tabs.selectedSegmentIndex = _selectedTab;
    [_tabs addTarget:self action:@selector(handleTabChange:) forControlEvents:UIControlEventValueChanged];
    [self.view addSubview:_tabs];

    _searchField = [[UITextField alloc] init];
    _searchField.placeholder = @"Search emoji, GIFs, or sticker tags…";
    _searchField.borderStyle = UITextBorderStyleRoundedRect;
    _searchField.delegate = self;
    [_searchField addTarget:self action:@selector(handleSearchChanged:) forControlEvents:UIControlEventEditingChanged];
    [self.view addSubview:_searchField];

    UICollectionViewFlowLayout *layout = [[UICollectionViewFlowLayout alloc] init];
    layout.itemSize = CGSizeMake(40.0, 40.0);
    layout.minimumInteritemSpacing = 8.0;
    layout.minimumLineSpacing = 8.0;
    layout.sectionInset = UIEdgeInsetsMake(8.0, 12.0, 8.0, 12.0);
    _grid = [[UICollectionView alloc] initWithFrame:CGRectZero collectionViewLayout:layout];
    _grid.dataSource = self;
    _grid.delegate = self;
    [_grid registerClass:[UICollectionViewCell class] forCellWithReuseIdentifier:@"item"];
    [self.view addSubview:_grid];

    _importButton = [UIButton buttonWithType:UIButtonTypeSystem];
    [_importButton setTitle:@"+ Import Pack / Create Sticker" forState:UIControlStateNormal];
    [_importButton addTarget:self action:@selector(handleImport) forControlEvents:UIControlEventTouchUpInside];
    _importButton.hidden = (_selectedTab != ZFLPickerTabStickers);
    [self.view addSubview:_importButton];

    [self applyTheme];
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(applyTheme)
                                                 name:ZFLThemeDidChangeNotification
                                               object:nil];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.overlayColor;
    _tabs.tintColor = p.accentColor;
    _searchField.backgroundColor = p.surfaceColor;
    _searchField.textColor = p.textColor;
    _searchField.tintColor = p.accentColor;
    _searchField.keyboardAppearance = [ZFLThemeManager sharedManager].keyboardAppearance;
    _searchField.borderStyle = UITextBorderStyleNone;
    _searchField.layer.cornerRadius = 8.0;
    _searchField.layer.borderWidth = 1.0;
    _searchField.layer.borderColor = p.outlineColor.CGColor;
    if (!_searchField.leftView) {
        _searchField.leftView = [[UIView alloc] initWithFrame:CGRectMake(0.0, 0.0, 10.0, 1.0)];
        _searchField.leftViewMode = UITextFieldViewModeAlways;
    }
    _searchField.attributedPlaceholder = [[NSAttributedString alloc]
        initWithString:@"Search emoji, GIFs, or sticker tags…"
            attributes:@{NSForegroundColorAttributeName: p.dimColor}];
    _grid.backgroundColor = p.overlayColor;
    _gifStatus.textColor = p.secondaryColor;
    [_importButton setTitleColor:p.accentColor forState:UIControlStateNormal];
    [_grid reloadData];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGFloat w = self.view.bounds.size.width;
    CGFloat h = self.view.bounds.size.height;
    _tabs.frame = CGRectMake(12.0, 10.0, w - 24.0, 30.0);
    _searchField.frame = CGRectMake(12.0, 48.0, w - 24.0, 34.0);
    CGFloat footerH = (_selectedTab == ZFLPickerTabStickers || _selectedTab == ZFLPickerTabGif) ? 38.0 : 0.0;
    _grid.frame = CGRectMake(0.0, 90.0, w, fmax(0.0, h - 90.0 - footerH));
    _importButton.frame = CGRectMake(12.0, h - 36.0, w - 24.0, 32.0);
    _gifStatus.frame=CGRectMake(10,h-36,w-20,32);
}

- (void)setSelectedTab:(ZFLPickerTab)selectedTab {
    _selectedTab = selectedTab;
    _tabs.selectedSegmentIndex = selectedTab;
    _importButton.hidden = (selectedTab != ZFLPickerTabStickers);
    _gifStatus.hidden = (selectedTab != ZFLPickerTabGif);
    [_grid reloadData];
    [self.view setNeedsLayout];
}

- (void)setStickerEntries:(NSArray<NSDictionary *> *)stickers {
    _stickers = [stickers copy] ?: @[];
    if (_selectedTab == ZFLPickerTabStickers) [_grid reloadData];
}

- (void)setGifResults:(NSArray<NSDictionary *> *)gifs {
    _gifs = [gifs copy] ?: @[];
    if (_selectedTab == ZFLPickerTabGif) [_grid reloadData];
}

- (void)setGifStatus:(NSString*)status {
    _gifStatus.text=status.length?status:@"Powered by GIPHY";
    _gifStatus.accessibilityLabel=_gifStatus.text;
}

- (void)handleTabChange:(UISegmentedControl *)sender {
    [self setSelectedTab:(ZFLPickerTab)sender.selectedSegmentIndex];
    [self handleSearchChanged:_searchField];
}

- (void)viewDidDisappear:(BOOL)animated {
    [super viewDidDisappear:animated];
    if((self.isBeingDismissed||self.navigationController.isBeingDismissed)
        &&[self.delegate respondsToSelector:@selector(mediaPickerDidClose:)]) [self.delegate mediaPickerDidClose:self];
}

- (void)handleSearchChanged:(UITextField *)sender {
    [self.delegate mediaPicker:self didSearchQuery:sender.text ?: @"" tab:_selectedTab];
}

- (void)handleImport {
    [self.delegate mediaPickerDidRequestImportStickerPack:self];
}

- (NSInteger)collectionView:(UICollectionView *)collectionView numberOfItemsInSection:(NSInteger)section {
    switch (_selectedTab) {
        case ZFLPickerTabEmoji: return (NSInteger)_emojis.count;
        case ZFLPickerTabGif: return (NSInteger)_gifs.count;
        case ZFLPickerTabStickers: return (NSInteger)_stickers.count;
    }
}

- (UICollectionViewCell *)collectionView:(UICollectionView *)collectionView cellForItemAtIndexPath:(NSIndexPath *)indexPath {
    UICollectionViewCell *cell = [collectionView dequeueReusableCellWithReuseIdentifier:@"item" forIndexPath:indexPath];
    for (UIView *sub in cell.contentView.subviews) [sub removeFromSuperview];
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    cell.backgroundColor = p.overlayColor;
    cell.contentView.backgroundColor = p.overlayColor;
    if (_selectedTab == ZFLPickerTabStickers) {
        NSDictionary *st = _stickers[(NSUInteger)indexPath.item];
        NSString *spath = [st[@"path"] isKindOfClass:[NSString class]] ? st[@"path"] : nil;
        UIImage *img = spath.length ? [UIImage imageWithContentsOfFile:spath] : nil;
        if (img) {
            UIImageView *iv = [[UIImageView alloc] initWithFrame:cell.contentView.bounds];
            iv.contentMode = UIViewContentModeScaleAspectFit;
            iv.image = img;
            [cell.contentView addSubview:iv];
            return cell;
        }
    }
    UILabel *lbl = [[UILabel alloc] initWithFrame:cell.contentView.bounds];
    lbl.textAlignment = NSTextAlignmentCenter;
    lbl.textColor = p.textColor;
    if (_selectedTab == ZFLPickerTabEmoji) {
        lbl.text = _emojis[(NSUInteger)indexPath.item];
        lbl.font = [UIFont systemFontOfSize:26.0];
    } else if (_selectedTab == ZFLPickerTabGif) {
        NSString *title=_gifs[indexPath.item][@"title"];
        lbl.text = title.length?title:@"GIF";
        lbl.numberOfLines=3;
        cell.accessibilityLabel=[NSString stringWithFormat:@"Preview GIF: %@",lbl.text];
        lbl.font = [UIFont systemFontOfSize:11.0 weight:UIFontWeightSemibold];
        lbl.textColor = p.accentColor;
    } else {
        NSDictionary *st = _stickers[(NSUInteger)indexPath.item];
        NSArray *emos = [st[@"emojis"] isKindOfClass:[NSArray class]] ? st[@"emojis"] : nil;
        lbl.text = emos.count ? emos.firstObject : ([st[@"emoji"] isKindOfClass:[NSString class]] ? st[@"emoji"] : @"🧩");
        lbl.font = [UIFont systemFontOfSize:22.0];
    }
    [cell.contentView addSubview:lbl];
    return cell;
}

- (void)collectionView:(UICollectionView*)collectionView willDisplayCell:(UICollectionViewCell*)cell
    forItemAtIndexPath:(NSIndexPath*)indexPath {
    (void)collectionView; (void)cell;
    if(_selectedTab==ZFLPickerTabGif&&indexPath.item+3>=(NSInteger)_gifs.count&&
       [self.delegate respondsToSelector:@selector(mediaPickerDidRequestNextGifPage:)])
        [self.delegate mediaPickerDidRequestNextGifPage:self];
}

- (void)collectionView:(UICollectionView *)collectionView didEndDisplayingCell:(UICollectionViewCell *)cell forItemAtIndexPath:(NSIndexPath *)indexPath {
    (void)cell;
    if (_selectedTab == ZFLPickerTabStickers || _selectedTab == ZFLPickerTabGif) {
        NSArray<NSIndexPath *> *visIdx = [collectionView indexPathsForVisibleItems];
        NSMutableArray *visKeys = [NSMutableArray arrayWithCapacity:visIdx.count];
        for (NSIndexPath *vp in visIdx) [visKeys addObject:[NSString stringWithFormat:@"p:%ld", (long)vp.item]];
        NSString *goneKey = [NSString stringWithFormat:@"p:%ld", (long)indexPath.item];
        [ZFLCoreBridge memoryBudgetCheck:@{
            @"entries": @[@{@"key": goneKey, @"bytes": @(65536), @"animated": @YES}],
            @"visible_keys": @[goneKey],
            @"next_visible_keys": visKeys,
            @"memory_warning": @NO,
        }];
    }
}

- (void)collectionView:(UICollectionView *)collectionView didSelectItemAtIndexPath:(NSIndexPath *)indexPath {
    (void)collectionView;
    if (_selectedTab == ZFLPickerTabEmoji) {
        [self.delegate mediaPicker:self didSelectEmoji:_emojis[(NSUInteger)indexPath.item]];
    } else if (_selectedTab == ZFLPickerTabGif) {
        [self.delegate mediaPicker:self didSelectGifReference:_gifs[(NSUInteger)indexPath.item]];
    } else {
        NSString *p = _stickers[(NSUInteger)indexPath.item][@"path"];
        if ([p isKindOfClass:[NSString class]]) {
            [self.delegate mediaPicker:self didSelectStickerPath:p];
        }
    }
}

@end
