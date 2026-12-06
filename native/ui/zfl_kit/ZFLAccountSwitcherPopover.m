#import "ZFLAccountSwitcherPopover.h"
#import "ZFLDesignTokens.h"

@implementation ZFLAccountSummaryItem
@end

@implementation ZFLAccountSwitcherPopover {
    NSArray<ZFLAccountSummaryItem *> *_accounts;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.preferredContentSize = CGSizeMake(292.0, 260.0);
    self.tableView.rowHeight = 56.0;
    self.tableView.tableFooterView = [[UIView alloc] initWithFrame:CGRectZero];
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
    [[ZFLThemeManager sharedManager] applyThemeToTableView:self.tableView grouped:NO empty:NO];
    self.view.backgroundColor = p.overlayColor;
    self.tableView.backgroundColor = p.overlayColor;
    self.tableView.separatorColor = p.outlineColor;
    [self.tableView reloadData];
}

- (BOOL)showsManageRow {
    return [self.delegate respondsToSelector:@selector(accountSwitcherDidRequestManageActiveAccount:)];
}

- (void)updateAccounts:(NSArray<ZFLAccountSummaryItem *> *)accounts {
    _accounts = [accounts copy] ?: @[];
    NSUInteger extra = [self showsManageRow] ? 2 : 1;
    CGFloat h = fmin(400.0, fmax(120.0, (_accounts.count + extra) * 56.0));
    self.preferredContentSize = CGSizeMake(292.0, h);
    [self.tableView reloadData];
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    return (NSInteger)_accounts.count + ([self showsManageRow] ? 2 : 1);
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:@"acct"];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"acct"];
    }
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:NO];
    cell.backgroundColor = p.overlayColor;
    cell.contentView.backgroundColor = p.overlayColor;
    if (indexPath.row < (NSInteger)_accounts.count) {
        ZFLAccountSummaryItem *item = _accounts[(NSUInteger)indexPath.row];
        cell.textLabel.text = item.displayName ?: @"Account";
        cell.textLabel.textColor = p.textColor;
        NSString *stateText = item.subtitle.length > 0
            ? item.subtitle
            : (item.isConnected ? @"Connected" : @"Disconnected");
        cell.detailTextLabel.text = item.unreadCount > 0
            ? [NSString stringWithFormat:@"%@ • %lu unread", stateText, (unsigned long)item.unreadCount]
            : stateText;
        cell.detailTextLabel.textColor = p.secondaryColor;
        cell.accessoryType = item.isActive ? UITableViewCellAccessoryCheckmark : UITableViewCellAccessoryNone;
        cell.tintColor = p.accentColor;
    } else if (indexPath.row == (NSInteger)_accounts.count) {
        cell.textLabel.text = @"+ Add Account";
        cell.textLabel.textColor = p.accentColor;
        cell.detailTextLabel.text = @"Link another account transactionally";
        cell.detailTextLabel.textColor = p.dimColor;
        cell.accessoryType = UITableViewCellAccessoryNone;
    } else {
        cell.textLabel.text = @"Manage Accounts & Recovery";
        cell.textLabel.textColor = p.textColor;
        cell.detailTextLabel.text = @"Reconnect, pairing, diagnostics";
        cell.detailTextLabel.textColor = p.secondaryColor;
        cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
        cell.tintColor = p.secondaryColor;
    }
    return cell;
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    if (indexPath.row < (NSInteger)_accounts.count) {
        ZFLAccountSummaryItem *item = _accounts[(NSUInteger)indexPath.row];
        [self.delegate accountSwitcher:self didSelectAccountId:item.accountId];
    } else if (indexPath.row == (NSInteger)_accounts.count) {
        [self.delegate accountSwitcherDidRequestAddAccount:self];
    } else if ([self showsManageRow]) {
        [self.delegate accountSwitcherDidRequestManageActiveAccount:self];
    }
}

@end
