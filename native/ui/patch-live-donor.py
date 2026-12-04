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
    if(self.inputBar.hidden) self.navigationItem.prompt=@"Connect to send";'''),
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
        self.navigationItem.rightBarButtonItems=@[self.navigationItem.rightBarButtonItem,[[UIBarButtonItem alloc]initWithTitle:@"Attach" style:UIBarButtonItemStylePlain target:self action:@selector(zflAttach)]];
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
        [self.backend fetchDialogWithIdentifier:self.dialog.identifier completion:^(NGDialog *dialog) {
            if(dialog&&[dialog.identifier isEqual:self.dialog.identifier])self.title=dialog.title;
        }];
        BOOL hidden=!ZFLPersonalCanSend(self.backend,self.dialog.identifier);
        if(self.inputBar.hidden!=hidden){self.inputBar.hidden=hidden;[self.view setNeedsLayout];}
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
    if(self.navigationItem.rightBarButtonItems.count>1)self.navigationItem.rightBarButtonItems[1].enabled=ZFLPersonalCanAttach(self.backend,self.dialog.identifier);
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
