#import "ZFLDesignTokens.h"
#include <math.h>

const CGFloat ZFLMetricRowHeight = 68.0;
const CGFloat ZFLMetricTopBarHeight = 60.0;
const CGFloat ZFLMetricRailWidth = 52.0;
const CGFloat ZFLMetricRailCell = 48.0;
const CGFloat ZFLMetricRailPlate = 36.0;
const CGFloat ZFLMetricRailIcon = 20.0;
const CGFloat ZFLMetricRailAvatar = 32.0;
const CGFloat ZFLMetricMinTouchTarget = 44.0;
const CGFloat ZFLMetricChatPaneMinWidth = 300.0;
const CGFloat ZFLMetricChatPaneMaxWidth = 520.0;
const CGFloat ZFLMetricConversationMinWidth = 360.0;
const CGFloat ZFLMetricNarrowBreakpoint = 620.0;
const CGFloat ZFLMetricBubbleSenderAvatar = 28.0;
const CGFloat ZFLMetricComposerRadius = 24.0;
const CGFloat ZFLMetricComposerControl = 36.0;
const CGFloat ZFLMetricVoiceBarHeight = 44.0;
const CGFloat ZFLMetricStickerSide = 180.0;
const CGFloat ZFLMetricPinRowHeight = 44.0;
const CGFloat ZFLMetricCardWidth = 320.0;
const CGFloat ZFLMetricCallControl = 56.0;
const CGFloat ZFLMetricSlideSeconds = 0.22;

NSString * const ZFLThemeDidChangeNotification = @"ZFLThemeDidChangeNotification";

