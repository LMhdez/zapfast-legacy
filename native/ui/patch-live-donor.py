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
    ('    settingsNavigationController.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"Settings" image:nil tag:1];',
     '    UIImage *settingsIcon = [[UIImage imageNamed:@"tab-settings"] imageWithRenderingMode:UIImageRenderingModeAlwaysTemplate];\n    settingsNavigationController.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"Settings" image:settingsIcon tag:1];'),
    ('        splitViewController.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"Chats" image:nil tag:0];',
     '        UIImage *chatsIcon = [[UIImage imageNamed:@"tab-chats"] imageWithRenderingMode:UIImageRenderingModeAlwaysTemplate];\n        splitViewController.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"Chats" image:chatsIcon tag:0];\n        splitViewController.edgesForExtendedLayout = UIRectEdgeNone;\n        splitViewController.view.backgroundColor = [NGTheme backgroundColor];'),
    ('        self.phoneChatsNavigationController.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"Chats" image:nil tag:0];',
     '        UIImage *chatsIcon = [[UIImage imageNamed:@"tab-chats"] imageWithRenderingMode:UIImageRenderingModeAlwaysTemplate];\n        self.phoneChatsNavigationController.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"Chats" image:chatsIcon tag:0];'),
    ('    self.window.rootViewController = self.tabBarController;', '''    ZFLAttachAccount(self.tabBarController);
    self.tabBarController.tabBar.barTintColor = [NGTheme surfaceColor];
    self.tabBarController.tabBar.tintColor = [NGTheme accentColor];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflAppearanceChanged:) name:@"ZFLAppearanceDidChangeNotification" object:nil];
    self.window.rootViewController = self.tabBarController;'''),
    ('        [self.phoneChatsNavigationController pushViewController:chatViewController animated:YES];\n    }\n}\n\n@end\n', '''        [self.phoneChatsNavigationController pushViewController:chatViewController animated:YES];
    }
}

- (void)zflAppearanceChanged:(NSNotification *)note {
    [NGTheme applyGlobalAppearance];
    self.window.backgroundColor = [NGTheme backgroundColor];
    self.window.tintColor = [NGTheme accentColor];
    self.tabBarController.view.backgroundColor = [NGTheme backgroundColor];
    self.tabBarController.tabBar.barTintColor = [NGTheme surfaceColor];
    self.tabBarController.tabBar.tintColor = [NGTheme accentColor];
    for (UIViewController *vc in self.tabBarController.viewControllers) {
        if ([vc isKindOfClass:[UINavigationController class]]) {
            UINavigationBar *bar = ((UINavigationController *)vc).navigationBar;
            bar.barTintColor = [NGTheme surfaceColor];
            bar.tintColor = [NGTheme accentColor];
            [bar setTitleTextAttributes:@{NSForegroundColorAttributeName:[NGTheme primaryTextColor], NSFontAttributeName:[NGTheme navigationTitleFont]}];
        } else if ([vc isKindOfClass:[UISplitViewController class]]) {
            vc.view.backgroundColor = [NGTheme backgroundColor];
            for (UIViewController *sub in ((UISplitViewController *)vc).viewControllers) {
                if ([sub isKindOfClass:[UINavigationController class]]) {
                    UINavigationBar *bar = ((UINavigationController *)sub).navigationBar;
                    bar.barTintColor = [NGTheme surfaceColor];
                    bar.tintColor = [NGTheme accentColor];
                    [bar setTitleTextAttributes:@{NSForegroundColorAttributeName:[NGTheme primaryTextColor], NSFontAttributeName:[NGTheme navigationTitleFont]}];
                }
            }
        }
    }
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

@end
'''),
])
patch("UI/Chats/NGChatsViewController.m", [
    ('static NSString * const NGDialogCellIdentifier = @"NGDialogCell";', '''extern BOOL ZFLPersonalIsBackend(id);
extern void ZFLPersonalChatsMenu(id,UIViewController *);
extern void ZFLPersonalOpenSearch(id,UIViewController *,NSString *);

static NSString * const NGDialogCellIdentifier = @"NGDialogCell";'''),
    ('    self.view.backgroundColor = [NGTheme backgroundColor];', '    self.view.backgroundColor = [NGTheme surfaceColor];'),
    ('    self.tableView.rowHeight = 72.0;', '    self.tableView.rowHeight = [NGTheme dialogRowHeight];\n    self.tableView.tableFooterView = [[UIView alloc] initWithFrame:CGRectZero];'),
    ('    [self.view addSubview:self.tableView];', '''    [self.view addSubview:self.tableView];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(liveChanged:)
        name:@"ZFLLiveMessagesChanged" object:self.backend];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflAppearanceChanged:)
        name:@"ZFLAppearanceDidChangeNotification" object:nil];
    if(ZFLPersonalIsBackend(self.backend)){
        self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithTitle:@"Menu"
            style:UIBarButtonItemStylePlain target:self action:@selector(zflChatsMenu)];
        self.navigationItem.leftBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemSearch target:self action:@selector(zflOpenSearch)];
    }'''),
    ('- (void)reloadDialogs {', '''- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)liveChanged:(NSNotification *)note {
    NSString *ck = [note.userInfo[@"kind"] isKindOfClass:[NSString class]] ? note.userInfo[@"kind"] : nil;
    if ([ck isEqualToString:@"presence"]) return;
    [self reloadDialogs];
}
- (void)zflAppearanceChanged:(NSNotification *)note {
    self.view.backgroundColor = [NGTheme surfaceColor];
    self.tableView.backgroundColor = [NGTheme surfaceColor];
    self.tableView.separatorColor = [NGTheme separatorColor];
    self.tableView.rowHeight = [NGTheme dialogRowHeight];
    [self.tableView reloadData];
}
- (void)zflChatsMenu { ZFLPersonalChatsMenu(self.backend,self); }
- (void)zflOpenSearch { ZFLPersonalOpenSearch(self.backend,self,nil); }

- (void)reloadDialogs {'''),
])
patch("UI/Chat/NGChatViewController.m", [
    ('static NSString * const NGMessageCellIdentifier', '''extern BOOL ZFLArchiveDemoIsBackend(id);
extern NSString *ZFLArchiveDemoStatus(id);
extern BOOL ZFLArchiveDemoCanLoad(id);
extern void ZFLArchiveDemoLoad(id);
extern void ZFLArchiveDemoClose(id);
extern void ZFLArchiveDemoAnchor(id,BOOL,CGFloat);
extern BOOL ZFLPersonalIsBackend(id);
extern BOOL ZFLPersonalCanSend(id,NSString *);
extern BOOL ZFLPersonalCanAttach(id,NSString *);
extern void ZFLPersonalPickAttachment(id,NSString *,UIViewController *);
extern void ZFLPersonalOpenMedia(id,NGMessage *,UIViewController *);
extern void ZFLPersonalLongPressMessage(id,NGMessage *,NSString *,UIViewController *);
extern void ZFLPersonalDialogMenu(id,NSString *,UIViewController *);
extern void ZFLPersonalToggleVoice(id,NSString *,UIViewController *);
extern BOOL ZFLPersonalIsRecording(id,NSString *);
extern void ZFLPersonalOpenStickers(id,NSString *,UIViewController *);
extern void ZFLPersonalLoadDraft(id,NSString *,void(^)(NSString *));
extern void ZFLPersonalSaveDraft(id,NSString *,NSString *);
extern void ZFLPersonalTypingChanged(id,NSString *,BOOL);
extern void ZFLPersonalHistoryOpen(id,NSString *);
extern void ZFLPersonalNotificationVisible(id,NSString *,BOOL);
extern void ZFLPersonalHistoryClose(id,NSString *);
extern BOOL ZFLPersonalHistoryCanLoad(id,NSString *);
extern NSString *ZFLPersonalHistoryStatus(id,NSString *);
extern void ZFLPersonalHistoryLoad(id,NSString *);
extern BOOL ZFLPersonalHistoryCanRequestPhone(id,NSString *);
extern void ZFLPersonalHistoryRequestPhone(id,NSString *);

static NSString * const NGMessageCellIdentifier'''),
    ('    [self.view addSubview:self.inputBar];', '''    [self.view addSubview:self.inputBar];
    self.inputBar.hidden=ZFLPersonalIsBackend(self.backend)?!ZFLPersonalCanSend(self.backend,self.dialog.identifier):![self.dialog.identifier isEqualToString:@"self"];
    if(self.inputBar.hidden) self.navigationItem.prompt=@"Connect to send";
    UILongPressGestureRecognizer *lp=[[UILongPressGestureRecognizer alloc]initWithTarget:self action:@selector(zflLongPress:)];
    [self.tableView addGestureRecognizer:lp];
    if(ZFLPersonalIsBackend(self.backend)){
        __weak typeof(self) weakChat=self;
        ZFLPersonalLoadDraft(self.backend,self.dialog.identifier,^(NSString *draft){
            if(weakChat&&draft.length)[weakChat.inputBar setDraftTextIfEmpty:draft];
        });
    }'''),
    ('    [super viewDidAppear:animated];', '''    [super viewDidAppear:animated];
    ZFLPersonalNotificationVisible(self.backend,self.dialog.identifier,YES);'''),
    ('    CGFloat inputHeight = 52.0;', '    CGFloat inputHeight = self.inputBar.hidden?0.0:52.0;'),

    ('    [self reloadMessages];\n}', '''    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(liveChanged:)
        name:@"ZFLLiveMessagesChanged" object:self.backend];
    [self reloadMessages];
    if(ZFLArchiveDemoIsBackend(self.backend)){
        self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithTitle:@"Older"
            style:UIBarButtonItemStylePlain target:self action:@selector(zflLoadOlder)];
        ZFLArchiveDemoLoad(self.backend);
    }else if(ZFLPersonalIsBackend(self.backend)){
        self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc]initWithTitle:@"Older"
            style:UIBarButtonItemStylePlain target:self action:@selector(zflLoadOlder)];
        self.navigationItem.rightBarButtonItems=@[self.navigationItem.rightBarButtonItem,
            [[UIBarButtonItem alloc]initWithTitle:@"Actions" style:UIBarButtonItemStylePlain target:self action:@selector(zflDialogMenu)],
            [[UIBarButtonItem alloc]initWithTitle:@"Attach" style:UIBarButtonItemStylePlain target:self action:@selector(zflAttach)]];
        ZFLPersonalHistoryOpen(self.backend,self.dialog.identifier);
        [self zflRefreshHistoryButton];
    }
}'''),
    ('@property (nonatomic, assign) BOOL hasScrolledToBottom;', '''@property (nonatomic, assign) BOOL hasScrolledToBottom;
@property (nonatomic, assign) NSUInteger reloadGeneration;'''),
    ('- (CGFloat)tableView:(UITableView *)tableView heightForRowAtIndexPath:(NSIndexPath *)indexPath {', '''- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:NO];
    if(indexPath.section>=self.sectionedMessages.count)return;
    NSArray *rows=self.sectionedMessages[indexPath.section];
    if(indexPath.row>=rows.count)return;
    ZFLPersonalOpenMedia(self.backend,rows[indexPath.row],self);
}
- (CGFloat)tableView:(UITableView *)tableView heightForRowAtIndexPath:(NSIndexPath *)indexPath {'''),
    ('- (void)reloadMessages {', '''- (void)liveChanged:(NSNotification *)note {
    if(ZFLArchiveDemoIsBackend(self.backend)){
        self.navigationItem.prompt=ZFLArchiveDemoStatus(self.backend);
        self.navigationItem.rightBarButtonItem.enabled=ZFLArchiveDemoCanLoad(self.backend);
        self.navigationItem.rightBarButtonItem.title=[self.navigationItem.prompt hasPrefix:@"Load failed"]?@"Retry":@"Older";
    }
    if(ZFLPersonalIsBackend(self.backend)){
        NSString *changedDlg=[note.userInfo[@"dialog"] isKindOfClass:[NSString class]]?note.userInfo[@"dialog"]:nil;
        NSString *ck=[note.userInfo[@"kind"] isKindOfClass:[NSString class]]?note.userInfo[@"kind"]:nil;
        if((changedDlg.length&&![changedDlg isEqual:self.dialog.identifier])||[ck isEqual:@"presence"]){
            return;
        }
        [self.backend fetchDialogWithIdentifier:self.dialog.identifier completion:^(NGDialog *dialog) {
            if(dialog&&[dialog.identifier isEqual:self.dialog.identifier])self.title=dialog.title;
        }];
        BOOL hidden=!ZFLPersonalCanSend(self.backend,self.dialog.identifier);
        if(self.inputBar.hidden!=hidden){self.inputBar.hidden=hidden;[self.view setNeedsLayout];}
        [self.inputBar setVoiceRecording:ZFLPersonalIsRecording(self.backend,self.dialog.identifier)];
        ZFLPersonalHistoryOpen(self.backend,self.dialog.identifier);
        [self zflRefreshHistoryButton];
    }
    [self reloadMessages];
}
- (void)zflRefreshHistoryButton {
    if(!ZFLPersonalIsBackend(self.backend))return;
    self.navigationItem.prompt=ZFLPersonalHistoryStatus(self.backend,self.dialog.identifier);
    BOOL phone=ZFLPersonalHistoryCanRequestPhone(self.backend,self.dialog.identifier);
    self.navigationItem.rightBarButtonItem.enabled=ZFLPersonalHistoryCanLoad(self.backend,self.dialog.identifier)||phone;
    self.navigationItem.rightBarButtonItem.title=phone?@"From phone":@"Older";
    if(self.navigationItem.rightBarButtonItems.count>2)self.navigationItem.rightBarButtonItems[2].enabled=ZFLPersonalCanAttach(self.backend,self.dialog.identifier);
}
- (void)zflDialogMenu { ZFLPersonalDialogMenu(self.backend,self.dialog.identifier,self); }
- (void)zflLongPress:(UILongPressGestureRecognizer *)gr {
    if(gr.state!=UIGestureRecognizerStateBegan||!ZFLPersonalIsBackend(self.backend))return;
    CGPoint pt=[gr locationInView:self.tableView];
    NSIndexPath *ip=[self.tableView indexPathForRowAtPoint:pt];
    if(!ip||ip.section>=self.sectionedMessages.count)return;
    NSArray *rows=self.sectionedMessages[ip.section];
    if(ip.row>=rows.count)return;
    ZFLPersonalLongPressMessage(self.backend,rows[ip.row],self.dialog.identifier,self);
}
- (void)chatInputBarDidTapVoice:(NGChatInputBar *)inputBar { ZFLPersonalToggleVoice(self.backend,self.dialog.identifier,self); }
- (void)chatInputBarDidTapStickers:(NGChatInputBar *)inputBar { ZFLPersonalOpenStickers(self.backend,self.dialog.identifier,self); }
- (void)chatInputBar:(NGChatInputBar *)inputBar didChangeText:(NSString *)text {
    if(!ZFLPersonalIsBackend(self.backend))return;
    ZFLPersonalSaveDraft(self.backend,text,self.dialog.identifier);
    ZFLPersonalTypingChanged(self.backend,self.dialog.identifier,text.length>0);
}
- (void)zflAttach {
    ZFLPersonalPickAttachment(self.backend,self.dialog.identifier,self);
}
- (void)zflLoadOlder {
    if(ZFLPersonalIsBackend(self.backend)){
        if(ZFLPersonalHistoryCanLoad(self.backend,self.dialog.identifier))
            ZFLPersonalHistoryLoad(self.backend,self.dialog.identifier);
        else if(ZFLPersonalHistoryCanRequestPhone(self.backend,self.dialog.identifier))
            ZFLPersonalHistoryRequestPhone(self.backend,self.dialog.identifier);
        [self zflRefreshHistoryButton];
    }else ZFLArchiveDemoLoad(self.backend);
}
// Programmatic qualification uses the same controller action and table.
- (BOOL)zflPrepareDemoAnchor {
    if(!ZFLArchiveDemoIsBackend(self.backend)||!self.view.window||!self.messages.count)return NO;
    UITableView *table=self.tableView;
    [table layoutIfNeeded];
    [table setContentOffset:CGPointMake(0,-table.contentInset.top) animated:NO];
    [table layoutIfNeeded];
    return table.indexPathsForVisibleRows.count>0;
}
- (void)scrollViewDidScroll:(UIScrollView *)scrollView {
    if(scrollView==self.tableView&&scrollView.dragging&&self.messages.count&&
       ZFLArchiveDemoCanLoad(self.backend)&&
       ![ZFLArchiveDemoStatus(self.backend) hasPrefix:@"Load failed"]&&
       scrollView.contentOffset.y<=-scrollView.contentInset.top+48.0)
        ZFLArchiveDemoLoad(self.backend);
    else if(scrollView==self.tableView&&scrollView.dragging&&self.messages.count&&
       ZFLPersonalHistoryCanLoad(self.backend,self.dialog.identifier)&&
       ![ZFLPersonalHistoryStatus(self.backend,self.dialog.identifier) hasPrefix:@"Load failed"]&&
       scrollView.contentOffset.y<=-scrollView.contentInset.top+48.0)
        [self zflLoadOlder];
}
- (void)viewWillDisappear:(BOOL)animated {
    [super viewWillDisappear:animated];
    ZFLPersonalNotificationVisible(self.backend,self.dialog.identifier,NO);
    if(self.isMovingFromParentViewController){
        ZFLArchiveDemoClose(self.backend);
        ZFLPersonalHistoryClose(self.backend,self.dialog.identifier);
    }
}

// Preserve the first visible message identity and pixel offset across
// section rebuilds, not the old index path or total content height.
- (NSIndexPath *)zflIndexPathForIdentifier:(NSString *)identifier {
    if(!identifier.length)return nil;
    NSUInteger section=0;
    for(NSArray *rows in self.sectionedMessages){
        NSUInteger row=0;
        for(NGMessage *message in rows){
            if([message.identifier isEqual:identifier])
                return [NSIndexPath indexPathForRow:row inSection:section];
            row++;
        }
        section++;
    }
    return nil;
}
- (void)reloadMessages {'''),
    ('    __weak typeof(self) weakSelf = self;\n    [self.backend fetchMessagesForDialogIdentifier:', '''    NSUInteger generation=++self.reloadGeneration;
    NSString *dialogID=[self.dialog.identifier copy];
    __weak typeof(self) weakSelf = self;
    [self.backend fetchMessagesForDialogIdentifier:'''),
    ('        weakSelf.messages = messages;', '''        if(!weakSelf||generation!=weakSelf.reloadGeneration||
           ![dialogID isEqual:weakSelf.dialog.identifier])return;
        UITableView *table=weakSelf.tableView;
        BOOL stick=!weakSelf.hasScrolledToBottom ||
            (table.contentSize.height-CGRectGetMaxY(table.bounds)<80.0);
        BOOL prepend=ZFLArchiveDemoIsBackend(weakSelf.backend)&&weakSelf.messages.count&&messages.count>weakSelf.messages.count;
        if(ZFLPersonalIsBackend(weakSelf.backend)&&weakSelf.messages.count&&messages.count>weakSelf.messages.count){
            NGMessage *first=[messages firstObject],*oldFirst=[weakSelf.messages firstObject];
            if(![first.identifier isEqual:oldFirst.identifier]&&[first.date compare:oldFirst.date]!=NSOrderedDescending)prepend=YES;
        }
        if(prepend)stick=NO;
        NSString *anchorID=nil;
        CGFloat anchorDelta=0;
        if(!stick){
            NSIndexPath *first=[[table.indexPathsForVisibleRows
                sortedArrayUsingSelector:@selector(compare:)] firstObject];
            if(first&&first.section<weakSelf.sectionedMessages.count){
                NSArray *rows=weakSelf.sectionedMessages[first.section];
                if(first.row<rows.count){
                    NGMessage *anchor=rows[first.row];
                    anchorID=[anchor.identifier copy];
                    anchorDelta=table.contentOffset.y-CGRectGetMinY([table rectForRowAtIndexPath:first]);
                }
            }
        }
        weakSelf.messages = messages;'''),
    ('        [weakSelf scrollToBottomAnimated:NO];\n        weakSelf.hasScrolledToBottom = YES;',
     '''        if(stick) [weakSelf scrollToBottomAnimated:NO];
        else if(anchorID){
            [table layoutIfNeeded];
            NSIndexPath *path=[weakSelf zflIndexPathForIdentifier:anchorID];
            if(path){
                CGFloat minY=-table.contentInset.top;
                CGFloat maxY=MAX(minY,table.contentSize.height-CGRectGetHeight(table.bounds)+table.contentInset.bottom);
                CGFloat y=CGRectGetMinY([table rectForRowAtIndexPath:path])+anchorDelta;
                [table setContentOffset:CGPointMake(table.contentOffset.x,MAX(minY,MIN(maxY,y))) animated:NO];
                if(prepend)ZFLArchiveDemoAnchor(weakSelf.backend,YES,
                    table.contentOffset.y-CGRectGetMinY([table rectForRowAtIndexPath:path])-anchorDelta);
            }else if(prepend)ZFLArchiveDemoAnchor(weakSelf.backend,NO,0);
        }else if(prepend)ZFLArchiveDemoAnchor(weakSelf.backend,NO,0);
        weakSelf.hasScrolledToBottom = YES;'''),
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
    ('- (void)chatInputBar:(NGChatInputBar *)inputBar didSendText:(NSString *)text;',
     '- (void)chatInputBar:(NGChatInputBar *)inputBar didSendText:(NSString *)text;\n@optional\n- (void)chatInputBarDidTapVoice:(NGChatInputBar *)inputBar;\n- (void)chatInputBarDidTapStickers:(NGChatInputBar *)inputBar;\n- (void)chatInputBar:(NGChatInputBar *)inputBar didChangeText:(NSString *)text;'),
    ('@property (nonatomic, weak) id<NGChatInputBarDelegate> delegate;',
     '@property (nonatomic, weak) id<NGChatInputBarDelegate> delegate;\n- (void)restoreDraftIfEmpty:(NSString *)text;\n- (void)setDraftTextIfEmpty:(NSString *)text;\n- (void)setVoiceRecording:(BOOL)recording;'),
])
patch("UI/Chat/NGChatInputBar.m", [
    ('@property (nonatomic, strong) UIButton *sendButton;',
     '@property (nonatomic, strong) UIButton *sendButton;\n@property (nonatomic, strong) UIButton *voiceButton;\n@property (nonatomic, strong) UIButton *stickerButton;'),
    ('        _textField.delegate = self;',
     '        _textField.delegate = self;\n        [_textField addTarget:self action:@selector(textFieldChanged) forControlEvents:UIControlEventEditingChanged];'),
    ('        [self addSubview:_sendButton];', '''        [self addSubview:_sendButton];

        _stickerButton = [UIButton buttonWithType:UIButtonTypeSystem];
        [_stickerButton setTitle:@"Stkr" forState:UIControlStateNormal];
        [_stickerButton addTarget:self action:@selector(stickerButtonPressed) forControlEvents:UIControlEventTouchUpInside];
        [self addSubview:_stickerButton];

        _voiceButton = [UIButton buttonWithType:UIButtonTypeSystem];
        [_voiceButton setTitle:@"Mic" forState:UIControlStateNormal];
        [_voiceButton addTarget:self action:@selector(voiceButtonPressed) forControlEvents:UIControlEventTouchUpInside];
        [self addSubview:_voiceButton];'''),
    ('    self.sendButton.frame = CGRectMake(width - buttonWidth - 10.0, floor((height - 34.0) * 0.5), buttonWidth, 34.0);\n    self.textField.frame = CGRectMake(10.0, floor((height - fieldHeight) * 0.5), width - buttonWidth - 30.0, fieldHeight);',
     '''    self.stickerButton.frame = CGRectMake(6.0, floor((height - 34.0) * 0.5), 36.0, 34.0);
    self.voiceButton.frame = CGRectMake(44.0, floor((height - 34.0) * 0.5), 36.0, 34.0);
    self.sendButton.frame = CGRectMake(width - buttonWidth - 10.0, floor((height - 34.0) * 0.5), buttonWidth, 34.0);
    self.textField.frame = CGRectMake(84.0, floor((height - fieldHeight) * 0.5), MAX(40.0, width - buttonWidth - 100.0), fieldHeight);'''),
    ('- (void)sendButtonPressed {', '''- (void)restoreDraftIfEmpty:(NSString *)text {
    if(self.textField.text.length==0) self.textField.text=text;
}
- (void)setDraftTextIfEmpty:(NSString *)text { [self restoreDraftIfEmpty:text]; }
- (void)setVoiceRecording:(BOOL)recording { [self.voiceButton setTitle:recording?@"Stop":@"Mic" forState:UIControlStateNormal]; }
- (void)voiceButtonPressed { if([self.delegate respondsToSelector:@selector(chatInputBarDidTapVoice:)])[self.delegate chatInputBarDidTapVoice:self]; }
- (void)stickerButtonPressed { if([self.delegate respondsToSelector:@selector(chatInputBarDidTapStickers:)])[self.delegate chatInputBarDidTapStickers:self]; }
- (void)textFieldChanged { if([self.delegate respondsToSelector:@selector(chatInputBar:didChangeText:)])[self.delegate chatInputBar:self didChangeText:self.textField.text?:@""]; }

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
    ('@interface NGSettingsViewController ()', 'extern void ZFLPersonalOpenControls(id,UIViewController *);\nextern NSString *ZFLBackendModeSummary(id);\n\n@interface NGSettingsViewController ()'),
    ('    self.tableView.dataSource = self;\n    self.tableView.delegate = self;', '''    self.tableView.dataSource = self;
    self.tableView.delegate = self;
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflReloadSettings:) name:@"ZFLAppearanceDidChangeNotification" object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflReloadSettings:) name:@"ZFLLiveStatusChanged" object:nil];'''),
    ('    NSString *bundleVersion = [[NSBundle mainBundle] objectForInfoDictionaryKey:@"CFBundleShortVersionString"];\n    NSString *version = bundleVersion != nil ? [bundleVersion copy] : @"0.1.0";',
     '''    NSString *shortVer = [[NSBundle mainBundle] objectForInfoDictionaryKey:@"CFBundleShortVersionString"];
    NSString *buildVer = [[NSBundle mainBundle] objectForInfoDictionaryKey:@"CFBundleVersion"];
    NSString *verBase = shortVer.length ? shortVer : @"2.0";
    NSString *version = buildVer.length ? [NSString stringWithFormat:@"%@ (%@)", verBase, buildVer] : verBase;'''),
    ('@"Mock account"', '@"Manage in Account tab"'),
    ('@"+000 000 0000"', '@"Not displayed"'),
    ('@{@"title": @"Session", @"value": @"Manage in Account tab"},',
     '@{@"title": @"Session", @"value": @"Manage in Account tab"},\n                @{@"title": @"Privacy, Account & Calls", @"value": @"", @"action": @"zfl-controls"},'),
    ('@{@"title": @"Theme", @"value": @"Classic Light"},',
     '@{@"title": @"Theme", @"value": [NGTheme currentThemeName], @"action": @"pick-theme"},'),
    ('@{@"title": @"Density", @"value": @"Compact"}',
     '@{@"title": @"Density", @"value": [NGTheme currentDensityName], @"action": @"pick-density"}'),
    ('@{@"title": @"Backend", @"value": @"MockBackend"}',
     '@{@"title": @"Backend", @"value": ZFLBackendModeSummary(self.serviceContainer.backend)}'),
    ('    cell.selectionStyle = row[@"action"] != nil ? UITableViewCellSelectionStyleDefault : UITableViewCellSelectionStyleNone;',
     '''    BOOL interactive = (row[@"action"] != nil);
    cell.backgroundColor = [NGTheme surfaceColor];
    cell.selectionStyle = interactive ? UITableViewCellSelectionStyleDefault : UITableViewCellSelectionStyleNone;
    cell.accessoryType = interactive ? UITableViewCellAccessoryDisclosureIndicator : UITableViewCellAccessoryNone;'''),
    ('    if (![row[@"action"] isEqualToString:@"clear-cache"]) {\n        return;\n    }',
     '''    NSString *action = row[@"action"];
    if ([action isEqualToString:@"zfl-controls"]) {
        ZFLPersonalOpenControls(self.serviceContainer.backend, self);
        return;
    }
    if ([action isEqualToString:@"pick-theme"]) {
        UIAlertController *sheet = [UIAlertController alertControllerWithTitle:@"Appearance Theme"
                                                                       message:nil
                                                                preferredStyle:UIAlertControllerStyleActionSheet];
        for (NSString *themeName in [NGTheme availableThemeNames]) {
            NSString *title = [themeName isEqualToString:[NGTheme currentThemeName]] ? [themeName stringByAppendingString:@" (Selected)"] : themeName;
            [sheet addAction:[UIAlertAction actionWithTitle:title style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
                [NGTheme setCurrentThemeName:themeName];
                [self zflReloadSettings:nil];
            }]];
        }
        [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
        if (sheet.popoverPresentationController) {
            sheet.popoverPresentationController.sourceView = tableView;
            sheet.popoverPresentationController.sourceRect = [tableView rectForRowAtIndexPath:indexPath];
        }
        [self presentViewController:sheet animated:YES completion:nil];
        return;
    }
    if ([action isEqualToString:@"pick-density"]) {
        UIAlertController *sheet = [UIAlertController alertControllerWithTitle:@"Chat List Density"
                                                                       message:nil
                                                                preferredStyle:UIAlertControllerStyleActionSheet];
        for (NSString *density in @[@"Compact", @"Comfortable"]) {
            NSString *title = [density isEqualToString:[NGTheme currentDensityName]] ? [density stringByAppendingString:@" (Selected)"] : density;
            [sheet addAction:[UIAlertAction actionWithTitle:title style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
                [NGTheme setCurrentDensityName:density];
                [self zflReloadSettings:nil];
            }]];
        }
        [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
        if (sheet.popoverPresentationController) {
            sheet.popoverPresentationController.sourceView = tableView;
            sheet.popoverPresentationController.sourceRect = [tableView rectForRowAtIndexPath:indexPath];
        }
        [self presentViewController:sheet animated:YES completion:nil];
        return;
    }
    if (![action isEqualToString:@"clear-cache"]) {
        return;
    }'''),
    ('    [self presentViewController:alertController animated:YES completion:nil];\n}\n\n@end\n', '''    [self presentViewController:alertController animated:YES completion:nil];
}

