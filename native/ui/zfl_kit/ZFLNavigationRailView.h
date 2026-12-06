#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

typedef NS_ENUM(NSInteger, ZFLRailDestination) {
    ZFLRailDestinationChats = 0,
    ZFLRailDestinationCalls = 1,
    ZFLRailDestinationStarred = 2,
    ZFLRailDestinationArchived = 3,
    ZFLRailDestinationLocked = 4,
    ZFLRailDestinationSettings = 5,
    ZFLRailDestinationAccount = 6,
};

@class ZFLNavigationRailView;

@protocol ZFLNavigationRailDelegate <NSObject>
- (void)navigationRail:(ZFLNavigationRailView *)rail didSelectDestination:(ZFLRailDestination)destination;
- (void)navigationRail:(ZFLNavigationRailView *)rail didLongPressAccountFromRect:(CGRect)rect;
@end

/// Persistent 52pt vertical iPad Navigation Rail matching crmne/zapfast ui/rail.rs.
@interface ZFLNavigationRailView : UIView

@property (nonatomic, weak, nullable) id<ZFLNavigationRailDelegate> delegate;
@property (nonatomic, assign) ZFLRailDestination selectedDestination;

- (void)setBadgeCount:(NSUInteger)count forDestination:(ZFLRailDestination)destination;
- (void)setAccountInitials:(NSString *)initials avatarImage:(nullable UIImage *)avatar connected:(BOOL)connected;
- (void)reloadTheme;

@end

NS_ASSUME_NONNULL_END
