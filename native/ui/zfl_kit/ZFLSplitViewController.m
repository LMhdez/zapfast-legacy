#import "ZFLSplitViewController.h"
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"

static NSArray<UIKeyCommand *> *ZFLProductKeyCommands(BOOL handlesBareKeys) {
    NSMutableArray *keys=[NSMutableArray array];
    const UIKeyModifierFlags command=UIKeyModifierCommand;
    const UIKeyModifierFlags shifted=UIKeyModifierCommand|UIKeyModifierShift;
    for (NSArray *binding in @[
        @[@"f",@(command),@"Search this chat"],
        @[@"f",@(shifted),@"Search chats"],
        @[@"k",@(command),@"Search chats"],
        @[@"n",@(command),@"New chat"],
        @[@"l",@(shifted),@"Lock ZapFast"],
        @[@"a",@(shifted),@"Next account"],
        @[@"1",@(shifted),@"Chats"],
        @[@"2",@(shifted),@"Calls"],
        @[@"2",@(UIKeyModifierControl|UIKeyModifierAlternate),@"Calls"],
        @[UIKeyInputUpArrow,@(UIKeyModifierAlternate),@"Previous chat"],
        @[UIKeyInputDownArrow,@(UIKeyModifierAlternate),@"Next chat"],
        @[UIKeyInputEscape,@0,@"Back"],
        @[@"/",@(command),@"Keyboard shortcuts"],
    ]) {
        [keys addObject:[UIKeyCommand keyCommandWithInput:binding[0] modifierFlags:[binding[1] unsignedIntegerValue]
            action:@selector(handleProductKeyCommand:) discoverabilityTitle:binding[2]]];
    }
    for (NSUInteger i=1;i<=9;i++) {
        NSString *number=[NSString stringWithFormat:@"%lu",(unsigned long)i];
        [keys addObject:[UIKeyCommand keyCommandWithInput:number modifierFlags:command action:@selector(handleProductKeyCommand:)
            discoverabilityTitle:[@"Open chat " stringByAppendingString:number]]];
    }
    if(handlesBareKeys)[keys addObject:[UIKeyCommand keyCommandWithInput:@"?" modifierFlags:0
        action:@selector(handleProductKeyCommand:) discoverabilityTitle:@"Keyboard shortcuts"]];
    return keys;
}

@implementation ZFLSplitViewController {
    UIViewController *_masterVC;
    UIViewController *_detailVC;
    UIView *_masterDivider;
    UIToolbar *_compactBottomBar;
    BOOL _showingDetailInNarrowMode;
}

