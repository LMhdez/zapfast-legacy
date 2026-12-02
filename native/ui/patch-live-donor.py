#!/usr/bin/env python3
"""Patch only donor integration points; assert pinned source anchors."""
from pathlib import Path

def patch(path, pairs):
    p=Path(path)
    text=p.read_text()
    for old,new in pairs:
        assert text.count(old)==1, (path, old)
        text=text.replace(old,new,1)
    p.write_text(text)

patch("Core/Services/NGServiceContainer.m", [
    ('@interface NGServiceContainer ()', 'extern id<NGMessagingBackend> ZFLApplicationBackend(void);\n\n@interface NGServiceContainer ()'),
    ('_backend = [[NGMockMessagingBackend alloc] init];', '_backend = ZFLApplicationBackend();'),
])
patch("App/NGAppCoordinator.m", [
    ('@interface NGAppCoordinator ()', 'extern void ZFLAttachAccount(UITabBarController *);\n\n@interface NGAppCoordinator ()'),
    ('    self.window.rootViewController = self.tabBarController;', '    ZFLAttachAccount(self.tabBarController);\n    self.window.rootViewController = self.tabBarController;'),
])
patch("UI/Chats/NGChatsViewController.m", [
    ('    [self.view addSubview:self.tableView];', '''    [self.view addSubview:self.tableView];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(liveChanged:)
        name:@"ZFLLiveMessagesChanged" object:self.backend];'''),
    ('- (void)reloadDialogs {', '''- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)liveChanged:(NSNotification *)note { [self reloadDialogs]; }

- (void)reloadDialogs {'''),
])
patch("UI/Chat/NGChatViewController.m", [
    ('    [self reloadMessages];\n}', '''    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(liveChanged:)
        name:@"ZFLLiveMessagesChanged" object:self.backend];
    [self reloadMessages];
}'''),
    ('- (void)reloadMessages {', '''- (void)liveChanged:(NSNotification *)note { [self reloadMessages]; }

- (void)reloadMessages {'''),
    ('        weakSelf.messages = messages;', '''        UITableView *table=weakSelf.tableView;
        BOOL stick=!weakSelf.hasScrolledToBottom ||
            (table.contentSize.height-CGRectGetMaxY(table.bounds)<80.0);
        weakSelf.messages = messages;'''),
    ('        [weakSelf scrollToBottomAnimated:NO];\n        weakSelf.hasScrolledToBottom = YES;',
     '        if(stick) [weakSelf scrollToBottomAnimated:NO];\n        weakSelf.hasScrolledToBottom = YES;'),
    ('''        if (message == nil) {
            return;
        }

        NSMutableArray *updatedMessages = [weakSelf.messages mutableCopy];
        [updatedMessages addObject:message];
        weakSelf.messages = [updatedMessages copy];
        [weakSelf rebuildSectionsFromMessages:weakSelf.messages];
        [weakSelf.layoutCache removeAllHeights];
        [weakSelf.tableView reloadData];
        [weakSelf scrollToBottomAnimated:YES];''',
     '''        if (message == nil) {
            [inputBar restoreDraftIfEmpty:text];
            if(weakSelf.view.window && !weakSelf.presentedViewController) {
                UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Send not confirmed"
                    message:@"Check Account and your phone before retrying. No automatic retry."
                    preferredStyle:UIAlertControllerStyleAlert];
                [a addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
                [weakSelf presentViewController:a animated:YES completion:nil];
            }
            return;
        }
        [weakSelf reloadMessages];
        [weakSelf scrollToBottomAnimated:YES];'''),
])
patch("UI/Chat/NGChatInputBar.h", [
    ('@property (nonatomic, weak) id<NGChatInputBarDelegate> delegate;',
     '@property (nonatomic, weak) id<NGChatInputBarDelegate> delegate;\n- (void)restoreDraftIfEmpty:(NSString *)text;'),
])
patch("UI/Chat/NGChatInputBar.m", [
    ('- (void)sendButtonPressed {', '''- (void)restoreDraftIfEmpty:(NSString *)text {
    if(self.textField.text.length==0) self.textField.text=text;
}

- (void)sendButtonPressed {'''),
])
patch("UI/Chat/NGMessageCell.m", [
    ('static CGFloat const NGBubbleHorizontalPadding', 'extern NSString *ZFLDisplayText(NGMessage *);\n\nstatic CGFloat const NGBubbleHorizontalPadding'),
    ('[message.text boundingRectWithSize:', '[ZFLDisplayText(message) boundingRectWithSize:'),
    ('self.messageLabel.text = message.text;', 'self.messageLabel.text = ZFLDisplayText(message);'),
    ('[self.message.text boundingRectWithSize:', '[ZFLDisplayText(self.message) boundingRectWithSize:'),
])
patch("UI/Settings/NGSettingsViewController.m", [
    ('@"Mock account"', '@"Manage in Account tab"'),
    ('@"+000 000 0000"', '@"Not displayed"'),
    ('@"MockBackend"', '@"Native Rust · self-chat preview"'),
])
patch("UI/Common/NGTheme.m", [
    ('@"2795F0"', '@"128C7E"'), ('@"49A8F6"', '@"128C7E"'),
    ('@"DDEFFF"', '@"DCF8C6"'), ('@"F2F5F7"', '@"EFEAE2"'),
])
