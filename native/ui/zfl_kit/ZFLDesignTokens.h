#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

typedef NS_ENUM(NSInteger, ZFLBubbleStyle) {
    ZFLBubbleStyleWhatsApp = 0,
    ZFLBubbleStyleMessages = 1,
};

typedef NS_ENUM(NSInteger, ZFLBuiltInTheme) {
    ZFLBuiltInThemeWhatsAppDark = 0,
    ZFLBuiltInThemeWhatsAppLight = 1,
    ZFLBuiltInThemeMessagesDark = 2,
    ZFLBuiltInThemeMessagesLight = 3,
    ZFLBuiltInThemeCatppuccinLatte = 4,
    ZFLBuiltInThemeRosePineDawn = 5,
    ZFLBuiltInThemeTokyoNight = 6,
    ZFLBuiltInThemeGruvboxDark = 7,
    ZFLBuiltInThemeNord = 8,
    ZFLBuiltInThemeDracula = 9,
    ZFLBuiltInThemeOneDark = 10,
    ZFLBuiltInThemeKanagawa = 11,
    ZFLBuiltInThemeEverforest = 12,
    ZFLBuiltInThemeSolarizedDark = 13,
};

extern const CGFloat ZFLMetricRowHeight;
extern const CGFloat ZFLMetricTopBarHeight;
extern const CGFloat ZFLMetricRailWidth;
extern const CGFloat ZFLMetricRailCell;
extern const CGFloat ZFLMetricRailPlate;
extern const CGFloat ZFLMetricRailIcon;
extern const CGFloat ZFLMetricRailAvatar;
extern const CGFloat ZFLMetricMinTouchTarget;
extern const CGFloat ZFLMetricChatPaneMinWidth;
extern const CGFloat ZFLMetricChatPaneMaxWidth;
extern const CGFloat ZFLMetricConversationMinWidth;
extern const CGFloat ZFLMetricNarrowBreakpoint;
extern const CGFloat ZFLMetricBubbleSenderAvatar;
extern const CGFloat ZFLMetricComposerRadius;
extern const CGFloat ZFLMetricComposerControl;
extern const CGFloat ZFLMetricVoiceBarHeight;
extern const CGFloat ZFLMetricStickerSide;
extern const CGFloat ZFLMetricPinRowHeight;
extern const CGFloat ZFLMetricCardWidth;
extern const CGFloat ZFLMetricCallControl;
extern const CGFloat ZFLMetricSlideSeconds;

@interface ZFLThemePalette : NSObject

@property (nonatomic, copy, readonly) NSString *name;
@property (nonatomic, assign, readonly, getter=isDark) BOOL dark;
@property (nonatomic, assign, readonly) ZFLBubbleStyle bubbleStyle;

@property (nonatomic, strong, readonly) UIColor *windowColor;
@property (nonatomic, strong, readonly) UIColor *panelColor;
@property (nonatomic, strong, readonly) UIColor *surfaceColor;
@property (nonatomic, strong, readonly) UIColor *surfaceHoverColor;
@property (nonatomic, strong, readonly) UIColor *surfaceActiveColor;
@property (nonatomic, strong, readonly) UIColor *outlineColor;
@property (nonatomic, strong, readonly) UIColor *textColor;
@property (nonatomic, strong, readonly) UIColor *secondaryColor;
@property (nonatomic, strong, readonly) UIColor *dimColor;
@property (nonatomic, strong, readonly) UIColor *accentColor;
@property (nonatomic, strong, readonly) UIColor *accentHoverColor;
@property (nonatomic, strong, readonly) UIColor *onAccentColor;
@property (nonatomic, strong, readonly) UIColor *dangerColor;
@property (nonatomic, strong, readonly) UIColor *warningColor;
@property (nonatomic, strong, readonly) UIColor *overlayColor;
@property (nonatomic, strong, readonly) UIColor *shadowColor;
@property (nonatomic, strong, readonly) UIColor *chatColor;
@property (nonatomic, strong, readonly) UIColor *bubbleInColor;
@property (nonatomic, strong, readonly) UIColor *bubbleOutColor;
@property (nonatomic, strong, readonly, nullable) UIColor *bubbleOutGradientBottomColor;
@property (nonatomic, strong, readonly) UIColor *linkColor;
@property (nonatomic, strong, readonly) UIColor *readColor;

+ (instancetype)paletteForBuiltInTheme:(ZFLBuiltInTheme)theme;
+ (nullable instancetype)paletteFromJSONData:(NSData *)jsonData error:(NSError **)error;
+ (NSArray<ZFLThemePalette *> *)allBuiltInPalettes;
+ (NSArray<ZFLThemePalette *> *)loadCustomPalettesFromDirectory:(NSString *)dirPath;

/// Recomputes text/secondary/dim/read foreground contrast for bubble background fill.
- (void)contrastAdjustedColorsForOutgoing:(BOOL)outgoing
                               textColor:(UIColor *_Nullable *_Nonnull)outText
                          secondaryColor:(UIColor *_Nullable *_Nonnull)outSecondary
                                dimColor:(UIColor *_Nullable *_Nonnull)outDim
                               linkColor:(UIColor *_Nullable *_Nonnull)outLink
                               readColor:(UIColor *_Nullable *_Nonnull)outRead;

- (UIFont *)smallFont;
- (UIFont *)bodyFont;
- (UIFont *)buttonFont;
- (UIFont *)headingFont;
- (UIFont *)monospaceFont;
- (UIFont *)messageBodyFont;
- (UIFont *)quotedPreviewFont;
- (UIFont *)timestampFont;

@end

@interface ZFLThemeManager : NSObject

+ (instancetype)sharedManager;
@property (nonatomic, strong, readonly) ZFLThemePalette *currentPalette;
@property (nonatomic, assign, readonly) UIKeyboardAppearance keyboardAppearance;
@property (nonatomic, assign, readonly) UIStatusBarStyle preferredStatusBarStyle;
- (void)applyBuiltInTheme:(ZFLBuiltInTheme)theme;
- (BOOL)applyCustomThemeJSON:(NSData *)data error:(NSError **)error;
- (void)applyThemeToNavigationBar:(nullable UINavigationBar *)bar;
- (void)applyThemeToToolbar:(nullable UIToolbar *)toolbar;
- (void)applyThemeToSearchBar:(nullable UISearchBar *)searchBar;
- (void)applyThemeToTableView:(nullable UITableView *)tableView grouped:(BOOL)grouped empty:(BOOL)empty;
- (void)applyThemeToCell:(nullable UITableViewCell *)cell grouped:(BOOL)grouped;
- (void)propagateThemeToWindow:(nullable UIWindow *)window;

@end

extern NSString * const ZFLThemeDidChangeNotification;

NS_ASSUME_NONNULL_END
