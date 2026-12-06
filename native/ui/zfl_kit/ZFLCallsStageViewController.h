#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLCallsStageViewController;

@protocol ZFLCallStageDelegate <NSObject>
- (void)callStageDidToggleMute:(ZFLCallsStageViewController *)vc;
- (void)callStageDidToggleCamera:(ZFLCallsStageViewController *)vc;
- (void)callStageDidSwitchCamera:(ZFLCallsStageViewController *)vc;
- (void)callStageDidRequestAudioRoutePicker:(ZFLCallsStageViewController *)vc fromView:(UIView *)source;
- (void)callStageDidMinimize:(ZFLCallsStageViewController *)vc;
- (void)callStageDidHangup:(ZFLCallsStageViewController *)vc;
@end

/// Full VoIP Call Stage supporting up to 12 group participant tiles, draggable 0.24 PiP self-view,
/// and 56pt Control Dock matching SHOT-14 (TASK-0032 / VIS-0061).
@interface ZFLCallsStageViewController : UIViewController

@property (nonatomic, weak, nullable) id<ZFLCallStageDelegate> delegate;
@property (nonatomic, assign, getter=isMuted) BOOL muted;
@property (nonatomic, assign, getter=isCameraOn) BOOL cameraOn;

- (void)updateCallTitle:(NSString *)title subtitle:(NSString *)subtitle participantNames:(NSArray<NSString *> *)names;
- (void)setBitrateTierLabel:(NSString *)tierLabel; // e.g. "540p · 25fps"

@end

NS_ASSUME_NONNULL_END
