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
patch("Core/Utilities/NGMessageLayoutCache.h", [
    ('#import <Foundation/Foundation.h>', '#import <Foundation/Foundation.h>\n#import <CoreGraphics/CoreGraphics.h>'),
])
patch("App/NGAppCoordinator.m", [
    ('@interface NGAppCoordinator ()', '''#import "../ZFLKit/ZFLSplitViewController.h"
#import "../ZFLKit/ZFLDesignTokens.h"
extern ZFLSplitViewController *ZFLInstallProductShell(UIWindow *, UIViewController *, UIViewController *);
extern void ZFLAttachAppLock(UIWindow *);

@interface NGAppCoordinator ()'''),
    ('@property (nonatomic, strong) UINavigationController *splitDetailNavigationController;',
     '@property (nonatomic, strong) UINavigationController *splitDetailNavigationController;\n@property (nonatomic, strong) ZFLSplitViewController *zflSplitViewController;'),
    ('''    NGSettingsViewController *settingsViewController = [[NGSettingsViewController alloc] initWithServiceContainer:self.services];
    UINavigationController *settingsNavigationController = [[UINavigationController alloc] initWithRootViewController:settingsViewController];
    settingsNavigationController.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"Settings" image:nil tag:1];

    self.tabBarController = [[UITabBarController alloc] init];
    self.tabBarController.view.backgroundColor = [NGTheme backgroundColor];

    if (UI_USER_INTERFACE_IDIOM() == UIUserInterfaceIdiomPad) {
        UINavigationController *masterNavigationController = [[UINavigationController alloc] initWithRootViewController:chatsViewController];
        UIViewController *placeholderViewController = [[NGChatPlaceholderViewController alloc] init];
        self.splitDetailNavigationController = [[UINavigationController alloc] initWithRootViewController:placeholderViewController];

        UISplitViewController *splitViewController = [[UISplitViewController alloc] init];
        splitViewController.viewControllers = @[masterNavigationController, self.splitDetailNavigationController];
        splitViewController.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"Chats" image:nil tag:0];

        if ([splitViewController respondsToSelector:@selector(setPreferredDisplayMode:)]) {
            splitViewController.preferredDisplayMode = UISplitViewControllerDisplayModeAllVisible;
        }

        self.tabBarController.viewControllers = @[splitViewController, settingsNavigationController];
    } else {
        self.phoneChatsNavigationController = [[UINavigationController alloc] initWithRootViewController:chatsViewController];
        self.phoneChatsNavigationController.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"Chats" image:nil tag:0];
        self.tabBarController.viewControllers = @[self.phoneChatsNavigationController, settingsNavigationController];
    }

    self.window.rootViewController = self.tabBarController;''', '''    (void)[NGSettingsViewController class];
    UINavigationController *masterNavigationController = [[UINavigationController alloc] initWithRootViewController:chatsViewController];
    UIViewController *placeholderViewController = [[NGChatPlaceholderViewController alloc] init];
    self.splitDetailNavigationController = [[UINavigationController alloc] initWithRootViewController:placeholderViewController];
    self.phoneChatsNavigationController = masterNavigationController;
    self.zflSplitViewController = ZFLInstallProductShell(self.window, masterNavigationController, self.splitDetailNavigationController);
    [[ZFLThemeManager sharedManager] propagateThemeToWindow:self.window];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflAppearanceChanged:) name:@"ZFLAppearanceDidChangeNotification" object:nil];
    UIWindow *appWindow = self.window;
    dispatch_async(dispatch_get_main_queue(), ^{ ZFLAttachAppLock(appWindow); });'''),
    ('''    if (UI_USER_INTERFACE_IDIOM() == UIUserInterfaceIdiomPad) {
        [self.splitDetailNavigationController setViewControllers:@[chatViewController] animated:NO];
    } else {
        [self.phoneChatsNavigationController pushViewController:chatViewController animated:YES];
    }
}

@end''', '''    [self.splitDetailNavigationController setViewControllers:@[chatViewController] animated:NO];
    if (self.zflSplitViewController.navigationRail.selectedDestination != ZFLRailDestinationChats) {
        [self.zflSplitViewController selectDestination:ZFLRailDestinationChats];
    }
    [self.zflSplitViewController showDetailViewController:self.splitDetailNavigationController sender:self];
}

- (void)zflAppearanceChanged:(NSNotification *)note {
    [NGTheme applyGlobalAppearance];
    [[ZFLThemeManager sharedManager] propagateThemeToWindow:self.window];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

@end'''),
])
patch("UI/Chats/NGChatsViewController.m", [
    ('static NSString * const NGDialogCellIdentifier = @"NGDialogCell";', '''extern BOOL ZFLPersonalIsBackend(id);
extern void ZFLPersonalChatsMenu(id,UIViewController *);
extern void ZFLPersonalOpenSearch(id,UIViewController *,NSString *);
extern void ZFLPersonalOpenAccountSwitcher(id,UIBarButtonItem *,UIViewController *);
extern NSArray *ZFLPersonalFilterDialogs(id,NSArray *);
extern UIView *ZFLPersonalFilterBar(id);

static NSString * const NGDialogCellIdentifier = @"NGDialogCell";'''),
    ('@property (nonatomic, copy) NSArray *dialogs;', '''@property (nonatomic, copy) NSArray *dialogs;
@property (nonatomic, strong) UIView *zflFilterBar;'''),
    ('    self.view.backgroundColor = [NGTheme backgroundColor];', '    self.view.backgroundColor = [NGTheme surfaceColor];'),
    ('    self.tableView.rowHeight = 72.0;', '    self.tableView.rowHeight = [NGTheme dialogRowHeight];\n    self.tableView.tableFooterView = [[UIView alloc] initWithFrame:CGRectZero];'),
    ('    [self.view addSubview:self.tableView];', '''    [self.view addSubview:self.tableView];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(liveChanged:)
        name:@"ZFLLiveMessagesChanged" object:self.backend];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflAppearanceChanged:)
        name:@"ZFLAppearanceDidChangeNotification" object:nil];
    if(ZFLPersonalIsBackend(self.backend)){
        self.zflFilterBar = ZFLPersonalFilterBar(self.backend);
        if (self.zflFilterBar) {
            self.zflFilterBar.frame = CGRectMake(0.0, 0.0, CGRectGetWidth(self.view.bounds), 44.0);
            [self.view addSubview:self.zflFilterBar];
        }
        UIBarButtonItem *menuBtn=[[UIBarButtonItem alloc]initWithTitle:@"Menu"
            style:UIBarButtonItemStylePlain target:self action:@selector(zflChatsMenu)];
        UIBarButtonItem *acctBtn=[[UIBarButtonItem alloc]initWithTitle:@"Accounts"
            style:UIBarButtonItemStylePlain target:self action:@selector(zflOpenAccounts:)];
        self.navigationItem.rightBarButtonItems=@[menuBtn, acctBtn];
        self.navigationItem.leftBarButtonItem=[[UIBarButtonItem alloc]initWithBarButtonSystemItem:UIBarButtonSystemItemSearch target:self action:@selector(zflOpenSearch)];
    }'''),
    ('    self.tableView.frame = self.view.bounds;', '''    if (self.zflFilterBar) {
        self.zflFilterBar.frame = CGRectMake(0.0, 0.0, CGRectGetWidth(self.view.bounds), 44.0);
        self.tableView.frame = CGRectMake(0.0, 44.0, CGRectGetWidth(self.view.bounds), MAX(0.0, CGRectGetHeight(self.view.bounds) - 44.0));
    } else {
        self.tableView.frame = self.view.bounds;
    }'''),
    ('        weakSelf.dialogs = dialogs;', '        weakSelf.dialogs = ZFLPersonalFilterDialogs(weakSelf.backend, dialogs);'),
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
- (void)zflOpenAccounts:(UIBarButtonItem *)sender { ZFLPersonalOpenAccountSwitcher(self.backend,sender,self); }
- (void)zflOpenSearch { ZFLPersonalOpenSearch(self.backend,self,nil); }

- (void)reloadDialogs {'''),
])
patch("UI/Chat/NGChatViewController.h", [
    ('@interface NGChatViewController : UIViewController', '''@interface NGChatViewController : UIViewController
@property (nonatomic, strong, readonly) NGDialog *zflCurrentDialog;'''),
])
patch("UI/Chat/NGChatViewController.m", [
    ('@implementation NGChatViewController', '''@implementation NGChatViewController

- (NGDialog *)zflCurrentDialog { return self.dialog; }'''),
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
extern UIView *ZFLPersonalPinBanner(id,NSString *);
extern UIView *ZFLPersonalStagingStrip(id);
extern void ZFLPersonalOpenInfo(id,NSString *,UIViewController *);
extern void ZFLPersonalCreatePoll(id,NSString *,UIViewController *);
extern void ZFLPersonalStartCall(id,NSString *,BOOL,UIViewController *);
extern void ZFLPersonalCopyTranscript(id,NSString *);
extern NSString *ZFLPersonalRestoreDraft(id,NSString *);

static NSString * const NGMessageCellIdentifier'''),
    ('    [self.view addSubview:self.inputBar];', '''    [self.view addSubview:self.inputBar];
    self.inputBar.hidden=ZFLPersonalIsBackend(self.backend)?!ZFLPersonalCanSend(self.backend,self.dialog.identifier):![self.dialog.identifier isEqualToString:@"self"];
    if(self.inputBar.hidden) self.navigationItem.prompt=@"Connect to send";
    UILongPressGestureRecognizer *lp=[[UILongPressGestureRecognizer alloc]initWithTarget:self action:@selector(zflLongPress:)];
    [self.tableView addGestureRecognizer:lp];
    if(ZFLPersonalIsBackend(self.backend)){
        self.zflPinBanner=ZFLPersonalPinBanner(self.backend,self.dialog.identifier);
        if(self.zflPinBanner)[self.view addSubview:self.zflPinBanner];
        self.zflStagingStrip=ZFLPersonalStagingStrip(self.backend);
        if(self.zflStagingStrip)[self.view addSubview:self.zflStagingStrip];
        __weak typeof(self) weakChat=self;
        ZFLPersonalLoadDraft(self.backend,self.dialog.identifier,^(NSString *draft){
            if(weakChat&&draft.length)[weakChat.inputBar setDraftTextIfEmpty:draft];
        });
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflInsertEmojiNote:) name:@"ZFLInsertComposerEmoji" object:nil];
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflJumpToMessageNote:) name:@"ZFLJumpToMessageNotification" object:nil];
    }'''),
    ('    [super viewDidAppear:animated];', '''    [super viewDidAppear:animated];
    ZFLPersonalNotificationVisible(self.backend,self.dialog.identifier,YES);'''),
    ('    CGFloat inputHeight = 52.0;', '    CGFloat inputHeight = self.inputBar.hidden?0.0:52.0;'),
    ('    self.inputBar.frame = CGRectMake(0.0, inputOriginY, CGRectGetWidth(bounds), inputHeight);\n    self.tableView.frame = CGRectMake(0.0, 0.0, CGRectGetWidth(bounds), inputOriginY);', '''    CGFloat topY = 0.0;
    if (self.zflPinBanner && !self.zflPinBanner.hidden) {
        self.zflPinBanner.frame = CGRectMake(0.0, 0.0, CGRectGetWidth(bounds), 46.0);
        topY = 46.0;
    }
    CGFloat bottomEdge = inputOriginY;
    if (self.zflStagingStrip && !self.zflStagingStrip.hidden && !self.inputBar.hidden) {
        CGFloat stripH = 76.0;
        bottomEdge = MAX(topY, inputOriginY - stripH);
        self.zflStagingStrip.frame = CGRectMake(0.0, bottomEdge, CGRectGetWidth(bounds), stripH);
    }
    self.inputBar.frame = CGRectMake(0.0, inputOriginY, CGRectGetWidth(bounds), inputHeight);
    self.tableView.frame = CGRectMake(0.0, topY, CGRectGetWidth(bounds), MAX(0.0, bottomEdge - topY));'''),

    ('    self.tableView.backgroundColor = [UIColor clearColor];',
     '    self.tableView.backgroundColor = [NGTheme backgroundColor];'),
    ('    [self reloadMessages];\n}', '''    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(liveChanged:)
        name:@"ZFLLiveMessagesChanged" object:self.backend];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflAppearanceChanged:)
        name:@"ZFLAppearanceDidChangeNotification" object:nil];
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
            [[UIBarButtonItem alloc]initWithTitle:@"Attach" style:UIBarButtonItemStylePlain target:self action:@selector(zflAttach)],
            [[UIBarButtonItem alloc]initWithTitle:@"Info" style:UIBarButtonItemStylePlain target:self action:@selector(zflOpenInfo)]];
        ZFLPersonalHistoryOpen(self.backend,self.dialog.identifier);
        [self zflRefreshHistoryButton];
    }
}
- (void)zflAppearanceChanged:(NSNotification *)note {
    self.view.backgroundColor = [NGTheme backgroundColor];
    self.tableView.backgroundColor = [NGTheme backgroundColor];
    self.tableView.separatorColor = [NGTheme separatorColor];
    [self.layoutCache removeAllHeights];
    [self.tableView reloadData];
}'''),
    ('@property (nonatomic, assign) BOOL hasScrolledToBottom;', '''@property (nonatomic, assign) BOOL hasScrolledToBottom;
@property (nonatomic, assign) NSUInteger reloadGeneration;
@property (nonatomic, strong) UIView *zflPinBanner;
@property (nonatomic, strong) UIView *zflStagingStrip;'''),
    ('- (CGFloat)tableView:(UITableView *)tableView heightForRowAtIndexPath:(NSIndexPath *)indexPath {', '''- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:NO];
    if(indexPath.section>=self.sectionedMessages.count)return;
    NSArray *rows=self.sectionedMessages[indexPath.section];
    if(indexPath.row>=rows.count)return;
    ZFLPersonalOpenMedia(self.backend,rows[indexPath.row],self);
}
- (CGFloat)tableView:(UITableView *)tableView heightForRowAtIndexPath:(NSIndexPath *)indexPath {'''),
    ('- (void)reloadMessages {', '''- (void)zflInsertEmojiNote:(NSNotification *)note {
    NSString *dlg=[note.userInfo[@"dialog"] isKindOfClass:[NSString class]]?note.userInfo[@"dialog"]:@"";
    NSString *em=[note.userInfo[@"emoji"] isKindOfClass:[NSString class]]?note.userInfo[@"emoji"]:@"";
    if(em.length&&(!dlg.length||[dlg isEqual:self.dialog.identifier])){
        [self.inputBar appendComposerText:em];
    }
}
- (void)zflJumpToMessageNote:(NSNotification *)note {
    NSString *mid=[note.userInfo[@"messageId"] isKindOfClass:[NSString class]]?note.userInfo[@"messageId"]:@"";
    NSString *dlg=[note.userInfo[@"dialog"] isKindOfClass:[NSString class]]?note.userInfo[@"dialog"]:@"";
    if(!mid.length||(dlg.length&&![dlg isEqual:self.dialog.identifier]))return;
    NSIndexPath *ip=[self zflIndexPathForIdentifier:mid];
    if(ip)[self.tableView scrollToRowAtIndexPath:ip atScrollPosition:UITableViewScrollPositionMiddle animated:YES];
}
- (void)liveChanged:(NSNotification *)note {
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
        if(self.inputBar.hidden!=hidden){self.inputBar.hidden=hidden;}
        self.zflPinBanner = ZFLPersonalPinBanner(self.backend, self.dialog.identifier);
        if(self.zflPinBanner && self.zflPinBanner.superview != self.view)[self.view addSubview:self.zflPinBanner];
        self.zflStagingStrip = ZFLPersonalStagingStrip(self.backend);
        if(self.zflStagingStrip && self.zflStagingStrip.superview != self.view)[self.view addSubview:self.zflStagingStrip];
        [self.view setNeedsLayout];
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
- (void)zflOpenInfo { ZFLPersonalOpenInfo(self.backend,self.dialog.identifier,self); }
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
- (void)chatInputBarDidTapAttach:(NGChatInputBar *)inputBar { [self zflAttach]; }
- (void)chatInputBarDidTapVoice:(NGChatInputBar *)inputBar { ZFLPersonalToggleVoice(self.backend,self.dialog.identifier,self); }
- (void)chatInputBarDidTapStickers:(NGChatInputBar *)inputBar { ZFLPersonalOpenStickers(self.backend,self.dialog.identifier,self); }
- (void)chatInputBarDidTapRestoreDraft:(NGChatInputBar *)inputBar {
    if(!ZFLPersonalIsBackend(self.backend))return;
    NSString *restored=ZFLPersonalRestoreDraft(self.backend,self.dialog.identifier);
    if(restored.length)[self.inputBar setDraftTextIfEmpty:restored];
}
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
        NSIndexPath *voPath=nil;
        NSString *voMessage=nil;
        if(UIAccessibilityIsVoiceOverRunning()&&table.window.isKeyWindow){
            id focused=UIAccessibilityFocusedElement(UIAccessibilityNotificationVoiceOverIdentifier);
            if([focused isKindOfClass:[NGMessageCell class]])voPath=[table indexPathForCell:focused];
            if(voPath&&voPath.section<weakSelf.sectionedMessages.count){
                NSArray *rows=weakSelf.sectionedMessages[voPath.section];
                if(voPath.row<rows.count)voMessage=[(NGMessage*)rows[voPath.row] identifier];
            }
        }
        BOOL stick=!weakSelf.hasScrolledToBottom ||
            (table.contentSize.height-CGRectGetMaxY(table.bounds)<80.0);
        BOOL prepend=ZFLArchiveDemoIsBackend(weakSelf.backend)&&weakSelf.messages.count&&messages.count>weakSelf.messages.count;
        if(ZFLPersonalIsBackend(weakSelf.backend)&&weakSelf.messages.count&&messages.count>weakSelf.messages.count){
            NGMessage *first=[messages firstObject],*oldFirst=[weakSelf.messages firstObject];
            if(![first.identifier isEqual:oldFirst.identifier]&&[first.date compare:oldFirst.date]!=NSOrderedDescending)prepend=YES;
        }
        if(prepend||voMessage)stick=NO;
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
        if(voMessage&&table.window.isKeyWindow&&!weakSelf.presentedViewController){
            [table layoutIfNeeded];
            NSIndexPath *path=[weakSelf zflIndexPathForIdentifier:voMessage];
            NGMessageCell *cell=(NGMessageCell*)[table cellForRowAtIndexPath:path?:voPath];
            if(!cell&&!path){
                NSIndexPath *nearest=[[table.indexPathsForVisibleRows sortedArrayUsingSelector:@selector(compare:)] firstObject];
                if(nearest)cell=(NGMessageCell*)[table cellForRowAtIndexPath:nearest];
            }
            if(cell)UIAccessibilityPostNotification(UIAccessibilityLayoutChangedNotification,cell);
        }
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
     '- (void)chatInputBar:(NGChatInputBar *)inputBar didSendText:(NSString *)text;\n@optional\n- (void)chatInputBarDidTapAttach:(NGChatInputBar *)inputBar;\n- (void)chatInputBarDidTapVoice:(NGChatInputBar *)inputBar;\n- (void)chatInputBarDidTapStickers:(NGChatInputBar *)inputBar;\n- (void)chatInputBarDidTapRestoreDraft:(NGChatInputBar *)inputBar;\n- (void)chatInputBar:(NGChatInputBar *)inputBar didChangeText:(NSString *)text;'),
    ('@property (nonatomic, weak) id<NGChatInputBarDelegate> delegate;',
     '@property (nonatomic, weak) id<NGChatInputBarDelegate> delegate;\n- (void)restoreDraftIfEmpty:(NSString *)text;\n- (void)setDraftTextIfEmpty:(NSString *)text;\n- (void)appendComposerText:(NSString *)addition;\n- (void)setVoiceRecording:(BOOL)recording;'),
])
patch("UI/Chat/NGChatInputBar.m", [
    ('@interface NGChatInputBar ()',
     '#import "../ZFLKit/ZFLRichComposerView.h"\n\n@interface NGChatInputBar () <ZFLRichComposerDelegate>'),
    ('@property (nonatomic, strong) UIButton *sendButton;',
     '@property (nonatomic, strong) UIButton *sendButton;\n@property (nonatomic, strong) UIButton *voiceButton;\n@property (nonatomic, strong) UIButton *stickerButton;\n@property (nonatomic, strong) ZFLRichComposerView *richComposer;'),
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
        [self addSubview:_voiceButton];

        _richComposer = [[ZFLRichComposerView alloc] initWithFrame:self.bounds];
        _richComposer.delegate = self;
        _richComposer.enterSendsMessage = YES;
        [self addSubview:_richComposer];
        _textField.hidden = YES;
        _sendButton.hidden = YES;
        _stickerButton.hidden = YES;
        _voiceButton.hidden = YES;'''),
    ('    self.sendButton.frame = CGRectMake(width - buttonWidth - 10.0, floor((height - 34.0) * 0.5), buttonWidth, 34.0);\n    self.textField.frame = CGRectMake(10.0, floor((height - fieldHeight) * 0.5), width - buttonWidth - 30.0, fieldHeight);',
     '''    self.stickerButton.frame = CGRectMake(6.0, floor((height - 34.0) * 0.5), 36.0, 34.0);
    self.voiceButton.frame = CGRectMake(44.0, floor((height - 34.0) * 0.5), 36.0, 34.0);
    self.sendButton.frame = CGRectMake(width - buttonWidth - 10.0, floor((height - 34.0) * 0.5), buttonWidth, 34.0);
    self.textField.frame = CGRectMake(84.0, floor((height - fieldHeight) * 0.5), MAX(40.0, width - buttonWidth - 100.0), fieldHeight);
    self.richComposer.frame = self.bounds;'''),
    ('- (void)sendButtonPressed {', '''- (void)restoreDraftIfEmpty:(NSString *)text {
    if(self.richComposer.text.length==0) self.richComposer.text=text?:@"";
    if(self.textField.text.length==0) self.textField.text=text?:@"";
}
- (void)setDraftTextIfEmpty:(NSString *)text { [self restoreDraftIfEmpty:text]; }
- (void)appendComposerText:(NSString *)addition {
    if(!addition.length)return;
    NSString *next=[(self.richComposer.text?:@"") stringByAppendingString:addition];
    self.richComposer.text=next;
    self.textField.text=next;
}
- (void)setVoiceRecording:(BOOL)recording { [self.voiceButton setTitle:recording?@"Stop":@"Mic" forState:UIControlStateNormal]; }
- (void)voiceButtonPressed { if([self.delegate respondsToSelector:@selector(chatInputBarDidTapVoice:)])[self.delegate chatInputBarDidTapVoice:self]; }
- (void)stickerButtonPressed { if([self.delegate respondsToSelector:@selector(chatInputBarDidTapStickers:)])[self.delegate chatInputBarDidTapStickers:self]; }
- (void)textFieldChanged { if([self.delegate respondsToSelector:@selector(chatInputBar:didChangeText:)])[self.delegate chatInputBar:self didChangeText:self.textField.text?:@""]; }
- (void)richComposer:(ZFLRichComposerView *)composer didSubmitText:(NSString *)text {
    self.textField.text=text?:@"";
    if([self.delegate respondsToSelector:@selector(chatInputBar:didSendText:)])[self.delegate chatInputBar:self didSendText:text?:@""];
    self.richComposer.text=@"";
    self.textField.text=@"";
}
- (void)richComposerDidTapAttach:(ZFLRichComposerView *)composer { if([self.delegate respondsToSelector:@selector(chatInputBarDidTapAttach:)])[self.delegate chatInputBarDidTapAttach:self]; }
- (void)richComposerDidTapStickerPicker:(ZFLRichComposerView *)composer { [self stickerButtonPressed]; }
- (void)richComposerDidTapVoiceButton:(ZFLRichComposerView *)composer { [self voiceButtonPressed]; }
- (void)richComposerDidDismissBanner:(ZFLRichComposerView *)composer { [composer setReplyBannerTitle:nil preview:nil isEdit:NO]; }
- (void)richComposerDidTapRestoreDraft:(ZFLRichComposerView *)composer {
    if([self.delegate respondsToSelector:@selector(chatInputBarDidTapRestoreDraft:)])[self.delegate chatInputBarDidTapRestoreDraft:self];
}
- (void)richComposer:(ZFLRichComposerView *)composer didChangeText:(NSString *)text {
    self.textField.text=text?:@"";
    if([self.delegate respondsToSelector:@selector(chatInputBar:didChangeText:)])[self.delegate chatInputBar:self didChangeText:text?:@""];
}

- (void)sendButtonPressed {'''),
])
patch("UI/Chat/NGMessageCell.m", [
    ('static CGFloat const NGBubbleHorizontalPadding', '''#import "../ZFLKit/ZFLMessageBubbleCell.h"
#import "../ZFLKit/ZFLIcons.h"
#import "../ZFLKit/ZFLDesignTokens.h"
extern NSString *ZFLDisplayText(NGMessage *);
extern UIImage *ZFLInlineImage(NGMessage *);
extern CGFloat ZFLInlineHeight(NGMessage *);
extern NSString *ZFLAccessibleMessageText(NGMessage *);
extern ZFLMessageBubbleViewModel *ZFLBubbleViewModelForMessage(NGMessage *);

static CGFloat const NGBubbleHorizontalPadding'''),
    ('@property (nonatomic, strong) UILabel *messageLabel;', '''@property (nonatomic, strong) UILabel *messageLabel;
@property (nonatomic, strong) UIImageView *inlineImageView;
@property (nonatomic, strong) UIImageView *zflTickView;
@property (nonatomic, strong) UILabel *zflTimestampLabel;'''),
    ('        [_bubbleView addSubview:_messageLabel];', '''        [_bubbleView addSubview:_messageLabel];
        _inlineImageView=[[UIImageView alloc]initWithFrame:CGRectZero];
        _inlineImageView.contentMode=UIViewContentModeScaleAspectFit;
        _inlineImageView.clipsToBounds=YES;
        [_bubbleView addSubview:_inlineImageView];
        _zflTickView=[[UIImageView alloc]initWithFrame:CGRectZero];
        _zflTickView.contentMode=UIViewContentModeScaleAspectFit;
        [_bubbleView addSubview:_zflTickView];
        _zflTimestampLabel=[[UILabel alloc]initWithFrame:CGRectZero];
        _zflTimestampLabel.font=[UIFont systemFontOfSize:10.0];
        _zflTimestampLabel.textAlignment=NSTextAlignmentRight;
        [_bubbleView addSubview:_zflTimestampLabel];'''),
    ('    return ceil(textBounds.size.height) + (NGBubbleVerticalPadding * 2.0) + (NGBubbleTopBottomSpacing * 2.0);',
     '''    CGFloat preview=ZFLInlineHeight(message);
    return ceil(textBounds.size.height) + (NGBubbleVerticalPadding * 2.0) +
        (NGBubbleTopBottomSpacing * 2.0) + (preview>0?preview+6.0:0) + 14.0;'''),
    ('    self.message = message;', '''    self.message = message;
    self.inlineImageView.image=ZFLInlineImage(message);
    self.inlineImageView.hidden=self.inlineImageView.image==nil;
    ZFLMessageBubbleViewModel *vm=ZFLBubbleViewModelForMessage(message);
    ZFLThemePalette *pal=[ZFLThemeManager sharedManager].currentPalette;
    self.messageLabel.textAlignment=vm.rtl?NSTextAlignmentRight:NSTextAlignmentLeft;
    self.messageLabel.textColor=pal.textColor;
    self.zflTimestampLabel.text=vm.timestampText?:@"";
    self.zflTimestampLabel.textColor=pal.secondaryColor;
    self.isAccessibilityElement=YES;
    self.accessibilityTraits=UIAccessibilityTraitStaticText;
    self.accessibilityLabel=message.isOutgoing?@"Sent message":@"Received message";
    self.accessibilityValue=ZFLAccessibleMessageText(message);
    self.accessibilityIdentifier=[@"message-" stringByAppendingString:message.identifier?:@""];
    self.zflTickView.image=vm.outgoing?[ZFLIcons receiptTickImageForState:vm.receiptState normalTint:pal.secondaryColor readTint:pal.readColor]:nil;
    self.zflTickView.hidden=(self.zflTickView.image==nil);'''),
    ('    CGFloat textWidth = ceil(textBounds.size.width);',
     '''    CGFloat preview=self.inlineImageView.image?ZFLInlineHeight(self.message):0;
    CGFloat previewWidth=preview>0?MIN(maxTextWidth,160.0):0;
    CGFloat textWidth = MAX(MAX(ceil(textBounds.size.width),previewWidth), 64.0);'''),
    ('    CGFloat bubbleHeight = textHeight + (NGBubbleVerticalPadding * 2.0);',
     '    CGFloat bubbleHeight = textHeight + (NGBubbleVerticalPadding * 2.0) + (preview>0?preview+6.0:0) + 14.0;'),
    ('    self.messageLabel.frame = CGRectIntegral(CGRectMake(NGBubbleHorizontalPadding,\n                                                        NGBubbleVerticalPadding,',
     '''    self.inlineImageView.frame=CGRectIntegral(CGRectMake(NGBubbleHorizontalPadding,
        NGBubbleVerticalPadding,previewWidth,preview));
    self.zflTimestampLabel.frame=CGRectIntegral(CGRectMake(NGBubbleHorizontalPadding,
        bubbleHeight-15.0,MAX(20.0,bubbleWidth-(NGBubbleHorizontalPadding*2.0)-(self.zflTickView.hidden?0.0:18.0)),12.0));
    self.zflTickView.frame=CGRectIntegral(CGRectMake(bubbleWidth-NGBubbleHorizontalPadding-14.0,
        bubbleHeight-15.0,14.0,12.0));
    self.messageLabel.frame = CGRectIntegral(CGRectMake(NGBubbleHorizontalPadding,
                                                        NGBubbleVerticalPadding+(preview>0?preview+6.0:0),'''),
    ('    return maxBubbleWidth - (NGBubbleHorizontalPadding * 2.0);',
     '    return MAX(1.0,maxBubbleWidth - (NGBubbleHorizontalPadding * 2.0));'),
    ('[message.text boundingRectWithSize:', '[ZFLDisplayText(message) boundingRectWithSize:'),
    ('self.messageLabel.text = message.text;', 'self.messageLabel.text = ZFLDisplayText(message);'),
    ('[self.message.text boundingRectWithSize:', '[ZFLDisplayText(self.message) boundingRectWithSize:'),
])
patch("UI/Settings/NGSettingsViewController.m", [
    ('@interface NGSettingsViewController ()', 'extern void ZFLPersonalOpenControls(id,UIViewController *);\nextern void ZFLPersonalOpenAccountSwitcher(id,UIBarButtonItem *,UIViewController *);\nextern NSString *ZFLBackendModeSummary(id);\n\n@interface NGSettingsViewController ()'),
    ('    self.tableView.dataSource = self;\n    self.tableView.delegate = self;', '''    self.tableView.dataSource = self;
    self.tableView.delegate = self;
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflReloadSettings:) name:@"ZFLAppearanceDidChangeNotification" object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflReloadSettings:) name:@"ZFLLiveStatusChanged" object:nil];'''),
    ('    NSString *bundleVersion = [[NSBundle mainBundle] objectForInfoDictionaryKey:@"CFBundleShortVersionString"];\n    NSString *version = bundleVersion != nil ? [bundleVersion copy] : @"0.1.0";',
     '''    NSString *shortVer = [[NSBundle mainBundle] objectForInfoDictionaryKey:@"CFBundleShortVersionString"];
    NSString *buildVer = [[NSBundle mainBundle] objectForInfoDictionaryKey:@"CFBundleVersion"];
    NSString *verBase = shortVer.length ? shortVer : @"2.0";
    NSString *version = buildVer.length ? [NSString stringWithFormat:@"%@ (%@)", verBase, buildVer] : verBase;'''),
    ('@"Mock account"', '@"Manage in Account"'),
    ('@"+000 000 0000"', '@"Not displayed"'),
    ('@{@"title": @"Session", @"value": @"Manage in Account"},',
     '@{@"title": @"Session", @"value": @"Manage in Account"},\n                @{@"title": @"Switch Account", @"value": @"", @"action": @"zfl-accounts"},\n                @{@"title": @"Settings", @"value": @"", @"action": @"zfl-controls"},'),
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
    if ([action isEqualToString:@"zfl-accounts"]) {
        ZFLPersonalOpenAccountSwitcher(self.serviceContainer.backend, nil, self);
        return;
    }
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
    ('@implementation NGTheme', '''#import "../ZFLKit/ZFLDesignTokens.h"
static NSString * const ZFLThemeDefaultsKey = @"ZFLThemeMode";
static NSString * const ZFLDensityDefaultsKey = @"ZFLDensityMode";

@implementation NGTheme

static NSString *ZFLCachedThemeName = nil;
static NSString *ZFLCachedDensityName = nil;

+ (void)zflEnsureInitialized {
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{
        NSString *v = [[NSUserDefaults standardUserDefaults] stringForKey:ZFLThemeDefaultsKey];
        if (!v || ![[self availableThemeNames] containsObject:v]) {
            v = @"WhatsApp Dark";
        }
        ZFLCachedThemeName = [v copy];
        NSString *d = [[NSUserDefaults standardUserDefaults] stringForKey:ZFLDensityDefaultsKey];
        if (![d isEqualToString:@"Compact"] && ![d isEqualToString:@"Comfortable"]) {
            d = @"Comfortable";
        }
        ZFLCachedDensityName = [d copy];
        [self zflSyncTokenManagerWithName:ZFLCachedThemeName];
    });
}

+ (NSArray<NSString *> *)availableThemeNames {
    return @[
        @"WhatsApp Dark", @"WhatsApp Light", @"Messages Dark", @"Messages Light",
        @"Catppuccin Latte", @"Rose Pine Dawn", @"Tokyo Night", @"Gruvbox Dark",
        @"Nord", @"Dracula", @"One Dark", @"Kanagawa", @"Everforest", @"Solarized Dark"
    ];
}

+ (void)zflSyncTokenManagerWithName:(NSString *)themeName {
    NSArray<NSString *> *names = [self availableThemeNames];
    NSUInteger idx = [names indexOfObject:themeName];
    if (idx != NSNotFound) {
        [[ZFLThemeManager sharedManager] applyBuiltInTheme:(ZFLBuiltInTheme)idx];
    }
}

+ (NSString *)currentThemeName {
    [self zflEnsureInitialized];
    return ZFLCachedThemeName ?: @"WhatsApp Dark";
}

+ (void)setCurrentThemeName:(NSString *)themeName {
    [self zflEnsureInitialized];
    if (![[self availableThemeNames] containsObject:themeName]) return;
    if ([ZFLCachedThemeName isEqualToString:themeName]) return;
    ZFLCachedThemeName = [themeName copy];
    [[NSUserDefaults standardUserDefaults] setObject:themeName forKey:ZFLThemeDefaultsKey];
    [[NSUserDefaults standardUserDefaults] synchronize];
    [self zflSyncTokenManagerWithName:themeName];
    [self applyGlobalAppearance];
    [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLAppearanceDidChangeNotification" object:nil];
}

+ (NSString *)currentDensityName {
    [self zflEnsureInitialized];
    return ZFLCachedDensityName ?: @"Comfortable";
}

+ (void)setCurrentDensityName:(NSString *)densityName {
    [self zflEnsureInitialized];
    if (![densityName isEqualToString:@"Compact"] && ![densityName isEqualToString:@"Comfortable"]) return;
    if ([ZFLCachedDensityName isEqualToString:densityName]) return;
    ZFLCachedDensityName = [densityName copy];
    [[NSUserDefaults standardUserDefaults] setObject:densityName forKey:ZFLDensityDefaultsKey];
    [[NSUserDefaults standardUserDefaults] synchronize];
    [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLAppearanceDidChangeNotification" object:nil];
}

+ (CGFloat)dialogRowHeight {
    return [[self currentDensityName] isEqualToString:@"Comfortable"] ? ZFLMetricRowHeight : 56.0;
}

+ (ZFLThemePalette *)zflPalette {
    [self zflEnsureInitialized];
    return [ZFLThemeManager sharedManager].currentPalette;
}'''),
    ('+ (UIColor *)backgroundColor {\n    return [self colorWithHex:@"F2F5F7"];\n}',
     '+ (UIColor *)backgroundColor { return [self zflPalette].windowColor; }'),
    ('+ (UIColor *)surfaceColor {\n    return [UIColor whiteColor];\n}',
     '+ (UIColor *)surfaceColor { return [self zflPalette].panelColor; }'),
    ('+ (UIColor *)separatorColor {\n    return [self colorWithHex:@"E1E6EA"];\n}',
     '+ (UIColor *)separatorColor { return [self zflPalette].outlineColor; }'),
    ('+ (UIColor *)accentColor {\n    return [self colorWithHex:@"2795F0"];\n}',
     '+ (UIColor *)accentColor { return [self zflPalette].accentColor; }'),
    ('+ (UIColor *)primaryTextColor {\n    return [self colorWithHex:@"17212B"];\n}',
     '+ (UIColor *)primaryTextColor { return [self zflPalette].textColor; }'),
    ('+ (UIColor *)secondaryTextColor {\n    return [self colorWithHex:@"7F8A96"];\n}',
     '+ (UIColor *)secondaryTextColor { return [self zflPalette].secondaryColor; }'),
    ('+ (UIColor *)unreadBadgeColor {\n    return [self colorWithHex:@"49A8F6"];\n}',
     '+ (UIColor *)unreadBadgeColor { return [self zflPalette].accentColor; }'),
    ('+ (UIColor *)incomingBubbleColor {\n    return [UIColor whiteColor];\n}',
     '+ (UIColor *)incomingBubbleColor { return [self zflPalette].bubbleInColor; }'),
    ('+ (UIColor *)outgoingBubbleColor {\n    return [self colorWithHex:@"DDEFFF"];\n}',
     '+ (UIColor *)outgoingBubbleColor { return [self zflPalette].bubbleOutColor; }'),
    ('+ (UIColor *)bubbleBorderColor {\n    return [self colorWithHex:@"D9E1E7"];\n}',
     '+ (UIColor *)bubbleBorderColor { return [self zflPalette].outlineColor; }'),
    ('+ (UIColor *)inputFieldBackgroundColor {\n    return [self colorWithHex:@"EEF2F5"];\n}',
     '+ (UIColor *)inputFieldBackgroundColor { return [self zflPalette].surfaceColor; }'),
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
    ('@interface NGDialogCell ()', '''#import "../ZFLKit/ZFLCoreBridge.h"

@interface NGDialogCell ()

@property (nonatomic, copy) NSString *zflDialogId;'''),
    ('        _badgeView = [[NGBadgeView alloc] initWithFrame:CGRectZero];\n        [self.contentView addSubview:_badgeView];', '''        _badgeView = [[NGBadgeView alloc] initWithFrame:CGRectZero];
        [self.contentView addSubview:_badgeView];
        [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(zflAvatarDidUpdate:) name:@"ZFLAvatarDidUpdateNotification" object:nil];'''),
    ('- (void)prepareForReuse {', '''- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)zflAvatarDidUpdate:(NSNotification *)note {
    NSString *dlg = [note.userInfo[@"dialog"] isKindOfClass:[NSString class]] ? note.userInfo[@"dialog"] : nil;
    NSString *url = [note.userInfo[@"url"] isKindOfClass:[NSString class]] ? note.userInfo[@"url"] : nil;
    if (dlg.length && [dlg isEqualToString:self.zflDialogId] && url.length) {
        UIImage *img = [[ZFLCoreBridge avatarCache] objectForKey:url];
        if (img) self.avatarView.image = img;
    }
}

- (void)prepareForReuse {
    self.zflDialogId = nil;'''),
    ('- (void)configureWithDialog:(NGDialog *)dialog avatarProvider:(id<NGAvatarProviding>)avatarProvider {',
     '''- (void)configureWithDialog:(NGDialog *)dialog avatarProvider:(id<NGAvatarProviding>)avatarProvider {
    self.zflDialogId = dialog.identifier;
    self.backgroundColor = [NGTheme surfaceColor];
    self.contentView.backgroundColor = [NGTheme surfaceColor];
    if (!self.selectedBackgroundView || [self.selectedBackgroundView isMemberOfClass:[UIView class]]) {
        UIView *selBg = self.selectedBackgroundView ?: [[UIView alloc] init];
        selBg.backgroundColor = [NGTheme inputFieldBackgroundColor];
        self.selectedBackgroundView = selBg;
    }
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
