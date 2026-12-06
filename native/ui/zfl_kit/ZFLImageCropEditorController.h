#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLImageCropEditorController;

@protocol ZFLImageCropEditorDelegate <NSObject>
- (void)imageCropEditor:(ZFLImageCropEditorController *)editor didFinishWithImage:(UIImage *)editedImage editState:(NSDictionary *)editState;
- (void)imageCropEditorDidCancel:(ZFLImageCropEditorController *)editor;
@end

/// Non-destructive CoreGraphics image crop (8-handle box validated via zfl_core_crop_image_state_json)
/// and 90-degree clockwise rotation editor for iOS 9.3.5 (TASK-0027).
@interface ZFLImageCropEditorController : UIViewController

@property (nonatomic, weak, nullable) id<ZFLImageCropEditorDelegate> delegate;

- (instancetype)initWithImage:(UIImage *)image;

@end

NS_ASSUME_NONNULL_END
