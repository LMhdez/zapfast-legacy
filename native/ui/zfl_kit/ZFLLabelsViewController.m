#import "ZFLLabelsViewController.h"
#import "ZFLCoreBridge.h"
#import "ZFLDesignTokens.h"

@implementation ZFLLabelsViewController {
    NSMutableArray<NSDictionary *> *_labels;
    NSMutableSet<NSString *> *_assigned;
}

- (instancetype)init {
    self = [super initWithStyle:UITableViewStyleGrouped];
    if (self) {
        _labels = [NSMutableArray array];
        _assigned = [NSMutableSet set];
        self.title = @"Labels (Max 20)";
    }
    return self;
}

- (void)setCatalog:(NSArray<NSDictionary *> *)catalog {
    _catalog = [catalog copy] ?: @[];
    [_labels setArray:_catalog];
    if (self.isViewLoaded) [self.tableView reloadData];
}

- (void)setAssignedLabelIds:(NSSet<NSString *> *)assignedLabelIds {
    _assignedLabelIds = [assignedLabelIds copy] ?: [NSSet set];
    [_assigned setSet:_assignedLabelIds];
    if (self.isViewLoaded) [self.tableView reloadData];
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemAdd target:self action:@selector(onAddLabel:)];
    self.navigationItem.leftBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(onDone:)];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
    [self applyTheme];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.windowColor;
    self.tableView.backgroundColor = p.windowColor;
    self.tableView.separatorColor = p.outlineColor;
    if (self.navigationController) {
        [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    }
    [self.tableView reloadData];
}

- (void)onDone:(id)sender {
    (void)sender;
    [self dismissViewControllerAnimated:YES completion:nil];
}

- (void)onAddLabel:(id)sender {
    (void)sender;
    UIAlertController *alert = [UIAlertController alertControllerWithTitle:@"New Label"
                                                                   message:@"Create a local chat label (up to 20 total)."
                                                            preferredStyle:UIAlertControllerStyleAlert];
    [alert addTextFieldWithConfigurationHandler:^(UITextField *tf) {
        tf.placeholder = @"Label name (e.g. Work, Family)";
    }];
    __weak typeof(self) weakSelf = self;
    [alert addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [alert addAction:[UIAlertAction actionWithTitle:@"Create" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
        (void)a;
        __strong typeof(weakSelf) strongSelf = weakSelf;
        if (!strongSelf) return;
        NSString *name = [alert.textFields.firstObject.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
        if (!name.length) return;
        NSArray<NSString *> *palette = @[@"#00a884", @"#0b93f6", @"#f59e0b", @"#ef4444", @"#8b5cf6"];
        NSString *hex = palette[strongSelf->_labels.count % palette.count];
        NSString *lid = [NSString stringWithFormat:@"lbl-%@", [[NSUUID UUID] UUIDString]];
        NSDictionary *res = [ZFLCoreBridge labelCatalogOp:@{
            @"op": @"add",
            @"id": lid,
            @"name": name,
            @"color_hex": hex,
            @"labels": strongSelf->_labels,
        }];
        if ([res[@"ok"] boolValue] && [res[@"labels"] isKindOfClass:[NSArray class]]) {
            [strongSelf->_labels setArray:res[@"labels"]];
            [strongSelf.tableView reloadData];
            [strongSelf.delegate labelsViewController:strongSelf didUpdateCatalog:[strongSelf->_labels copy]];
        } else {
            NSString *msg = [res[@"error"] isKindOfClass:[NSString class]] ? res[@"error"] : @"Could not add label";
            UIAlertController *err = [UIAlertController alertControllerWithTitle:@"Label Limit" message:msg preferredStyle:UIAlertControllerStyleAlert];
            [err addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
            [strongSelf presentViewController:err animated:YES completion:nil];
        }
    }]];
    [self presentViewController:alert animated:YES completion:nil];
}

- (NSInteger)numberOfSectionsInTableView:(UITableView *)tableView {
    (void)tableView;
    return 1;
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    (void)tableView; (void)section;
    return MAX(1, (NSInteger)_labels.count);
}

- (NSString *)tableView:(UITableView *)tableView titleForHeaderInSection:(NSInteger)section {
    (void)tableView; (void)section;
    return self.targetDialog.length ? @"Tap to toggle label on current chat · Swipe to delete" : @"Local Labels (swipe to delete)";
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:@"LabelCell"];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"LabelCell"];
    }
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:NO];
    if (_labels.count == 0) {
        cell.textLabel.text = @"No labels yet";
        cell.detailTextLabel.text = @"Tap + to add a label (max 20)";
        cell.accessoryType = UITableViewCellAccessoryNone;
        return cell;
    }
    NSDictionary *entry = _labels[(NSUInteger)indexPath.row];
    NSString *lid = entry[@"id"] ?: @"";
    cell.textLabel.text = entry[@"name"] ?: @"Label";
    cell.detailTextLabel.text = self.targetDialog.length ? ([_assigned containsObject:lid] ? @"Applied to this chat" : @"Tap to apply") : (entry[@"color_hex"] ?: @"");
    cell.textLabel.textColor = p.textColor;
    cell.detailTextLabel.textColor = p.secondaryColor;
    cell.accessoryType = [_assigned containsObject:lid] ? UITableViewCellAccessoryCheckmark : UITableViewCellAccessoryNone;
    return cell;
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    if (_labels.count == 0) return;
    NSDictionary *entry = _labels[(NSUInteger)indexPath.row];
    NSString *lid = entry[@"id"];
    if (!lid.length || !self.targetDialog.length) return;
    BOOL nowOn = ![_assigned containsObject:lid];
    if (nowOn) [_assigned addObject:lid];
    else [_assigned removeObject:lid];
    [tableView reloadRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationAutomatic];
    [self.delegate labelsViewController:self didToggleLabelId:lid assigned:nowOn forDialog:self.targetDialog];
}

- (BOOL)tableView:(UITableView *)tableView canEditRowAtIndexPath:(NSIndexPath *)indexPath {
    (void)tableView; (void)indexPath;
    return _labels.count > 0;
}

- (void)tableView:(UITableView *)tableView commitEditingStyle:(UITableViewCellEditingStyle)editingStyle forRowAtIndexPath:(NSIndexPath *)indexPath {
    (void)tableView;
    if (editingStyle != UITableViewCellEditingStyleDelete || (NSUInteger)indexPath.row >= _labels.count) return;
    NSString *lid = _labels[(NSUInteger)indexPath.row][@"id"];
    NSDictionary *res = [ZFLCoreBridge labelCatalogOp:@{
        @"op": @"remove",
        @"id": lid ?: @"",
        @"labels": _labels,
    }];
    if ([res[@"ok"] boolValue] && [res[@"labels"] isKindOfClass:[NSArray class]]) {
        [_labels setArray:res[@"labels"]];
        [_assigned removeObject:lid];
        [self.tableView reloadData];
        [self.delegate labelsViewController:self didUpdateCatalog:[_labels copy]];
    }
}

@end
