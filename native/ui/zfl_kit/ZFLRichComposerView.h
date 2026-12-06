#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLRichComposerView;

@protocol ZFLRichComposerDelegate <NSObject>
- (void)richComposer:(ZFLRichComposerView *)composer didSubmitText:(NSString *)text;
- (void)richComposerDidTapAttach:(ZFLRichComposerView *)composer;
- (void)richComposerDidTapStickerPicker:(ZFLRichComposerView *)composer;
- (void)richComposerDidTapVoiceButton:(ZFLRichComposerView *)composer;
- (void)richComposerDidDismissBanner:(ZFLRichComposerView *)composer;
- (void)richComposer:(ZFLRichComposerView *)composer didChangeText:(NSString *)text;
@optional
- (void)richComposerDidTapRestoreDraft:(ZFLRichComposerView *)composer;
@end

/// Pill multiline composer replacing Ninegram's 79-line single-line UITextField NGChatInputBar
/// (TASK-0011 / TASK-0019 / DEF-0058).
@interface ZFLRichComposerView : UIView <UITextViewDelegate>

@property (nonatomic, weak, nullable) id<ZFLRichComposerDelegate> delegate;
@property (nonatomic, assign) BOOL enterSendsMessage;
@property (nonatomic, assign, getter=isReadOnlyBannerActive) BOOL readOnlyBannerActive;
@property (nonatomic, copy) NSString *text;
@property (nonatomic, copy) NSArray<NSDictionary *> *mentionCandidates; // [{"id": ..., "name": ...}]
@property (nonatomic, assign) BOOL canRestoreDraft;

- (void)setReplyBannerTitle:(nullable NSString *)title preview:(nullable NSString *)preview isEdit:(BOOL)isEdit;
- (void)setReadOnlyReason:(nullable NSString *)reason;
- (void)reloadTheme;
- (CGFloat)preferredHeightForWidth:(CGFloat)width;

@end

NS_ASSUME_NONNULL_END