static UIColor *ZFLColorHex(NSString *hex) {
    NSString *clean = [hex stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    if ([clean hasPrefix:@"#"]) clean = [clean substringFromIndex:1];
    if (clean.length == 6) {
        unsigned int rgb = 0;
        [[NSScanner scannerWithString:clean] scanHexInt:&rgb];
        return [UIColor colorWithRed:((rgb >> 16) & 0xff) / 255.0
                               green:((rgb >> 8) & 0xff) / 255.0
                                blue:(rgb & 0xff) / 255.0
                               alpha:1.0];
    }
    if (clean.length == 8) {
        unsigned int rgba = 0;
        [[NSScanner scannerWithString:clean] scanHexInt:&rgba];
        return [UIColor colorWithRed:((rgba >> 24) & 0xff) / 255.0
                               green:((rgba >> 16) & 0xff) / 255.0
                                blue:((rgba >> 8) & 0xff) / 255.0
                               alpha:(rgba & 0xff) / 255.0];
    }
    return [UIColor blackColor];
}

static CGFloat ZFLRelativeLuminance(UIColor *color) {
    CGFloat r = 0, g = 0, b = 0, a = 1;
    if (![color getRed:&r green:&g blue:&b alpha:&a]) {
        CGFloat w = 0;
        [color getWhite:&w alpha:&a];
        r = g = b = w;
    }
    CGFloat ch[3] = {r, g, b};
    for (int i = 0; i < 3; i++) {
        ch[i] = (ch[i] <= 0.03928) ? (ch[i] / 12.92) : pow((ch[i] + 0.055) / 1.055, 2.4);
    }
    return 0.2126 * ch[0] + 0.7152 * ch[1] + 0.0722 * ch[2];
}

static CGFloat ZFLContrastRatio(UIColor *fg, UIColor *bg) {
    CGFloat l1 = ZFLRelativeLuminance(fg);
    CGFloat l2 = ZFLRelativeLuminance(bg);
    CGFloat hi = fmax(l1, l2);
    CGFloat lo = fmin(l1, l2);
    return (hi + 0.05) / (lo + 0.05);
}

static UIColor *ZFLBlendColor(UIColor *a, UIColor *b, CGFloat t) {
    CGFloat ar = 0, ag = 0, ab = 0, aa = 1;
    CGFloat br = 0, bg = 0, bb = 0, ba = 1;
    [a getRed:&ar green:&ag blue:&ab alpha:&aa];
    [b getRed:&br green:&bg blue:&bb alpha:&ba];
    return [UIColor colorWithRed:ar + (br - ar) * t
                           green:ag + (bg - ag) * t
                            blue:ab + (bb - ab) * t
                           alpha:aa + (ba - aa) * t];
}

static UIColor *ZFLEnsureContrast(UIColor *fg, UIColor *bg, CGFloat minRatio, BOOL darkBg) {
    if (ZFLContrastRatio(fg, bg) >= minRatio) return fg;
    UIColor *target = darkBg ? [UIColor whiteColor] : [UIColor blackColor];
    for (int step = 1; step <= 10; step++) {
        UIColor *candidate = ZFLBlendColor(fg, target, step * 0.1);
        if (ZFLContrastRatio(candidate, bg) >= minRatio) return candidate;
    }
    return target;
}

@implementation ZFLThemePalette

- (instancetype)initWithDictionary:(NSDictionary *)dict name:(NSString *)name {
    self = [super init];
    if (self) {
        _name = [name copy];
        _dark = [dict[@"dark"] boolValue];
        NSString *bstyle = dict[@"bubbles"] ?: @"whatsapp";
        _bubbleStyle = [bstyle isEqualToString:@"messages"] ? ZFLBubbleStyleMessages : ZFLBubbleStyleWhatsApp;
        _windowColor = ZFLColorHex(dict[@"window"] ?: @"#0b141a");
        _panelColor = ZFLColorHex(dict[@"panel"] ?: @"#111b21");
        _surfaceColor = ZFLColorHex(dict[@"surface"] ?: @"#202c33");
        _surfaceHoverColor = ZFLColorHex(dict[@"surface_hover"] ?: @"#2a3942");
        _surfaceActiveColor = ZFLColorHex(dict[@"surface_active"] ?: @"#35444d");
        _outlineColor = ZFLColorHex(dict[@"outline"] ?: @"#222d34");
        _textColor = ZFLColorHex(dict[@"text"] ?: @"#e9edef");
        _secondaryColor = ZFLColorHex(dict[@"secondary"] ?: @"#97a5ae");
        _dimColor = ZFLColorHex(dict[@"dim"] ?: @"#8a989f");
        _accentColor = ZFLColorHex(dict[@"accent"] ?: @"#00a884");
        _accentHoverColor = ZFLColorHex(dict[@"accent_hover"] ?: @"#06cf9c");
        _onAccentColor = ZFLColorHex(dict[@"on_accent"] ?: @"#0b141a");
        _dangerColor = ZFLColorHex(dict[@"danger"] ?: @"#f15c6d");
        _warningColor = ZFLColorHex(dict[@"warning"] ?: @"#ffd279");
        _overlayColor = ZFLColorHex(dict[@"overlay"] ?: @"#233138");
        _shadowColor = [UIColor colorWithWhite:0.0 alpha:_dark ? 0.549 : 0.196];
        _chatColor = ZFLColorHex(dict[@"chat"] ?: @"#0b141a");
        _bubbleInColor = ZFLColorHex(dict[@"bubble_in"] ?: @"#202c33");
        _bubbleOutColor = ZFLColorHex(dict[@"bubble_out"] ?: @"#005c4b");
        if (dict[@"bubble_out_gradient_bottom"]) {
            _bubbleOutGradientBottomColor = ZFLColorHex(dict[@"bubble_out_gradient_bottom"]);
        }
        _linkColor = ZFLColorHex(dict[@"link"] ?: @"#53bdeb");
        _readColor = ZFLColorHex(dict[@"read"] ?: @"#53bdeb");
    }
    return self;
}

+ (instancetype)paletteForBuiltInTheme:(ZFLBuiltInTheme)theme {
    switch (theme) {
        case ZFLBuiltInThemeWhatsAppDark:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"whatsapp",
                @"window": @"#0b141a", @"panel": @"#111b21", @"surface": @"#202c33",
                @"surface_hover": @"#2a3942", @"surface_active": @"#35444d", @"outline": @"#222d34",
                @"text": @"#e9edef", @"secondary": @"#97a5ae", @"dim": @"#8a989f",
                @"accent": @"#00a884", @"accent_hover": @"#06cf9c", @"on_accent": @"#0b141a",
                @"danger": @"#f15c6d", @"warning": @"#ffd279", @"overlay": @"#233138",
                @"chat": @"#0b141a", @"bubble_in": @"#202c33", @"bubble_out": @"#005c4b",
                @"link": @"#53bdeb", @"read": @"#53bdeb"
            } name:@"WhatsApp Dark"];
        case ZFLBuiltInThemeWhatsAppLight:
            return [[self alloc] initWithDictionary:@{
                @"dark": @NO, @"bubbles": @"whatsapp",
                @"window": @"#f0f2f5", @"panel": @"#ffffff", @"surface": @"#f0f2f5",
                @"surface_hover": @"#e6e9ec", @"surface_active": @"#d9dde1", @"outline": @"#e9edef",
                @"text": @"#111b21", @"secondary": @"#515f67", @"dim": @"#636b72",
                @"accent": @"#008069", @"accent_hover": @"#006e5a", @"on_accent": @"#ffffff",
                @"danger": @"#ea0038", @"warning": @"#a06b00", @"overlay": @"#ffffff",
                @"chat": @"#efeae2", @"bubble_in": @"#ffffff", @"bubble_out": @"#d9fdd3",
                @"link": @"#027eb5", @"read": @"#027eb5"
            } name:@"WhatsApp Light"];
        case ZFLBuiltInThemeMessagesDark:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"messages",
                @"window": @"#1e1e1e", @"panel": @"#262627", @"surface": @"#323234",
                @"surface_hover": @"#3a3a3c", @"surface_active": @"#464649", @"outline": @"#38383a",
                @"text": @"#f5f5f7", @"secondary": @"#aeaeb2", @"dim": @"#a4a4a9",
                @"accent": @"#0091ff", @"accent_hover": @"#409cff", @"on_accent": @"#ffffff",
                @"danger": @"#ff453a", @"warning": @"#ffd60a", @"overlay": @"#2c2c2e",
                @"chat": @"#1e1e1e", @"bubble_in": @"#3b3b3d", @"bubble_out": @"#409cff",
                @"bubble_out_gradient_bottom": @"#0091ff", @"link": @"#64d2ff", @"read": @"#64d2ff"
            } name:@"Messages Dark"];
        case ZFLBuiltInThemeMessagesLight:
            return [[self alloc] initWithDictionary:@{
                @"dark": @NO, @"bubbles": @"messages",
                @"window": @"#ffffff", @"panel": @"#f2f2f4", @"surface": @"#e8e8ea",
                @"surface_hover": @"#dedee0", @"surface_active": @"#d1d1d6", @"outline": @"#d8d8dc",
                @"text": @"#1d1d1f", @"secondary": @"#5e5e63", @"dim": @"#646469",
                @"accent": @"#0088ff", @"accent_hover": @"#0068da", @"on_accent": @"#ffffff",
                @"danger": @"#d70015", @"warning": @"#a05a00", @"overlay": @"#ffffff",
                @"chat": @"#ffffff", @"bubble_in": @"#e9e9eb", @"bubble_out": @"#5ac8fa",
                @"bubble_out_gradient_bottom": @"#0088ff", @"link": @"#0066cc", @"read": @"#0066cc"
            } name:@"Messages Light"];
        case ZFLBuiltInThemeCatppuccinLatte:
            return [[self alloc] initWithDictionary:@{
                @"dark": @NO, @"bubbles": @"whatsapp",
                @"window": @"#eff1f5", @"panel": @"#e6e9ef", @"surface": @"#ccd0da",
                @"surface_hover": @"#bcc0cc", @"surface_active": @"#acb0be", @"outline": @"#bcc0cc",
                @"text": @"#4c4f69", @"secondary": @"#5c5f77", @"dim": @"#6c6f85",
                @"accent": @"#1e66f5", @"accent_hover": @"#2a6ef5", @"on_accent": @"#ffffff",
                @"danger": @"#d20f39", @"warning": @"#df8e1d", @"overlay": @"#e6e9ef",
                @"chat": @"#eff1f5", @"bubble_in": @"#ffffff", @"bubble_out": @"#dce0e8",
                @"link": @"#04a5e5", @"read": @"#1e66f5"
            } name:@"Catppuccin Latte"];
        case ZFLBuiltInThemeRosePineDawn:
            return [[self alloc] initWithDictionary:@{
                @"dark": @NO, @"bubbles": @"whatsapp",
                @"window": @"#faf4ed", @"panel": @"#fffaf3", @"surface": @"#f2e9e1",
                @"surface_hover": @"#e8dfd6", @"surface_active": @"#dfdad9", @"outline": @"#dfdad9",
                @"text": @"#575279", @"secondary": @"#797593", @"dim": @"#6e6a86",
                @"accent": @"#286983", @"accent_hover": @"#56949f", @"on_accent": @"#ffffff",
                @"danger": @"#b4637a", @"warning": @"#ea9d34", @"overlay": @"#fffaf3",
                @"chat": @"#faf4ed", @"bubble_in": @"#fffaf3", @"bubble_out": @"#dfdad9",
                @"link": @"#286983", @"read": @"#286983"
            } name:@"Rose Pine Dawn"];
        case ZFLBuiltInThemeTokyoNight:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"whatsapp",
                @"window": @"#1a1b26", @"panel": @"#16161e", @"surface": @"#24283b",
                @"surface_hover": @"#2f3549", @"surface_active": @"#3b4261", @"outline": @"#292e42",
                @"text": @"#c0caf5", @"secondary": @"#a9b1d6", @"dim": @"#9aa5ce",
                @"accent": @"#7aa2f7", @"accent_hover": @"#89b4fa", @"on_accent": @"#16161e",
                @"danger": @"#f7768e", @"warning": @"#e0af68", @"overlay": @"#1f2335",
                @"chat": @"#1a1b26", @"bubble_in": @"#24283b", @"bubble_out": @"#2e3c64",
                @"link": @"#7dcfff", @"read": @"#7dcfff"
            } name:@"Tokyo Night"];
        case ZFLBuiltInThemeGruvboxDark:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"whatsapp",
                @"window": @"#282828", @"panel": @"#1d2021", @"surface": @"#3c3836",
                @"surface_hover": @"#504945", @"surface_active": @"#665c54", @"outline": @"#3c3836",
                @"text": @"#ebdbb2", @"secondary": @"#d5c4a1", @"dim": @"#bdae93",
                @"accent": @"#b8bb26", @"accent_hover": @"#98971a", @"on_accent": @"#1d2021",
                @"danger": @"#fb4934", @"warning": @"#fabd2f", @"overlay": @"#32302f",
                @"chat": @"#282828", @"bubble_in": @"#3c3836", @"bubble_out": @"#3f4b32",
                @"link": @"#83a598", @"read": @"#83a598"
            } name:@"Gruvbox Dark"];
        case ZFLBuiltInThemeNord:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"whatsapp",
                @"window": @"#2e3440", @"panel": @"#242933", @"surface": @"#3b4252",
                @"surface_hover": @"#434c5e", @"surface_active": @"#4c566a", @"outline": @"#3b4252",
                @"text": @"#eceff4", @"secondary": @"#d8dee9", @"dim": @"#b8c2d1",
                @"accent": @"#88c0d0", @"accent_hover": @"#8fbcbb", @"on_accent": @"#2e3440",
                @"danger": @"#bf616a", @"warning": @"#ebcb8b", @"overlay": @"#3b4252",
                @"chat": @"#2e3440", @"bubble_in": @"#3b4252", @"bubble_out": @"#3b5360",
                @"link": @"#88c0d0", @"read": @"#88c0d0"
            } name:@"Nord"];
        case ZFLBuiltInThemeDracula:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"whatsapp",
                @"window": @"#282a36", @"panel": @"#21222c", @"surface": @"#343746",
                @"surface_hover": @"#44475a", @"surface_active": @"#52566e", @"outline": @"#44475a",
                @"text": @"#f8f8f2", @"secondary": @"#c8cbe0", @"dim": @"#a5abc8",
                @"accent": @"#bd93f9", @"accent_hover": @"#caa9fa", @"on_accent": @"#21222c",
                @"danger": @"#ff5555", @"warning": @"#f1fa8c", @"overlay": @"#343746",
                @"chat": @"#282a36", @"bubble_in": @"#343746", @"bubble_out": @"#4a3e6b",
                @"link": @"#8be9fd", @"read": @"#8be9fd"
            } name:@"Dracula"];
        case ZFLBuiltInThemeOneDark:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"whatsapp",
                @"window": @"#282c34", @"panel": @"#21252b", @"surface": @"#2c313c",
                @"surface_hover": @"#353b45", @"surface_active": @"#3e4451", @"outline": @"#353b45",
                @"text": @"#abb2bf", @"secondary": @"#9da5b4", @"dim": @"#8b93a2",
                @"accent": @"#61afef", @"accent_hover": @"#79beff", @"on_accent": @"#21252b",
                @"danger": @"#e06c75", @"warning": @"#e5c07b", @"overlay": @"#2c313c",
                @"chat": @"#282c34", @"bubble_in": @"#2c313c", @"bubble_out": @"#2a445e",
                @"link": @"#56b6c2", @"read": @"#61afef"
            } name:@"One Dark"];
        case ZFLBuiltInThemeKanagawa:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"whatsapp",
                @"window": @"#1f1f28", @"panel": @"#16161d", @"surface": @"#2a2a37",
                @"surface_hover": @"#363646", @"surface_active": @"#434357", @"outline": @"#2a2a37",
                @"text": @"#dcd7ba", @"secondary": @"#c8c093", @"dim": @"#a6a69c",
                @"accent": @"#7e9cd8", @"accent_hover": @"#9cabca", @"on_accent": @"#16161d",
                @"danger": @"#c34043", @"warning": @"#dca561", @"overlay": @"#2a2a37",
                @"chat": @"#1f1f28", @"bubble_in": @"#2a2a37", @"bubble_out": @"#2d4f67",
                @"link": @"#7fb4ca", @"read": @"#7fb4ca"
            } name:@"Kanagawa"];
        case ZFLBuiltInThemeEverforest:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"whatsapp",
                @"window": @"#2d353b", @"panel": @"#232a2e", @"surface": @"#343f44",
                @"surface_hover": @"#3d484d", @"surface_active": @"#475258", @"outline": @"#3d484d",
                @"text": @"#d3c6aa", @"secondary": @"#b9ad92", @"dim": @"#9da9a0",
                @"accent": @"#a7c080", @"accent_hover": @"#b8d090", @"on_accent": @"#232a2e",
                @"danger": @"#e67e80", @"warning": @"#dbbc7f", @"overlay": @"#343f44",
                @"chat": @"#2d353b", @"bubble_in": @"#343f44", @"bubble_out": @"#425047",
                @"link": @"#7fbbb3", @"read": @"#7fbbb3"
            } name:@"Everforest"];
        case ZFLBuiltInThemeSolarizedDark:
            return [[self alloc] initWithDictionary:@{
                @"dark": @YES, @"bubbles": @"whatsapp",
                @"window": @"#002b36", @"panel": @"#073642", @"surface": @"#094352",
                @"surface_hover": @"#0c5263", @"surface_active": @"#106275", @"outline": @"#094352",
                @"text": @"#fdf6e3", @"secondary": @"#93a1a1", @"dim": @"#839496",
                @"accent": @"#2aa198", @"accent_hover": @"#35b8ae", @"on_accent": @"#002b36",
                @"danger": @"#dc322f", @"warning": @"#b58900", @"overlay": @"#073642",
                @"chat": @"#002b36", @"bubble_in": @"#073642", @"bubble_out": @"#0d524c",
                @"link": @"#268bd2", @"read": @"#268bd2"
            } name:@"Solarized Dark"];
    }
}

