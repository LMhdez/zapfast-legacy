#import "ZFLAccountSwitcherPopover.h"
#import "ZFLDesignTokens.h"

@implementation ZFLAccountSummaryItem
@end

@implementation ZFLAccountSwitcherPopover {
    NSArray<ZFLAccountSummaryItem *> *_accounts;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.preferredContentSize = CGSizeMake(280.0, 260.0);
    self.tableView.rowHeight = 56.0;
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.tableView.backgroundColor = p.overlayColor;
    self.tableView.separatorColor = p.outlineColor;
}

- (void)updateAccounts:(NSArray<ZFLAccountSummaryItem *> *)accounts {
    _accounts = [accounts copy] ?: @[];
    CGFloat h = fmin(360.0, fmax(120.0, (_accounts.count + 1) * 56.0));
    self.preferredContentSize = CGSizeMake(280.0, h);
    [self.tableView reloadData];
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    return (NSInteger)_accounts.count + 1;
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:@"acct"];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"acct"];
    }
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    cell.backgroundColor = p.overlayColor;
    if (indexPath.row < (NSInteger)_accounts.count) {
        ZFLAccountSummaryItem *item = _accounts[(NSUInteger)indexPath.row];
        cell.textLabel.text = item.displayName;
        cell.textLabel.textColor = p.textColor;
        cell.detailTextLabel.text = item.unreadCount > 0
            ? [NSString stringWithFormat:@"%lu unread", (unsigned long)item.unreadCount]
            : (item.isConnected ? @"Connected" : @"Disconnected");
        cell.detailTextLabel.textColor = p.secondaryColor;
        cell.accessoryType = item.isActive ? UITableViewCellAccessoryCheckmark : UITableViewCellAccessoryNone;
        cell.tintColor = p.accentColor;
    } else {
        cell.textLabel.text = @"+ Add Account";
        cell.textLabel.textColor = p.accentColor;
        cell.detailTextLabel.text = @"Isolated session & archive";
        cell.detailTextLabel.textColor = p.dimColor;
        cell.accessoryType = UITableViewCellAccessoryNone;
    }
    return cell;
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    if (indexPath.row < (NSInteger)_accounts.count) {
        ZFLAccountSummaryItem *item = _accounts[(NSUInteger)indexPath.row];
        [self.delegate accountSwitcher:self didSelectAccountId:item.accountId];
    } else {
        [self.delegate accountSwitcherDidRequestAddAccount:self];
    }
}

@end
