#import "ZFLConversationInfoController.h"
#import "ZFLCoreBridge.h"
#import "ZFLDesignTokens.h"

@implementation ZFLConversationInfoController {
    UIImageView *_avatarView;
    UILabel *_titleLbl;
    UILabel *_subLbl;
    UISegmentedControl *_sharedSeg;
    NSInteger _sharedTab;
}

- (instancetype)init {
    self = [super initWithStyle:UITableViewStyleGrouped];
    if (self) {
        _participants = @[];
        _commonGroups = @[];
        _sharedMedia = @[];
        self.title = @"Conversation Info";
    }
    return self;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.navigationItem.leftBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(onDone:)];

    UIView *header = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 320.0, 146.0)];
    _avatarView = [[UIImageView alloc] initWithFrame:CGRectMake(124.0, 14.0, 72.0, 72.0)];
    _avatarView.layer.cornerRadius = 36.0;
    _avatarView.clipsToBounds = YES;
    _avatarView.contentMode = UIViewContentModeScaleAspectFill;
    _avatarView.autoresizingMask = UIViewAutoresizingFlexibleLeftMargin | UIViewAutoresizingFlexibleRightMargin;
    [header addSubview:_avatarView];

    _titleLbl = [[UILabel alloc] initWithFrame:CGRectMake(16.0, 92.0, 288.0, 24.0)];
    _titleLbl.font = [UIFont systemFontOfSize:18.0 weight:UIFontWeightBold];
    _titleLbl.textAlignment = NSTextAlignmentCenter;
    _titleLbl.autoresizingMask = UIViewAutoresizingFlexibleWidth;
    [header addSubview:_titleLbl];

    _subLbl = [[UILabel alloc] initWithFrame:CGRectMake(16.0, 118.0, 288.0, 18.0)];
    _subLbl.font = [UIFont systemFontOfSize:13.0];
    _subLbl.textAlignment = NSTextAlignmentCenter;
    _subLbl.autoresizingMask = UIViewAutoresizingFlexibleWidth;
    [header addSubview:_subLbl];

    self.tableView.tableHeaderView = header;
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(applyTheme) name:ZFLThemeDidChangeNotification object:nil];
    [self refreshHeader];
    [self applyTheme];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)refreshHeader {
    self.title = self.isGroup ? @"Group Info" : @"Contact Info";
    _titleLbl.text = self.displayName.length ? self.displayName : self.dialogId;
    _subLbl.text = self.subtitleText.length ? self.subtitleText : self.dialogId;
    if (self.avatarURL.length) {
        __weak typeof(_avatarView) wv = _avatarView;
        [ZFLCoreBridge loadAvatarForURLString:self.avatarURL completion:^(UIImage *img) {
            if (img) wv.image = img;
        }];
    }
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.windowColor;
    self.tableView.backgroundColor = p.windowColor;
    self.tableView.separatorColor = p.outlineColor;
    _avatarView.backgroundColor = p.surfaceColor;
    _titleLbl.textColor = p.textColor;
    _subLbl.textColor = p.secondaryColor;
    if (self.navigationController) {
        [[ZFLThemeManager sharedManager] applyThemeToNavigationBar:self.navigationController.navigationBar];
    }
    [self.tableView reloadData];
}

- (void)onDone:(id)sender {
    (void)sender;
    [self dismissViewControllerAnimated:YES completion:nil];
}

- (NSArray<NSDictionary *> *)filteredSharedItems {
    NSString *want = (_sharedTab == 0) ? @"media" : ((_sharedTab == 1) ? @"doc" : @"link");
    NSMutableArray *out = [NSMutableArray array];
    for (NSDictionary *d in self.sharedMedia) {
        NSString *k = [d[@"kind"] isKindOfClass:[NSString class]] ? d[@"kind"] : @"doc";
        if ([k isEqualToString:want]) [out addObject:d];
    }
    return out;
}

- (NSInteger)numberOfSectionsInTableView:(UITableView *)tableView {
    (void)tableView;
    return self.isGroup ? 5 : 4;
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    (void)tableView;
    if (section == 0) return self.isGroup ? 5 : 5; // Chat controls
    if (section == 1) {
        NSArray *items = [self filteredSharedItems];
        return 1 + MAX(1, (NSInteger)items.count);
    }
    if (self.isGroup) {
        if (section == 2) return 4; // Group settings + Invite link
        if (section == 3) return (self.isSelfAdmin ? 1 : 0) + MAX(1, (NSInteger)self.participants.count);
        return 1; // Leave Group
    } else {
        if (section == 2) return MAX(1, (NSInteger)self.commonGroups.count);
        return 1; // Block / Unblock
    }
}