+ (nullable instancetype)paletteFromJSONData:(NSData *)jsonData error:(NSError **)error {
    id obj = [NSJSONSerialization JSONObjectWithData:jsonData options:0 error:error];
    if (![obj isKindOfClass:[NSDictionary class]]) {
        return nil;
    }
    NSDictionary *dict = (NSDictionary *)obj;
    NSString *name = [dict[@"name"] isKindOfClass:[NSString class]] ? dict[@"name"] : @"Custom Theme";
    NSDictionary *colors = [dict[@"colors"] isKindOfClass:[NSDictionary class]] ? dict[@"colors"] : dict;
    return [[self alloc] initWithDictionary:colors name:name];
}

+ (NSArray<ZFLThemePalette *> *)allBuiltInPalettes {
    NSMutableArray *list = [NSMutableArray arrayWithCapacity:14];
    for (NSInteger t = ZFLBuiltInThemeWhatsAppDark; t <= ZFLBuiltInThemeSolarizedDark; t++) {
        [list addObject:[self paletteForBuiltInTheme:(ZFLBuiltInTheme)t]];
    }
    return list;
}

+ (NSArray<ZFLThemePalette *> *)loadCustomPalettesFromDirectory:(NSString *)dirPath {
    NSFileManager *fm = [NSFileManager defaultManager];
    NSArray<NSString *> *items = [fm contentsOfDirectoryAtPath:dirPath error:nil];
    if (!items) return @[];
    NSMutableArray *themes = [NSMutableArray array];
    NSUInteger scanned = 0;
    for (NSString *item in items) {
        if (++scanned > 512 || themes.count >= 128) break;
        if (![item.lowercaseString hasSuffix:@".json"]) continue;
        NSString *full = [dirPath stringByAppendingPathComponent:item];
        NSData *data = [NSData dataWithContentsOfFile:full];
        if (!data) continue;
        ZFLThemePalette *p = [self paletteFromJSONData:data error:nil];
        if (p) [themes addObject:p];
    }
    return themes;
}

