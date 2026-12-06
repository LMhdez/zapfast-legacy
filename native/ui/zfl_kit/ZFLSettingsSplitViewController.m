#import "ZFLSettingsSplitViewController.h"
#import "ZFLDesignTokens.h"

@implementation ZFLSettingsSplitViewController {
    UISearchBar *_searchBar;
    UITableView *_tableView;
    NSArray<NSDictionary *> *_allRows;
    NSArray<NSDictionary *> *_filteredRows;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = @"Settings";
    _allRows = @[
        @{@"section": @"Account & Profile", @"id": @"profile", @"title": @"Own Profile & About", @"keywords": @"name photo about devices"},
        @{@"section": @"Chats & Themes", @"id": @"themes", @"title": @"Theme, Wallpaper & Density", @"keywords": @"dark light messages wallpaper json"},
        @{@"section": @"Privacy", @"id": @"privacy", @"title": @"Account Privacy & Blocked Contacts", @"keywords": @"last seen online read receipts calls groups"},
        @{@"section": @"Notifications", @"id": @"notifications", @"title": @"Message Previews & Sound", @"keywords": @"alerts throttle mute"},
        @{@"section": @"App Lock", @"id": @"applock", @"title": @"App Lock & Auto-Lock Timeout", @"keywords": @"password pbkdf2 lock timeout"},
        @{@"section": @"Storage & Media", @"id": @"export", @"title": @"Cache Budget & Chat Export", @"keywords": @"zip export cache clear storage"},
        @{@"section": @"Storage & Media", @"id": @"giphy-key", @"title": @"GIPHY API Key", @"keywords": @"gif trending search provider"},
        @{@"section": @"Linked Devices & Proxy", @"id": @"proxy", @"title": @"Network Proxy & Session", @"keywords": @"socks5 http happy eyeballs unlink"},
        @{@"section": @"Shortcuts & Diagnostics", @"id": @"shortcuts", @"title": @"Keyboard Shortcuts", @"keywords": @"keys cmd hardware"},
        @{@"section": @"Shortcuts & Diagnostics", @"id": @"diagnostics", @"title": @"Redacted Diagnostics", @"keywords": @"diagnostic log"},
    ];
    _filteredRows = _allRows;

    _searchBar = [[UISearchBar alloc] init];
    _searchBar.placeholder = @"Search settings";
    _searchBar.delegate = self;
    [self.view addSubview:_searchBar];

    _tableView = [[UITableView alloc] initWithFrame:CGRectZero style:UITableViewStyleGrouped];
    _tableView.dataSource = self;
    _tableView.delegate = self;
    [self.view addSubview:_tableView];

    [self applyTheme];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.windowColor;
    _searchBar.barTintColor = p.panelColor;
    _tableView.backgroundColor = p.windowColor;
    _tableView.separatorColor = p.outlineColor;
    [_tableView reloadData];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGFloat w = self.view.bounds.size.width;
    CGFloat h = self.view.bounds.size.height;
    CGFloat colW = fmin(640.0, w);
    CGFloat x = (w - colW) / 2.0;
    _searchBar.frame = CGRectMake(x, 0.0, colW, 44.0);
    _tableView.frame = CGRectMake(x, 44.0, colW, fmax(0.0, h - 44.0));
}

- (void)reloadCatalog {
    [_tableView reloadData];
}

- (void)searchBar:(UISearchBar *)searchBar textDidChange:(NSString *)searchText {
    NSString *q = [[searchText stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]] lowercaseString];
    if (q.length == 0) {
        _filteredRows = _allRows;
    } else {
        NSMutableArray *matches = [NSMutableArray array];
        for (NSDictionary *row in _allRows) {
            NSString *hay = [[NSString stringWithFormat:@"%@ %@ %@", row[@"section"], row[@"title"], row[@"keywords"]] lowercaseString];
            if ([hay containsString:q]) [matches addObject:row];
        }
        _filteredRows = matches;
    }
    [_tableView reloadData];
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    return (NSInteger)_filteredRows.count;
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:@"s"];
    if (!cell) cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"s"];
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    NSDictionary *row = _filteredRows[(NSUInteger)indexPath.row];
    cell.backgroundColor = p.panelColor;
    cell.textLabel.text = row[@"title"];
    cell.textLabel.textColor = p.textColor;
    cell.detailTextLabel.text = row[@"section"];
    cell.detailTextLabel.textColor = p.secondaryColor;
    cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
    return cell;
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    NSDictionary *row = _filteredRows[(NSUInteger)indexPath.row];
    if (self.onSelectSettingId) {
        self.onSelectSettingId(row[@"id"]);
    }
}

@end