- (NSString *)tableView:(UITableView *)tableView titleForHeaderInSection:(NSInteger)section {
    (void)tableView;
    if (section == 0) return @"Chat & Privacy";
    if (section == 1) return @"Shared Media, Docs & Links";
    if (self.isGroup) {
        if (section == 2) return @"Group Administration";
        if (section == 3) return [NSString stringWithFormat:@"Participants (%lu)", (unsigned long)self.participants.count];
        return @"Danger Zone";
    }
    return section == 2 ? @"Groups in Common" : @"Safety";
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:@"InfoCell"];
    if (!cell) cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleValue1 reuseIdentifier:@"InfoCell"];
    [[ZFLThemeManager sharedManager] applyThemeToCell:cell grouped:YES];
    cell.accessoryType = UITableViewCellAccessoryNone;
    cell.textLabel.textColor = p.textColor;
    cell.detailTextLabel.textColor = p.secondaryColor;
    cell.detailTextLabel.text = nil;

    if (indexPath.section == 0) {
        if (indexPath.row == 0) {
            cell.textLabel.text = @"Disappearing Messages";
            cell.detailTextLabel.text = self.ephemeralSeconds == 86400 ? @"24 Hours" : (self.ephemeralSeconds == 604800 ? @"7 Days" : (self.ephemeralSeconds == 7776000 ? @"90 Days" : @"Off"));
            cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
        } else if (indexPath.row == 1) {
            cell.textLabel.text = @"Mute Notifications";
            cell.detailTextLabel.text = self.isMuted ? @"Muted" : @"Off";
        } else if (indexPath.row == 2) {
            cell.textLabel.text = @"Lock Chat (App Lock Gate)";
            cell.detailTextLabel.text = self.isLockedChat ? @"Locked" : @"Unlocked";
        } else if (indexPath.row == 3) {
            cell.textLabel.text = @"Favorite Chat";
            cell.detailTextLabel.text = self.isFavorite ? @"Yes" : @"No";
        } else {
            cell.textLabel.text = @"Chat Labels";
            cell.detailTextLabel.text = @"Manage";
            cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
        }
        return cell;
    }

    if (indexPath.section == 1) {
        if (indexPath.row == 0) {
            if (!_sharedSeg) {
                _sharedSeg = [[UISegmentedControl alloc] initWithItems:@[@"Media", @"Docs", @"Links"]];
                _sharedSeg.selectedSegmentIndex = _sharedTab;
                [_sharedSeg addTarget:self action:@selector(onSharedSegChanged:) forControlEvents:UIControlEventValueChanged];
            }
            _sharedSeg.tintColor = p.accentColor;
            _sharedSeg.frame = CGRectInset(cell.contentView.bounds, 12.0, 6.0);
            _sharedSeg.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
            [cell.contentView addSubview:_sharedSeg];
            cell.textLabel.text = @"";
            return cell;
        }
        if ([_sharedSeg superview] == cell.contentView) [_sharedSeg removeFromSuperview];
        NSArray *items = [self filteredSharedItems];
        if (!items.count) {
            cell.textLabel.text = @"None yet";
            cell.textLabel.textColor = p.secondaryColor;
            return cell;
        }
        NSDictionary *item = items[(NSUInteger)(indexPath.row - 1)];
        cell.textLabel.text = item[@"title"] ?: @"Item";
        cell.detailTextLabel.text = item[@"date"] ?: @"Open";
        cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
        return cell;
    }

    if (self.isGroup) {
        if (indexPath.section == 2) {
            if (indexPath.row == 0) {
                cell.textLabel.text = @"Group Subject";
                cell.detailTextLabel.text = self.displayName ?: @"";
                cell.accessoryType = self.isSelfAdmin ? UITableViewCellAccessoryDisclosureIndicator : UITableViewCellAccessoryNone;
            } else if (indexPath.row == 1) {
                cell.textLabel.text = @"Only Admins Edit Info";
                cell.detailTextLabel.text = self.isGroupLocked ? @"On" : @"Off";
            } else if (indexPath.row == 2) {
                cell.textLabel.text = @"Announcement Mode (Admins Send)";
                cell.detailTextLabel.text = self.isAnnouncementOnly ? @"On" : @"Off";
            } else {
                cell.textLabel.text = @"Group Invite Link";
                cell.detailTextLabel.text = self.inviteLink.length ? @"Tap to copy/reset" : (self.isSelfAdmin ? @"Fetch" : @"Admins only");
                cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
            }
            return cell;
        }
        if (indexPath.section == 3) {
            NSInteger offset = self.isSelfAdmin ? 1 : 0;
            if (self.isSelfAdmin && indexPath.row == 0) {
                cell.textLabel.text = @"+ Add Participant";
                cell.textLabel.textColor = p.accentColor;
                return cell;
            }
            if (!self.participants.count) {
                cell.textLabel.text = @"Tap Refresh Metadata to load participants";
                cell.textLabel.textColor = p.secondaryColor;
                return cell;
            }
            NSDictionary *part = self.participants[(NSUInteger)(indexPath.row - offset)];
            NSString *name = [part[@"name"] isKindOfClass:[NSString class]] && [part[@"name"] length] ? part[@"name"] : (part[@"jid"] ?: @"Member");
            cell.textLabel.text = name;
            cell.detailTextLabel.text = [part[@"is_super_admin"] boolValue] ? @"Owner" : ([part[@"is_admin"] boolValue] ? @"Admin" : @"Member");
            return cell;
        }
        cell.textLabel.text = @"Leave Group";
        cell.textLabel.textColor = p.dangerColor;
        return cell;
    } else {
        if (indexPath.section == 2) {
            if (!self.commonGroups.count) {
                cell.textLabel.text = @"No common groups cached";
                cell.textLabel.textColor = p.secondaryColor;
            } else {
                NSDictionary *g = self.commonGroups[(NSUInteger)indexPath.row];
                cell.textLabel.text = g[@"title"] ?: g[@"jid"];
            }
            return cell;
        }
        cell.textLabel.text = self.isBlocked ? @"Unblock Contact" : @"Block Contact";
        cell.textLabel.textColor = p.dangerColor;
        return cell;
    }
}