- (void)contrastAdjustedColorsForOutgoing:(BOOL)outgoing
                               textColor:(UIColor **)outText
                          secondaryColor:(UIColor **)outSecondary
                                dimColor:(UIColor **)outDim
                               linkColor:(UIColor **)outLink
                               readColor:(UIColor **)outRead {
    UIColor *bg = outgoing ? _bubbleOutColor : _bubbleInColor;
    BOOL darkBg = ZFLRelativeLuminance(bg) < 0.35;
    *outText = ZFLEnsureContrast(_textColor, bg, 4.5, darkBg);
    *outSecondary = ZFLEnsureContrast(_secondaryColor, bg, 4.5, darkBg);
    *outDim = ZFLEnsureContrast(_dimColor, bg, 4.5, darkBg);
    *outLink = ZFLEnsureContrast(_linkColor, bg, 4.5, darkBg);
    *outRead = ZFLEnsureContrast(_readColor, bg, 3.0, darkBg);
}

- (UIFont *)smallFont { return [UIFont systemFontOfSize:11.5]; }
- (UIFont *)bodyFont { return [UIFont systemFontOfSize:14.0]; }
- (UIFont *)buttonFont { return [UIFont systemFontOfSize:14.0 weight:UIFontWeightMedium]; }
- (UIFont *)headingFont { return [UIFont systemFontOfSize:22.0 weight:UIFontWeightSemibold]; }
- (UIFont *)monospaceFont { return [UIFont fontWithName:@"Menlo" size:13.0] ?: [UIFont systemFontOfSize:13.0]; }
- (UIFont *)messageBodyFont { return [UIFont systemFontOfSize:(_bubbleStyle == ZFLBubbleStyleMessages ? 13.0 : 14.5)]; }
- (UIFont *)quotedPreviewFont { return [UIFont systemFontOfSize:12.0]; }
- (UIFont *)timestampFont { return [UIFont systemFontOfSize:11.0]; }