- (void)zflReloadSettings:(NSNotification *)note {
    self.view.backgroundColor = [NGTheme backgroundColor];
    self.tableView.backgroundColor = [NGTheme backgroundColor];
    self.tableView.separatorColor = [NGTheme separatorColor];
    self.sections = [self buildSections];
    [self.tableView reloadData];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

@end
'''),
])
patch("UI/Common/NGTheme.h", [
    ('+ (void)applyGlobalAppearance;', '''+ (void)applyGlobalAppearance;
+ (NSString *)currentThemeName;
+ (void)setCurrentThemeName:(NSString *)themeName;
+ (NSArray<NSString *> *)availableThemeNames;
+ (NSString *)currentDensityName;
+ (void)setCurrentDensityName:(NSString *)densityName;
+ (CGFloat)dialogRowHeight;'''),
])
patch("UI/Common/NGTheme.m", [
    ('@implementation NGTheme', '''static NSString * const ZFLThemeDefaultsKey = @"ZFLThemeMode";
static NSString * const ZFLDensityDefaultsKey = @"ZFLDensityMode";

@implementation NGTheme

+ (NSArray<NSString *> *)availableThemeNames {
    return @[@"Classic Light", @"Warm Sand", @"Midnight Dark"];
}

+ (NSString *)currentThemeName {
    NSString *v = [[NSUserDefaults standardUserDefaults] stringForKey:ZFLThemeDefaultsKey];
    if (v && [[self availableThemeNames] containsObject:v]) return v;
    return @"Classic Light";
}

+ (void)setCurrentThemeName:(NSString *)themeName {
    if (![[self availableThemeNames] containsObject:themeName]) return;
    [[NSUserDefaults standardUserDefaults] setObject:themeName forKey:ZFLThemeDefaultsKey];
    [[NSUserDefaults standardUserDefaults] synchronize];
    [self applyGlobalAppearance];
    [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLAppearanceDidChangeNotification" object:nil];
}

+ (NSString *)currentDensityName {
    NSString *v = [[NSUserDefaults standardUserDefaults] stringForKey:ZFLDensityDefaultsKey];
    if ([v isEqualToString:@"Comfortable"] || [v isEqualToString:@"Compact"]) return v;
    return @"Compact";
}

+ (void)setCurrentDensityName:(NSString *)densityName {
    if (![densityName isEqualToString:@"Compact"] && ![densityName isEqualToString:@"Comfortable"]) return;
    [[NSUserDefaults standardUserDefaults] setObject:densityName forKey:ZFLDensityDefaultsKey];
    [[NSUserDefaults standardUserDefaults] synchronize];
    [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLAppearanceDidChangeNotification" object:nil];
}

+ (CGFloat)dialogRowHeight {
    return [[self currentDensityName] isEqualToString:@"Comfortable"] ? 80.0 : 64.0;
}

+ (BOOL)zflIsDark { return [[self currentThemeName] isEqualToString:@"Midnight Dark"]; }
+ (BOOL)zflIsSand { return [[self currentThemeName] isEqualToString:@"Warm Sand"]; }'''),
    ('+ (UIColor *)backgroundColor {\n    return [self colorWithHex:@"F2F5F7"];\n}',
     '+ (UIColor *)backgroundColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"0F1419"];\n    if ([self zflIsSand]) return [self colorWithHex:@"EFEAE2"];\n    return [self colorWithHex:@"F2F5F7"];\n}'),
    ('+ (UIColor *)surfaceColor {\n    return [UIColor whiteColor];\n}',
     '+ (UIColor *)surfaceColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"18222D"];\n    return [UIColor whiteColor];\n}'),
    ('+ (UIColor *)separatorColor {\n    return [self colorWithHex:@"E1E6EA"];\n}',
     '+ (UIColor *)separatorColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"2A3642"];\n    return [self colorWithHex:@"E1E6EA"];\n}'),
    ('+ (UIColor *)accentColor {\n    return [self colorWithHex:@"2795F0"];\n}',
     '+ (UIColor *)accentColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"2AABEE"];\n    return [self colorWithHex:@"128C7E"];\n}'),
    ('+ (UIColor *)primaryTextColor {\n    return [self colorWithHex:@"17212B"];\n}',
     '+ (UIColor *)primaryTextColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"EAECEF"];\n    return [self colorWithHex:@"17212B"];\n}'),
    ('+ (UIColor *)secondaryTextColor {\n    return [self colorWithHex:@"7F8A96"];\n}',
     '+ (UIColor *)secondaryTextColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"8B98A5"];\n    return [self colorWithHex:@"6D7885"];\n}'),
    ('+ (UIColor *)unreadBadgeColor {\n    return [self colorWithHex:@"49A8F6"];\n}',
     '+ (UIColor *)unreadBadgeColor {\n    return [self accentColor];\n}'),
    ('+ (UIColor *)incomingBubbleColor {\n    return [UIColor whiteColor];\n}',
     '+ (UIColor *)incomingBubbleColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"1E2B38"];\n    return [UIColor whiteColor];\n}'),
    ('+ (UIColor *)outgoingBubbleColor {\n    return [self colorWithHex:@"DDEFFF"];\n}',
     '+ (UIColor *)outgoingBubbleColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"1A4E47"];\n    return [self colorWithHex:@"DCF8C6"];\n}'),
    ('+ (UIColor *)bubbleBorderColor {\n    return [self colorWithHex:@"D9E1E7"];\n}',
     '+ (UIColor *)bubbleBorderColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"2A3B4C"];\n    return [self colorWithHex:@"D9E1E7"];\n}'),
    ('+ (UIColor *)inputFieldBackgroundColor {\n    return [self colorWithHex:@"EEF2F5"];\n}',
     '+ (UIColor *)inputFieldBackgroundColor {\n    if ([self zflIsDark]) return [self colorWithHex:@"202C39"];\n    return [self colorWithHex:@"EEF2F5"];\n}'),
])
patch("UI/Common/NGChatPlaceholderViewController.m", [
    ('    self.subtitleLabel.text = @"Ninegram keeps the first release simple and fast.";',
     '    self.subtitleLabel.text = @"Select a conversation on the left or open Account to link this iPad.";\n    self.subtitleLabel.numberOfLines = 0;\n    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflAppearanceChanged:) name:@"ZFLAppearanceDidChangeNotification" object:nil];'),
    ('    self.subtitleLabel.frame = CGRectMake(originX, CGRectGetMaxY(self.titleLabel.frame) + 10.0, width, 20.0);',
     '    self.subtitleLabel.frame = CGRectMake(originX, CGRectGetMaxY(self.titleLabel.frame) + 10.0, width, 44.0);'),
    ('    self.subtitleLabel.frame = CGRectMake(originX, CGRectGetMaxY(self.titleLabel.frame) + 10.0, width, 44.0);\n}\n\n@end\n', '''    self.subtitleLabel.frame = CGRectMake(originX, CGRectGetMaxY(self.titleLabel.frame) + 10.0, width, 44.0);
}

- (void)zflAppearanceChanged:(NSNotification *)note {
    self.view.backgroundColor = [NGTheme backgroundColor];
    self.titleLabel.textColor = [NGTheme primaryTextColor];
    self.subtitleLabel.textColor = [NGTheme secondaryTextColor];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

@end
'''),
])
patch("Core/Utilities/NGDateFormatting.m", [
    ('+ (NSString *)dialogListTimestampStringForDate:(NSDate *)date {',
     '+ (NSString *)dialogListTimestampStringForDate:(NSDate *)date {\n    if (!date || [date timeIntervalSince1970] <= 0.0) {\n        return @"";\n    }'),
    ('+ (NSString *)chatSectionTitleForDate:(NSDate *)date {',
     '+ (NSString *)chatSectionTitleForDate:(NSDate *)date {\n    if (!date || [date timeIntervalSince1970] <= 0.0) {\n        return @"";\n    }'),
])
patch("UI/Chats/NGDialogCell.m", [
    ('- (void)configureWithDialog:(NGDialog *)dialog avatarProvider:(id<NGAvatarProviding>)avatarProvider {',
     '''- (void)configureWithDialog:(NGDialog *)dialog avatarProvider:(id<NGAvatarProviding>)avatarProvider {
    self.backgroundColor = [NGTheme surfaceColor];
    self.contentView.backgroundColor = [NGTheme surfaceColor];
    self.titleLabel.textColor = [NGTheme primaryTextColor];
    self.previewLabel.textColor = [NGTheme secondaryTextColor];
    self.timestampLabel.textColor = [NGTheme secondaryTextColor];'''),
    ('    self.avatarView.frame = CGRectMake(leftPadding, 10.0, avatarSize, avatarSize);',
     '    CGFloat rowHeight = CGRectGetHeight(self.contentView.bounds);\n    CGFloat topY = MAX(6.0, floor((rowHeight - avatarSize) * 0.5));\n    self.avatarView.frame = CGRectMake(leftPadding, topY, avatarSize, avatarSize);'),
    ('    self.timestampLabel.frame = CGRectMake(contentWidth - rightPadding - timestampWidth, 12.0, timestampWidth, 15.0);',
     '    self.timestampLabel.frame = CGRectMake(contentWidth - rightPadding - timestampWidth, topY + 2.0, timestampWidth, 15.0);'),
    ('        self.badgeView.frame = CGRectMake(contentWidth - rightPadding - badgeWidth, 39.0, badgeWidth, badgeHeight);',
     '        self.badgeView.frame = CGRectMake(contentWidth - rightPadding - badgeWidth, topY + 29.0, badgeWidth, badgeHeight);'),
    ('    self.titleLabel.frame = CGRectMake(textOriginX, 12.0, MAX(20.0, titleWidth), 19.0);\n    self.previewLabel.frame = CGRectMake(textOriginX, 37.0, MAX(20.0, previewWidth), 18.0);',
     '    self.titleLabel.frame = CGRectMake(textOriginX, topY + 2.0, MAX(20.0, titleWidth), 19.0);\n    self.previewLabel.frame = CGRectMake(textOriginX, topY + 27.0, MAX(20.0, previewWidth), 18.0);'),
])