- (void)onSharedSegChanged:(UISegmentedControl *)seg {
    _sharedTab = seg.selectedSegmentIndex;
    [self.tableView reloadSections:[NSIndexSet indexSetWithIndex:1] withRowAnimation:UITableViewRowAnimationNone];
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    if (indexPath.section == 0) {
        if (indexPath.row == 0) {
            UIAlertController *sheet = [UIAlertController alertControllerWithTitle:@"Disappearing Messages" message:@"Choose timer duration" preferredStyle:UIAlertControllerStyleActionSheet];
            NSArray *choices = @[@[@"Off", @0], @[@"24 Hours", @86400], @[@"7 Days", @604800], @[@"90 Days", @7776000]];
            for (NSArray *pair in choices) {
                uint32_t secs = [pair[1] unsignedIntValue];
                [sheet addAction:[UIAlertAction actionWithTitle:pair[0] style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
                    (void)a;
                    self.ephemeralSeconds = secs;
                    [self.tableView reloadData];
                    [self.delegate conversationInfo:self didSelectDisappearingSeconds:secs];
                }]];
            }
            [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
            sheet.popoverPresentationController.sourceView = self.tableView;
            sheet.popoverPresentationController.sourceRect = [self.tableView rectForRowAtIndexPath:indexPath];
            [self presentViewController:sheet animated:YES completion:nil];
        } else if (indexPath.row == 1) {
            self.isMuted = !self.isMuted;
            [self.delegate conversationInfo:self didToggleChatFlag:@"mute" enabled:self.isMuted];
            [self.tableView reloadRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationNone];
        } else if (indexPath.row == 2) {
            self.isLockedChat = !self.isLockedChat;
            [self.delegate conversationInfo:self didToggleChatFlag:@"lock" enabled:self.isLockedChat];
            [self.tableView reloadRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationNone];
        } else if (indexPath.row == 3) {
            self.isFavorite = !self.isFavorite;
            [self.delegate conversationInfo:self didToggleChatFlag:@"favorite" enabled:self.isFavorite];
            [self.tableView reloadRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationNone];
        } else {
            [self.delegate conversationInfoDidRequestManageLabels:self];
        }
        return;
    }
    if (indexPath.section == 1 && indexPath.row > 0) {
        NSArray *items = [self filteredSharedItems];
        if ((NSUInteger)(indexPath.row - 1) < items.count) {
            [self.delegate conversationInfo:self didOpenSharedItem:items[(NSUInteger)(indexPath.row - 1)]];
        }
        return;
    }
    if (self.isGroup) {
        if (indexPath.section == 2) {
            if (!self.isSelfAdmin) return;
            if (indexPath.row == 0) {
                UIAlertController *a = [UIAlertController alertControllerWithTitle:@"Edit Group Subject" message:nil preferredStyle:UIAlertControllerStyleAlert];
                [a addTextFieldWithConfigurationHandler:^(UITextField *tf) { tf.text = self.displayName; }];
                [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                [a addAction:[UIAlertAction actionWithTitle:@"Save" style:UIAlertActionStyleDefault handler:^(UIAlertAction *act) {
                    (void)act;
                    NSString *subj = a.textFields.firstObject.text;
                    if (subj.length) [self.delegate conversationInfo:self didRequestGroupAction:7 arg:subj flag:NO];
                }]];
                [self presentViewController:a animated:YES completion:nil];
            } else if (indexPath.row == 1) {
                self.groupLocked = !self.groupLocked;
                [self.delegate conversationInfo:self didRequestGroupAction:5 arg:nil flag:self.groupLocked];
                [self.tableView reloadRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationNone];
            } else if (indexPath.row == 2) {
                self.announcementOnly = !self.announcementOnly;
                [self.delegate conversationInfo:self didRequestGroupAction:6 arg:nil flag:self.announcementOnly];
                [self.tableView reloadRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationNone];
            } else if (indexPath.row == 3) {
                UIAlertController *sheet = [UIAlertController alertControllerWithTitle:@"Group Invite Link" message:self.inviteLink ?: @"Fetch or revoke link" preferredStyle:UIAlertControllerStyleActionSheet];
                if (self.inviteLink.length) {
                    [sheet addAction:[UIAlertAction actionWithTitle:@"Copy Link" style:UIAlertActionStyleDefault handler:^(UIAlertAction *act) {
                        (void)act;
                        [UIPasteboard generalPasteboard].string = self.inviteLink;
                    }]];
                }
                [sheet addAction:[UIAlertAction actionWithTitle:@"Fetch Current Link" style:UIAlertActionStyleDefault handler:^(UIAlertAction *act) {
                    (void)act;
                    [self.delegate conversationInfo:self didRequestGroupAction:10 arg:nil flag:NO];
                }]];
                [sheet addAction:[UIAlertAction actionWithTitle:@"Revoke & Reset Link" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *act) {
                    (void)act;
                    [self.delegate conversationInfo:self didRequestGroupAction:10 arg:nil flag:YES];
                }]];
                [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                sheet.popoverPresentationController.sourceView = self.tableView;
                sheet.popoverPresentationController.sourceRect = [self.tableView rectForRowAtIndexPath:indexPath];
                [self presentViewController:sheet animated:YES completion:nil];
            }
        } else if (indexPath.section == 3 && self.isSelfAdmin) {
            if (indexPath.row == 0) {
                UIAlertController *a = [UIAlertController alertControllerWithTitle:@"Add Participant" message:@"Enter JID (e.g. 15551234567@s.whatsapp.net)" preferredStyle:UIAlertControllerStyleAlert];
                [a addTextFieldWithConfigurationHandler:^(UITextField *tf) { tf.placeholder = @"phone@s.whatsapp.net"; }];
                [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                [a addAction:[UIAlertAction actionWithTitle:@"Add" style:UIAlertActionStyleDefault handler:^(UIAlertAction *act) {
                    (void)act;
                    NSString *jid = [a.textFields.firstObject.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
                    if (jid.length) [self.delegate conversationInfo:self didRequestGroupAction:1 arg:jid flag:NO];
                }]];
                [self presentViewController:a animated:YES completion:nil];
            } else if ((NSUInteger)(indexPath.row - 1) < self.participants.count) {
                NSDictionary *part = self.participants[(NSUInteger)(indexPath.row - 1)];
                NSString *jid = part[@"jid"] ?: @"";
                BOOL isAdmin = [part[@"is_admin"] boolValue];
                UIAlertController *sheet = [UIAlertController alertControllerWithTitle:(part[@"name"] ?: jid) message:jid preferredStyle:UIAlertControllerStyleActionSheet];
                [sheet addAction:[UIAlertAction actionWithTitle:(isAdmin ? @"Dismiss as Admin" : @"Make Group Admin") style:UIAlertActionStyleDefault handler:^(UIAlertAction *act) {
                    (void)act;
                    [self.delegate conversationInfo:self didRequestGroupAction:(isAdmin ? 4 : 3) arg:jid flag:NO];
                }]];
                [sheet addAction:[UIAlertAction actionWithTitle:@"Remove from Group" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *act) {
                    (void)act;
                    [self.delegate conversationInfo:self didRequestGroupAction:2 arg:jid flag:NO];
                }]];
                [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                sheet.popoverPresentationController.sourceView = self.tableView;
                sheet.popoverPresentationController.sourceRect = [self.tableView rectForRowAtIndexPath:indexPath];
                [self presentViewController:sheet animated:YES completion:nil];
            }
        } else if (indexPath.section == 4) {
            UIAlertController *a = [UIAlertController alertControllerWithTitle:@"Leave Group?" message:@"You will no longer receive messages from this group." preferredStyle:UIAlertControllerStyleAlert];
            [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
            [a addAction:[UIAlertAction actionWithTitle:@"Leave Group" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *act) {
                (void)act;
                [self.delegate conversationInfo:self didRequestGroupAction:8 arg:nil flag:NO];
                [self dismissViewControllerAnimated:YES completion:nil];
            }]];
            [self presentViewController:a animated:YES completion:nil];
        }
    } else if (indexPath.section == 3) {
        self.isBlocked = !self.isBlocked;
        [self.delegate conversationInfo:self didToggleChatFlag:@"block" enabled:self.isBlocked];
        [self.tableView reloadRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationNone];
    }
}

@end