@end

@implementation ZFLThemeManager {
    ZFLThemePalette *_currentPalette;
    BOOL _hasBuiltInTheme;
    ZFLBuiltInTheme _currentBuiltInTheme;
    NSData *_currentCustomJSON;
}

+ (instancetype)sharedManager {
    static ZFLThemeManager *instance = nil;
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{
        instance = [[self alloc] init];
    });
    return instance;
}

- (instancetype)init {
    self = [super init];
    if (self) {
        _hasBuiltInTheme = YES;
        _currentBuiltInTheme = ZFLBuiltInThemeWhatsAppDark;
        _currentPalette = [ZFLThemePalette paletteForBuiltInTheme:ZFLBuiltInThemeWhatsAppDark];
    }
    return self;
}

- (UIKeyboardAppearance)keyboardAppearance {
    return _currentPalette.isDark ? UIKeyboardAppearanceDark : UIKeyboardAppearanceDefault;
}

- (UIStatusBarStyle)preferredStatusBarStyle {
    return _currentPalette.isDark ? UIStatusBarStyleLightContent : UIStatusBarStyleDefault;
}

- (void)applyThemeToNavigationBar:(UINavigationBar *)bar {
    if (!bar) return;
    ZFLThemePalette *p = _currentPalette;
    bar.barStyle = p.isDark ? UIBarStyleBlack : UIBarStyleDefault;
    bar.barTintColor = p.panelColor;
    bar.tintColor = p.accentColor;
    bar.translucent = NO;
    [bar setTitleTextAttributes:@{
        NSForegroundColorAttributeName: p.textColor,
        NSFontAttributeName: [UIFont systemFontOfSize:17.0 weight:UIFontWeightSemibold],
    }];
}

