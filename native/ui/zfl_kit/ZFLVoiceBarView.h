#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLVoiceBarView;

@protocol ZFLVoiceBarDelegate <NSObject>
- (void)voiceBarDidTogglePlayPause:(ZFLVoiceBarView *)bar;
- (void)voiceBarDidCycleSpeed:(ZFLVoiceBarView *)bar;
- (void)voiceBarDidTapJumpToChat:(ZFLVoiceBarView *)bar;
- (void)voiceBarDidTapClose:(ZFLVoiceBarView *)bar;
@end

/// Persistent 44pt cross-chat voice playback bar docked in the conversation stage (TASK-0028).
@interface ZFLVoiceBarView : UIView

@property (nonatomic, weak, nullable) id<ZFLVoiceBarDelegate> delegate;
@property (nonatomic, copy, readonly, nullable) NSString *dialogId;
@property (nonatomic, copy, readonly, nullable) NSString *messageId;

- (void)updateWithTitle:(NSString *)title
               dialogId:(nullable NSString *)dialogId
              messageId:(nullable NSString *)messageId
                playing:(BOOL)playing
              speedRate:(float)speedRate
               progress:(float)progress;
- (void)reloadTheme;

@end

NS_ASSUME_NONNULL_END
