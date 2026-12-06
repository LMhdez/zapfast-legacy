#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

typedef NS_ENUM(NSInteger, ZFLChatFilterChipKind) {
    ZFLChatFilterChipAll = 0,
    ZFLChatFilterChipUnread = 1,
    ZFLChatFilterChipFavorites = 2,
    ZFLChatFilterChipGroups = 3,
    ZFLChatFilterChipArchived = 4,
    ZFLChatFilterChipLocked = 5,
};

@class ZFLChatFilterBar;

@protocol ZFLChatFilterBarDelegate <NSObject>
- (void)chatFilterBar:(ZFLChatFilterBar *)bar didSelectChip:(ZFLChatFilterChipKind)chip labelId:(nullable NSString *)labelId;
- (void)chatFilterBarDidRequestManageLabels:(ZFLChatFilterBar *)bar;
@end

/// Horizontal scrollable chat filter chip bar (All/Unread/Favorites/Groups/Archived/Locked + custom labels).
@interface ZFLChatFilterBar : UIView

@property (nonatomic, weak, nullable) id<ZFLChatFilterBarDelegate> delegate;
@property (nonatomic, assign, readonly) ZFLChatFilterChipKind selectedChip;
@property (nonatomic, copy, readonly, nullable) NSString *selectedLabelId;

- (void)setCustomLabels:(NSArray<NSDictionary *> *)labels;
- (void)selectChip:(ZFLChatFilterChipKind)chip labelId:(nullable NSString *)labelId;
- (void)reloadTheme;

@end

NS_ASSUME_NONNULL_END