- (void)applyThemeToToolbar:(UIToolbar *)toolbar {
    if (!toolbar) return;
    ZFLThemePalette *p = _currentPalette;
    toolbar.barStyle = p.isDark ? UIBarStyleBlack : UIBarStyleDefault;
    toolbar.barTintColor = p.panelColor;
    toolbar.tintColor = p.accentColor;
    toolbar.translucent = NO;
}

- (void)applyThemeToSearchBar:(UISearchBar *)searchBar {
    if (!searchBar) return;
    ZFLThemePalette *p = _currentPalette;
    searchBar.barStyle = p.isDark ? UIBarStyleBlack : UIBarStyleDefault;
    searchBar.barTintColor = p.panelColor;
    searchBar.tintColor = p.accentColor;
    searchBar.backgroundColor = p.panelColor;
    searchBar.keyboardAppearance = self.keyboardAppearance;
    for (UIView *sub in searchBar.subviews) {
        for (UIView *child in sub.subviews) {
            if ([child isKindOfClass:[UITextField class]]) {
                UITextField *tf = (UITextField *)child;
                tf.backgroundColor = p.surfaceColor;
                tf.textColor = p.textColor;
                tf.keyboardAppearance = self.keyboardAppearance;
                if (searchBar.placeholder.length) {
                    tf.attributedPlaceholder = [[NSAttributedString alloc] initWithString:searchBar.placeholder
                                                                               attributes:@{NSForegroundColorAttributeName: p.dimColor}];
                }
            }
        }
    }
}

