#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@class ZFLConversationInfoController;

@protocol ZFLConversationInfoDelegate <NSObject>
- (void)conversationInfo:(ZFLConversationInfoController *)vc didRequestGroupAction:(uint32_t)opCode arg:(nullable NSString *)arg flag:(BOOL)flag;
- (void)conversationInfo:(ZFLConversationInfoController *)vc didSelectDisappearingSeconds:(uint32_t)seconds;
- (void)conversationInfo:(ZFLConversationInfoController *)vc didToggleChatFlag:(NSString *)flagKey enabled:(BOOL)enabled;
- (void)conversationInfoDidRequestManageLabels:(ZFLConversationInfoController *)vc;
- (void)conversationInfo:(ZFLConversationInfoController *)vc didOpenSharedItem:(NSDictionary *)item;
@end

/// Desktop-parity 1:1 Contact Info & Group Info Drawer (TASK-0024 / TASK-0025).
@interface ZFLConversationInfoController : UITableViewController

@property (nonatomic, weak, nullable) id<ZFLConversationInfoDelegate> delegate;
@property (nonatomic, copy) NSString *dialogId;
@property (nonatomic, copy) NSString *displayName;
@property (nonatomic, copy, nullable) NSString *subtitleText;
@property (nonatomic, copy, nullable) NSString *avatarURL;
@property (nonatomic, assign, getter=isGroup) BOOL group;
@property (nonatomic, assign, getter=isSelfAdmin) BOOL selfAdmin;
@property (nonatomic, assign, getter=isGroupLocked) BOOL groupLocked;
@property (nonatomic, assign, getter=isAnnouncementOnly) BOOL announcementOnly;
@property (nonatomic, copy, nullable) NSString *groupDescription;
@property (nonatomic, copy, nullable) NSString *inviteLink;
@property (nonatomic, assign) uint32_t ephemeralSeconds;
@property (nonatomic, assign) BOOL isMuted;
@property (nonatomic, assign) BOOL isLockedChat;
@property (nonatomic, assign) BOOL isBlocked;
@property (nonatomic, assign) BOOL isFavorite;
@property (nonatomic, copy) NSArray<NSDictionary *> *participants; // [{"jid": ..., "name": ..., "is_admin": YES, "is_super_admin": NO}]
@property (nonatomic, copy) NSArray<NSDictionary *> *commonGroups; // [{"jid": ..., "title": ...}]
@property (nonatomic, copy) NSArray<NSDictionary *> *sharedMedia;  // [{"title": ..., "kind": "media"|"doc"|"link", "url": ..., "path": ...}]

@end

NS_ASSUME_NONNULL_END
