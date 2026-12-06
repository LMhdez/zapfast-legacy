#import <UIKit/UIKit.h>
#import "ZFLDesignTokens.h"
#import "ZFLIcons.h"

NS_ASSUME_NONNULL_BEGIN

@interface ZFLMessageBubbleViewModel : NSObject

@property (nonatomic, copy) NSString *messageId;
@property (nonatomic, assign, getter=isOutgoing) BOOL outgoing;
@property (nonatomic, assign) BOOL showSenderHeader;
@property (nonatomic, copy, nullable) NSString *senderName;
@property (nonatomic, strong, nullable) UIColor *senderColor;
@property (nonatomic, assign, getter=isForwarded) BOOL forwarded;
@property (nonatomic, copy, nullable) NSString *quotedAuthor;
@property (nonatomic, copy, nullable) NSString *quotedPreview;
@property (nonatomic, copy) NSString *bodyText;
@property (nonatomic, copy, nullable) NSArray<NSDictionary *> *markupSpans;
@property (nonatomic, assign, getter=isRTL) BOOL rtl;
@property (nonatomic, assign, getter=isEdited) BOOL edited;
@property (nonatomic, assign, getter=isPinned) BOOL pinned;
@property (nonatomic, assign, getter=isStarred) BOOL starred;
@property (nonatomic, copy) NSString *timestampText;
@property (nonatomic, assign) ZFLReceiptVisualState receiptState;
@property (nonatomic, copy, nullable) NSArray<NSDictionary *> *reactionChips; // [{"emoji": "❤️", "count": 2, "mine": YES}]
@property (nonatomic, strong, nullable) UIView *customRichCardView;
@property (nonatomic, assign) BOOL selectionMode;
@property (nonatomic, assign) BOOL selected;

@end

@class ZFLMessageBubbleCell;

@protocol ZFLMessageBubbleCellDelegate <NSObject>
- (void)messageBubbleCell:(ZFLMessageBubbleCell *)cell didTapReactionEmoji:(NSString *)emoji;
- (void)messageBubbleCell:(ZFLMessageBubbleCell *)cell didActivateLink:(NSURL *)url;
- (void)messageBubbleCellDidTapQuote:(ZFLMessageBubbleCell *)cell;
@end

/// Structured native UIKit message cell replacing Ninegram's 90-line single-label NGMessageCell
/// and ZFLDisplayText concatenation (TASK-0013 / DEF-0053 / DEF-0054).
@interface ZFLMessageBubbleCell : UITableViewCell <UITextViewDelegate>

@property (nonatomic, weak, nullable) id<ZFLMessageBubbleCellDelegate> delegate;
- (void)configureWithViewModel:(ZFLMessageBubbleViewModel *)vm;
+ (CGFloat)estimatedHeightForViewModel:(ZFLMessageBubbleViewModel *)vm width:(CGFloat)width;

@end

NS_ASSUME_NONNULL_END