- (void)applyThemeToTableView:(UITableView *)tableView grouped:(BOOL)grouped empty:(BOOL)empty {
    if (!tableView) return;
    ZFLThemePalette *p = _currentPalette;
    tableView.backgroundColor = grouped ? p.windowColor : p.panelColor;
    tableView.separatorColor = p.outlineColor;
    tableView.separatorStyle = empty ? UITableViewCellSeparatorStyleNone : UITableViewCellSeparatorStyleSingleLine;
    if (!tableView.tableFooterView) {
        tableView.tableFooterView = [[UIView alloc] initWithFrame:CGRectZero];
    }
}

- (void)applyThemeToCell:(UITableViewCell *)cell grouped:(BOOL)grouped {
    if (!cell) return;
    ZFLThemePalette *p = _currentPalette;
    UIColor *bg = grouped ? p.panelColor : p.panelColor;
    cell.backgroundColor = bg;
    cell.contentView.backgroundColor = bg;
    cell.textLabel.textColor = p.textColor;
    cell.detailTextLabel.textColor = p.secondaryColor;
    cell.tintColor = p.accentColor;
    if (!cell.selectedBackgroundView || cell.selectedBackgroundView.tag != 9401) {
        UIView *sel = [[UIView alloc] init];
        sel.tag = 9401;
        cell.selectedBackgroundView = sel;
    }
    cell.selectedBackgroundView.backgroundColor = p.surfaceHoverColor;
}

