#import "ZFLCallsListController.h"
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"
#import "ZFLStatePlaceholderView.h"

@implementation ZFLCallHistoryItem
@end

@implementation ZFLCallsListController {
    UISegmentedControl *_filterSegment;
    UISearchBar *_searchBar;
    UIButton *_createLinkButton;
    UITableView *_tableView;
    ZFLStatePlaceholderView *_placeholderView;
    NSArray<ZFLCallHistoryItem *> *_allItems;
    NSArray<ZFLCallHistoryItem *> *_filteredItems;
    NSString *_connectionBanner;
    BOOL _connected;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = @"Calls";
    _allItems = @[];
    _filteredItems = @[];

    _filterSegment = [[UISegmentedControl alloc] initWithItems:@[@"All", @"Missed"]];
    _filterSegment.selectedSegmentIndex = 0;
    [_filterSegment addTarget:self action:@selector(handleFilterChanged:) forControlEvents:UIControlEventValueChanged];
    [self.view addSubview:_filterSegment];

    _createLinkButton = [UIButton buttonWithType:UIButtonTypeSystem];
    [_createLinkButton setTitle:@"Create Call Link" forState:UIControlStateNormal];
    _createLinkButton.titleLabel.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightSemibold];
    _createLinkButton.layer.cornerRadius = 8.0;
    [_createLinkButton addTarget:self action:@selector(handleCreateCallLink) forControlEvents:UIControlEventTouchUpInside];
    [self.view addSubview:_createLinkButton];

    _searchBar = [[UISearchBar alloc] init];
    _searchBar.placeholder = @"Search calls";
    _searchBar.delegate = self;
    [self.view addSubview:_searchBar];

    _tableView = [[UITableView alloc] initWithFrame:CGRectZero style:UITableViewStylePlain];
    _tableView.dataSource = self;
    _tableView.delegate = self;
    _tableView.rowHeight = 62.0;
    _tableView.tableFooterView = [[UIView alloc] initWithFrame:CGRectZero];
    [self.view addSubview:_tableView];

    _placeholderView = [[ZFLStatePlaceholderView alloc] initWithFrame:CGRectZero];
    [self.view addSubview:_placeholderView];

    UIBarButtonItem *linkBar = [[UIBarButtonItem alloc] initWithTitle:@"Link"
                                                               style:UIBarButtonItemStylePlain
                                                              target:self
                                                              action:@selector(handleCreateCallLink)];
    linkBar.accessibilityLabel = @"Create Call Link";
    self.navigationItem.rightBarButtonItem = linkBar;

    [self applyTheme];
    [self refilterItems];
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
    self.view.backgroundColor = p.panelColor;
    _filterSegment.tintColor = p.accentColor;
    _createLinkButton.backgroundColor = p.surfaceColor;
    [_createLinkButton setTitleColor:p.accentColor forState:UIControlStateNormal];
    [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    [[ZFLThemeManager sharedManager] applyThemeToSearchBar:_searchBar];
    [[ZFLThemeManager sharedManager] applyThemeToTableView:_tableView grouped:NO empty:(_filteredItems.count == 0)];
    [_placeholderView applyTheme];
    [_tableView reloadData];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGFloat topY = 0.0;
    if (self.navigationController && !self.navigationController.navigationBarHidden) {
        topY = self.topLayoutGuide.length;
    }
    CGFloat w = self.view.bounds.size.width;
    CGFloat h = self.view.bounds.size.height;
    CGFloat pad = 10.0;
    CGFloat segW = fmax(120.0, w - 156.0);
    _filterSegment.frame = CGRectMake(pad, topY + 8.0, segW, 30.0);
    _createLinkButton.frame = CGRectMake(pad + segW + 8.0, topY + 8.0, fmax(100.0, w - pad * 2 - segW - 8.0), 30.0);
    _searchBar.frame = CGRectMake(0.0, topY + 44.0, w, 44.0);
    CGRect listRect = CGRectMake(0.0, topY + 88.0, w, fmax(0.0, h - (topY + 88.0)));
    _tableView.frame = listRect;
    _placeholderView.frame = listRect;
}

