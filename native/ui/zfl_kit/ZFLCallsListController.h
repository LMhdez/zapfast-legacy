#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@interface ZFLCallHistoryItem : NSObject
@property (nonatomic, copy) NSString *callId;
@property (nonatomic, copy) NSString *peerJid;
@property (nonatomic, copy) NSString *peerName;
@property (nonatomic, copy) NSString *subtitle;
@property (nonatomic, copy) NSString *timestampLabel;
@property (nonatomic, assign, getter=isVideo) BOOL video;
@property (nonatomic, assign, getter=isMissed) BOOL missed;
@property (nonatomic, assign, getter=isIncoming) BOOL incoming;
@property (nonatomic, assign, getter=isCallLink) BOOL callLink;
@end

@class ZFLCallsListController;

@protocol ZFLCallsListDelegate <NSObject>
- (void)callsList:(ZFLCallsListController *)vc didRequestStartCallToPeer:(NSString *)peerJid video:(BOOL)video;
- (void)callsListDidRequestCreateCallLink:(ZFLCallsListController *)vc;
@end

/// Authoritative Calls destination controller for ZFLSplitViewController rail (A14-002 / A14-007 / Calls).
@interface ZFLCallsListController : UIViewController <UITableViewDataSource, UITableViewDelegate, UISearchBarDelegate>

@property (nonatomic, weak, nullable) id<ZFLCallsListDelegate> delegate;

- (void)updateCallItems:(NSArray<ZFLCallHistoryItem *> *)items
          connectionBanner:(nullable NSString *)connectionBanner
                 connected:(BOOL)connected;
- (void)applyTheme;

@end

NS_ASSUME_NONNULL_END