- (void)zflApplyRecursivelyToController:(UIViewController *)vc visited:(NSMutableSet<NSValue *> *)visited {
    if (!vc) return;
    NSValue *ptr = [NSValue valueWithPointer:(__bridge const void *)vc];
    if ([visited containsObject:ptr]) return;
    [visited addObject:ptr];

    if ([vc isKindOfClass:[UINavigationController class]]) {
        UINavigationController *nav = (UINavigationController *)vc;
        [self applyThemeToNavigationBar:nav.navigationBar];
        [self applyThemeToToolbar:nav.toolbar];
    }
    if ([vc respondsToSelector:@selector(applyTheme)]) {
        [(id)vc performSelector:@selector(applyTheme)];
    } else if ([vc respondsToSelector:@selector(reloadTheme)]) {
        [(id)vc performSelector:@selector(reloadTheme)];
    } else if (vc.isViewLoaded) {
        vc.view.backgroundColor = _currentPalette.windowColor;
    }
    if ([vc isKindOfClass:[UITableViewController class]] && vc.isViewLoaded) {
        UITableView *tv = ((UITableViewController *)vc).tableView;
        [self applyThemeToTableView:tv grouped:(tv.style == UITableViewStyleGrouped) empty:NO];
        [tv reloadData];
    }
    [vc setNeedsStatusBarAppearanceUpdate];
    for (UIViewController *child in vc.childViewControllers) {
        [self zflApplyRecursivelyToController:child visited:visited];
    }
    if (vc.presentedViewController) {
        [self zflApplyRecursivelyToController:vc.presentedViewController visited:visited];
    }
}

- (void)propagateThemeToWindow:(UIWindow *)window {
    if (!window) window = [UIApplication sharedApplication].keyWindow;
    if (!window) return;
    window.backgroundColor = _currentPalette.windowColor;
    window.tintColor = _currentPalette.accentColor;
    NSMutableSet<NSValue *> *visited = [NSMutableSet set];
    [self zflApplyRecursivelyToController:window.rootViewController visited:visited];
}

- (void)zflPostThemeNotifications {
    [[NSNotificationCenter defaultCenter] postNotificationName:ZFLThemeDidChangeNotification object:self];
    [[NSNotificationCenter defaultCenter] postNotificationName:@"ZFLAppearanceDidChangeNotification" object:nil];
    [self propagateThemeToWindow:[UIApplication sharedApplication].keyWindow];
}

- (void)applyBuiltInTheme:(ZFLBuiltInTheme)theme {
    if (_hasBuiltInTheme && _currentBuiltInTheme == theme && _currentCustomJSON == nil) {
        return;
    }
    _hasBuiltInTheme = YES;
    _currentBuiltInTheme = theme;
    _currentCustomJSON = nil;
    _currentPalette = [ZFLThemePalette paletteForBuiltInTheme:theme];
    [self zflPostThemeNotifications];
}

- (BOOL)applyCustomThemeJSON:(NSData *)data error:(NSError **)error {
    ZFLThemePalette *p = [ZFLThemePalette paletteFromJSONData:data error:error];
    if (!p) return NO;
    if (!_hasBuiltInTheme && _currentCustomJSON && [_currentCustomJSON isEqualToData:data]) {
        return YES;
    }
    _hasBuiltInTheme = NO;
    _currentCustomJSON = [data copy];
    _currentPalette = p;
    [self zflPostThemeNotifications];
    return YES;
}

@end
