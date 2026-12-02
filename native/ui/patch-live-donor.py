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
    ('    [self.view addSubview:self.inputBar];', '''    [self.view addSubview:self.inputBar];
    self.inputBar.hidden=![self.dialog.identifier isEqualToString:@"self"];
    if(self.inputBar.hidden) self.navigationItem.prompt=@"Read-only preview";'''),
    ('    CGFloat inputHeight = 52.0;', '    CGFloat inputHeight = self.inputBar.hidden?0.0:52.0;'),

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
    ('static CGFloat const NGBubbleHorizontalPadding', 'extern NSString *ZFLDisplayText(NGMessage *);\nextern UIImage *ZFLInlineImage(NGMessage *);\nextern CGFloat ZFLInlineHeight(NGMessage *);\n\nstatic CGFloat const NGBubbleHorizontalPadding'),
    ('@property (nonatomic, strong) UILabel *messageLabel;', '@property (nonatomic, strong) UILabel *messageLabel;\n@property (nonatomic, strong) UIImageView *inlineImageView;'),
    ('        [_bubbleView addSubview:_messageLabel];', '''        [_bubbleView addSubview:_messageLabel];
        _inlineImageView=[[UIImageView alloc]initWithFrame:CGRectZero];
        _inlineImageView.contentMode=UIViewContentModeScaleAspectFit;
        _inlineImageView.clipsToBounds=YES;
        [_bubbleView addSubview:_inlineImageView];'''),
    ('    return ceil(textBounds.size.height) + (NGBubbleVerticalPadding * 2.0) + (NGBubbleTopBottomSpacing * 2.0);',
     '''    CGFloat preview=ZFLInlineHeight(message);
    return ceil(textBounds.size.height) + (NGBubbleVerticalPadding * 2.0) +
        (NGBubbleTopBottomSpacing * 2.0) + (preview>0?preview+6.0:0);'''),
    ('    self.message = message;', '''    self.message = message;
    self.inlineImageView.image=ZFLInlineImage(message);
    self.inlineImageView.hidden=self.inlineImageView.image==nil;'''),
    ('    CGFloat textWidth = ceil(textBounds.size.width);',
     '''    CGFloat preview=self.inlineImageView.image?ZFLInlineHeight(self.message):0;
    CGFloat previewWidth=preview>0?MIN(maxTextWidth,160.0):0;
    CGFloat textWidth = MAX(ceil(textBounds.size.width),previewWidth);'''),
    ('    CGFloat bubbleHeight = textHeight + (NGBubbleVerticalPadding * 2.0);',
     '    CGFloat bubbleHeight = textHeight + (NGBubbleVerticalPadding * 2.0) + (preview>0?preview+6.0:0);'),
    ('    self.messageLabel.frame = CGRectIntegral(CGRectMake(NGBubbleHorizontalPadding,\n                                                        NGBubbleVerticalPadding,',
     '''    self.inlineImageView.frame=CGRectIntegral(CGRectMake(NGBubbleHorizontalPadding,
        NGBubbleVerticalPadding,previewWidth,preview));
    self.messageLabel.frame = CGRectIntegral(CGRectMake(NGBubbleHorizontalPadding,
                                                        NGBubbleVerticalPadding+(preview>0?preview+6.0:0),'''),
    ('    return maxBubbleWidth - (NGBubbleHorizontalPadding * 2.0);',
     '    return MAX(1.0,maxBubbleWidth - (NGBubbleHorizontalPadding * 2.0));'),
    ('[message.text boundingRectWithSize:', '[ZFLDisplayText(message) boundingRectWithSize:'),
    ('self.messageLabel.text = message.text;', 'self.messageLabel.text = ZFLDisplayText(message);'),
    ('[self.message.text boundingRectWithSize:', '[ZFLDisplayText(self.message) boundingRectWithSize:'),
])
patch("UI/Settings/NGSettingsViewController.m", [
    ('@"Mock account"', '@"Manage in Account tab"'),
    ('@"+000 000 0000"', '@"Not displayed"'),
    ('@"MockBackend"', '@"Native Rust · direct chat preview"'),
])
patch("UI/Common/NGTheme.m", [
    ('@"2795F0"', '@"128C7E"'), ('@"49A8F6"', '@"128C7E"'),
    ('@"DDEFFF"', '@"DCF8C6"'), ('@"F2F5F7"', '@"EFEAE2"'),
])