- (void)updateCallItems:(NSArray<ZFLCallHistoryItem *> *)items
          connectionBanner:(nullable NSString *)connectionBanner
                 connected:(BOOL)connected {
    _allItems = [items copy] ?: @[];
    _connectionBanner = [connectionBanner copy];
    _connected = connected;
    [self refilterItems];
}

- (void)refilterItems {
    BOOL missedOnly = (_filterSegment.selectedSegmentIndex == 1);
    NSString *q = [[_searchBar.text ?: @"" stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]] lowercaseString];
    NSMutableArray<ZFLCallHistoryItem *> *out = [NSMutableArray array];
    for (ZFLCallHistoryItem *item in _allItems) {
        if (missedOnly && !item.isMissed) continue;
        if (q.length > 0) {
            NSString *hay = [[NSString stringWithFormat:@"%@ %@ %@", item.peerName ?: @"", item.peerJid ?: @"", item.subtitle ?: @""] lowercaseString];
            if (![hay containsString:q]) continue;
        }
        [out addObject:item];
    }
    _filteredItems = [out copy];
    BOOL empty = (_filteredItems.count == 0);
    _placeholderView.hidden = !empty;
    if (empty) {
        ZFLPlaceholderKind kind = _connected ? ZFLPlaceholderKindEmpty : ZFLPlaceholderKindDisconnected;
        NSString *title = missedOnly ? @"No missed calls" : @"No recent calls";
        NSString *sub = _connected
            ? @"Voice and video calls placed or received will appear here."
            : (_connectionBanner.length > 0 ? _connectionBanner : @"Reconnect your account to view or place calls.");
        __weak ZFLCallsListController *weakSelf = self;
        [_placeholderView configureWithKind:kind
                                      title:title
                                   subtitle:sub
                                actionTitle:_connected ? @"Create Call Link" : nil
                                   onAction:_connected ? ^{ [weakSelf handleCreateCallLink]; } : nil];
    }
    [[ZFLThemeManager sharedManager] applyThemeToTableView:_tableView grouped:NO empty:empty];
    [_tableView reloadData];
}

- (void)handleFilterChanged:(UISegmentedControl *)sender {
    [self refilterItems];
}

- (void)handleCreateCallLink {
    [self.delegate callsListDidRequestCreateCallLink:self];
}

- (void)searchBar:(UISearchBar *)searchBar textDidChange:(NSString *)searchText {
    [self refilterItems];
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    return (NSInteger)_filteredItems.count;
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:@"call"];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"call"];
    }
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:NO];
    ZFLCallHistoryItem *item = _filteredItems[(NSUInteger)indexPath.row];
    cell.textLabel.text = item.peerName.length > 0 ? item.peerName : item.peerJid;
    cell.textLabel.textColor = item.isMissed ? p.dangerColor : p.textColor;
    NSString *kind = item.isVideo ? @"Video" : @"Voice";
    NSString *dir = item.isMissed ? @"Missed" : (item.isIncoming ? @"Incoming" : @"Outgoing");
    cell.detailTextLabel.text = [NSString stringWithFormat:@"%@ • %@%@", dir, kind, item.timestampLabel.length ? [NSString stringWithFormat:@" • %@", item.timestampLabel] : @""];
    cell.detailTextLabel.textColor = p.secondaryColor;
    cell.imageView.image = [ZFLIcons imageForIcon:ZFLIconCalls size:20.0 color:(item.isMissed ? p.dangerColor : p.accentColor)];
    cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
    return cell;
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    ZFLCallHistoryItem *item = _filteredItems[(NSUInteger)indexPath.row];
    if (item.isCallLink) {
        [self.delegate callsListDidRequestCreateCallLink:self];
    } else if (item.peerJid.length > 0) {
        [self.delegate callsList:self didRequestStartCallToPeer:item.peerJid video:item.isVideo];
    }
}

@end