- (instancetype)initWithMasterViewController:(UIViewController *)master
                        detailViewController:(UIViewController *)detail {
    self = [super initWithNibName:nil bundle:nil];
    if (self) {
        _masterVC = master;
        _detailVC = detail;
        _masterWidth = 320.0;
        _navigationRail = [[ZFLNavigationRailView alloc] initWithFrame:CGRectZero];
        _navigationRail.delegate = self;
    }
    return self;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    [self.view addSubview:_navigationRail];
    _compactBottomBar=[[UIToolbar alloc] init];
    NSMutableArray *items=[NSMutableArray array];
    NSArray *labels=@[@"Chats",@"Calls",@"Starred",@"Archived",@"Locked",@"Settings",@"Account"];
    ZFLIconKind icons[]={ZFLIconChats,ZFLIconCalls,ZFLIconStarred,ZFLIconArchived,ZFLIconLocked,ZFLIconSettings,ZFLIconAccount};
    for(NSUInteger i=0;i<labels.count;i++){
        if(i>0)[items addObject:[[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemFlexibleSpace target:nil action:NULL]];
        UIImage *image=[[ZFLIcons imageForIcon:icons[i] size:20 color:UIColor.blackColor] imageWithRenderingMode:UIImageRenderingModeAlwaysTemplate];
        UIBarButtonItem *button=[[UIBarButtonItem alloc] initWithImage:image style:UIBarButtonItemStylePlain target:self action:@selector(compactDestination:)];
        button.tag=(NSInteger)i;
        button.accessibilityLabel=labels[i];
        [items addObject:button];
    }
    _compactBottomBar.items=items;
    [self.view addSubview:_compactBottomBar];
    _masterDivider = [[UIView alloc] init];
    [self.view addSubview:_masterDivider];

    if (_masterVC) {
        [self addChildViewController:_masterVC];
        [self.view addSubview:_masterVC.view];
        [_masterVC didMoveToParentViewController:self];
    }
    if (_detailVC) {
        [self addChildViewController:_detailVC];
        [self.view addSubview:_detailVC.view];
        [_detailVC didMoveToParentViewController:self];
    }
    [self applyTheme];
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(applyTheme)
                                                 name:ZFLThemeDidChangeNotification
                                               object:nil];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (UIStatusBarStyle)preferredStatusBarStyle {
    return [ZFLThemeManager sharedManager].preferredStatusBarStyle;
}

- (void)applyTheme {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    self.view.backgroundColor = p.windowColor;
    _masterDivider.backgroundColor = p.outlineColor;
    [[ZFLThemeManager sharedManager] applyThemeToToolbar:_compactBottomBar];
    [self setNeedsStatusBarAppearanceUpdate];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGSize sz = self.view.bounds.size;
    BOOL wide = sz.width >= ZFLMetricNarrowBreakpoint;
    _compactBottomBar.hidden=wide;

    if (wide) {
        _navigationRail.hidden = NO;
        _navigationRail.frame = CGRectMake(0.0, 0.0, ZFLMetricRailWidth, sz.height);
        CGFloat mWidth = _compactSidebar
            ? 52.0
            : fmin(ZFLMetricChatPaneMaxWidth, fmax(ZFLMetricChatPaneMinWidth, _masterWidth));
        if (sz.width - ZFLMetricRailWidth - mWidth < ZFLMetricConversationMinWidth) {
            mWidth = fmax(260.0, sz.width - ZFLMetricRailWidth - ZFLMetricConversationMinWidth);
        }
        _masterVC.view.hidden = NO;
        _masterVC.view.frame = CGRectMake(ZFLMetricRailWidth, 0.0, mWidth, sz.height);
        _masterDivider.hidden = NO;
        _masterDivider.frame = CGRectMake(ZFLMetricRailWidth + mWidth, 0.0, 1.0, sz.height);
        _detailVC.view.hidden = NO;
        CGFloat dx = ZFLMetricRailWidth + mWidth + 1.0;
        _detailVC.view.frame = CGRectMake(dx, 0.0, fmax(0.0, sz.width - dx), sz.height);
    } else {
        _navigationRail.hidden = YES;
        _masterDivider.hidden = YES;
        _masterVC.view.hidden = _showingDetailInNarrowMode;
        CGRect content=CGRectMake(0,0,sz.width,fmax(0,sz.height-44));
        _masterVC.view.frame = content;
        _detailVC.view.hidden = !_showingDetailInNarrowMode;
        _detailVC.view.frame = content;
        _compactBottomBar.frame=CGRectMake(0,content.size.height,sz.width,44);
        [self.view bringSubviewToFront:_compactBottomBar];
    }
}

- (void)setMasterViewController:(UIViewController *)master {
    if (_masterVC == master) return;
    [_masterVC willMoveToParentViewController:nil];
    [_masterVC.view removeFromSuperview];
    [_masterVC removeFromParentViewController];
    _masterVC = master;
    if (_masterVC) {
        [self addChildViewController:_masterVC];
        [self.view addSubview:_masterVC.view];
        [_masterVC didMoveToParentViewController:self];
    }
    _showingDetailInNarrowMode = NO;
    [self.view setNeedsLayout];
}

- (void)setDetailViewController:(UIViewController *)detail animated:(BOOL)animated {
    if (_detailVC != detail) {
        [_detailVC willMoveToParentViewController:nil];
        [_detailVC.view removeFromSuperview];
        [_detailVC removeFromParentViewController];
        _detailVC = detail;
        if (_detailVC) {
            [self addChildViewController:_detailVC];
            [self.view addSubview:_detailVC.view];
            [_detailVC didMoveToParentViewController:self];
        }
    }
    _showingDetailInNarrowMode = (detail != nil);
    [self.view setNeedsLayout];
    if (animated) {
        [UIView animateWithDuration:ZFLMetricSlideSeconds animations:^{
            [self.view layoutIfNeeded];
        }];
    }
}

- (void)setCompactSidebar:(BOOL)compact animated:(BOOL)animated {
    _compactSidebar = compact;
    [self.view setNeedsLayout];
    if (animated) {
        [UIView animateWithDuration:ZFLMetricSlideSeconds animations:^{
            [self.view layoutIfNeeded];
        }];
    }
}

- (NSArray<UIViewController *> *)viewControllers {
    NSMutableArray *arr = [NSMutableArray array];
    if (_masterVC) [arr addObject:_masterVC];
    if (_detailVC) [arr addObject:_detailVC];
    return arr;
}

- (void)showDetailViewController:(UIViewController *)vc sender:(id)sender {
    (void)sender;
    [self setDetailViewController:vc animated:YES];
}

- (void)showMasterPane {
    _showingDetailInNarrowMode=NO;
    [self.view setNeedsLayout];
}

- (void)compactDestination:(UIBarButtonItem*)button {
    [self selectDestination:(ZFLRailDestination)button.tag];
}

- (void)selectDestination:(ZFLRailDestination)destination {
    _navigationRail.selectedDestination=destination;
    [_navigationRail.delegate navigationRail:_navigationRail didSelectDestination:destination];
}

- (BOOL)canBecomeFirstResponder { return self.onKeyboardCommand != nil; }

- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    if(self.onKeyboardCommand)[self becomeFirstResponder];
}

- (NSArray<UIKeyCommand *> *)keyCommands {
    return self.onKeyboardCommand ? ZFLProductKeyCommands(self.isFirstResponder) : [super keyCommands];
}

- (void)handleProductKeyCommand:(UIKeyCommand *)command {
    if(self.onKeyboardCommand)self.onKeyboardCommand(command);
}

+ (void)presentKeyboardShortcutsFrom:(UIViewController *)presenter {
    UIAlertController *sheet=[UIAlertController alertControllerWithTitle:@"Keyboard shortcuts"
        message:@"⌘F   Search this chat\n⌘K / ⇧⌘F   Search chats\n⌘N   New chat\n⌘1–9   Open chat by position\n⌥↑ / ⌥↓   Previous / next chat\n⇧⌘1 / ⇧⌘2   Chats / Calls\n⇧⌘L   Lock ZapFast\n⇧⌘A   Next account\nEsc   Back\n⌘/ or ?   Shortcuts"
        preferredStyle:UIAlertControllerStyleAlert];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Done" style:UIAlertActionStyleCancel handler:nil]];
    [presenter presentViewController:sheet animated:YES completion:nil];
}

- (void)navigationRail:(ZFLNavigationRailView *)rail didSelectDestination:(ZFLRailDestination)destination {
    _showingDetailInNarrowMode = NO;
    [self.view setNeedsLayout];
}

- (void)navigationRail:(ZFLNavigationRailView *)rail didLongPressAccountFromRect:(CGRect)rect {
    // Handled by coordinator overlay switcher popover.
}

@end
