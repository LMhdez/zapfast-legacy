#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

typedef NS_ENUM(NSInteger, ZFLPickerTab) {
    ZFLPickerTabEmoji = 0,
    ZFLPickerTabGif = 1,
    ZFLPickerTabStickers = 2,
};

@class ZFLMediaPickerViewController;

@protocol ZFLMediaPickerDelegate <NSObject>
- (void)mediaPicker:(ZFLMediaPickerViewController *)picker didSelectEmoji:(NSString *)emoji;
- (void)mediaPicker:(ZFLMediaPickerViewController *)picker didSelectStickerPath:(NSString *)path;
- (void)mediaPicker:(ZFLMediaPickerViewController *)picker didSelectGifReference:(NSDictionary *)gifMeta;
- (void)mediaPickerDidRequestImportStickerPack:(ZFLMediaPickerViewController *)picker;
- (void)mediaPicker:(ZFLMediaPickerViewController *)picker didSearchQuery:(NSString *)query tab:(ZFLPickerTab)tab;
@end

/// 420x400 3-tab Emoji/GIF/Sticker Popover + Sticker Pack Import UI (TASK-0029 / VIS-0050).
@interface ZFLMediaPickerViewController : UIViewController <UITextFieldDelegate, UICollectionViewDataSource, UICollectionViewDelegate>

@property (nonatomic, weak, nullable) id<ZFLMediaPickerDelegate> delegate;
@property (nonatomic, assign) ZFLPickerTab selectedTab;

- (void)setStickerEntries:(NSArray<NSDictionary *> *)stickers;
- (void)setGifResults:(NSArray<NSDictionary *> *)gifs;

@end

NS_ASSUME_NONNULL_END
