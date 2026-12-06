#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

typedef NS_ENUM(NSInteger, ZFLPlaceholderKind) {
    ZFLPlaceholderKindEmpty = 0,
    ZFLPlaceholderKindLoading = 1,
    ZFLPlaceholderKindOffline = 2,
    ZFLPlaceholderKindDisconnected = 3,
    ZFLPlaceholderKindLocked = 4,
    ZFLPlaceholderKindError = 5,
};

/// Consistent themed placeholder view for empty, loading, offline, locked, disconnected, and error states (A14-007).
@interface ZFLStatePlaceholderView : UIView

@property (nonatomic, assign) ZFLPlaceholderKind kind;
@property (nonatomic, copy, nullable) NSString *titleText;
@property (nonatomic, copy, nullable) NSString *subtitleText;
@property (nonatomic, copy, nullable) NSString *actionTitle;
@property (nonatomic, copy, nullable) void (^onAction)(void);

- (void)configureWithKind:(ZFLPlaceholderKind)kind
                    title:(NSString *)title
                 subtitle:(nullable NSString *)subtitle
              actionTitle:(nullable NSString *)actionTitle
                 onAction:(nullable void (^)(void))onAction;
- (void)applyTheme;

@end

NS_ASSUME_NONNULL_END
