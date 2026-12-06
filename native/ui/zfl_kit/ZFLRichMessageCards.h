#import <UIKit/UIKit.h>

NS_ASSUME_NONNULL_BEGIN

@protocol ZFLRichCardActionDelegate <NSObject>
@optional
- (void)richCardDidTapPollOption:(NSString *)optionName messageId:(NSString *)messageId;
- (void)richCardDidTapInteractiveButton:(NSString *)buttonId title:(NSString *)title messageId:(NSString *)messageId;
- (void)richCardDidTapLocationLat:(double)lat lon:(double)lon title:(nullable NSString *)title;
- (void)richCardDidTapContactVCard:(NSDictionary *)vcard;
- (void)richCardDidTapLinkURL:(NSURL *)url;
- (void)richCardDidTapPlayVoiceMessageId:(NSString *)messageId;
- (void)richCardDidTapCycleVoiceSpeedForMessageId:(NSString *)messageId;
- (void)richCardDidTapOpenMediaItemAtIndex:(NSUInteger)index messageId:(NSString *)messageId;
- (void)richCardDidTapOpenDocumentMessageId:(NSString *)messageId;
@end

/// Interactive rich UIKit card views hosted inside ZFLMessageBubbleCell.customRichCardView
/// for Polls, Locations, Contacts/vCard, Interactive Buttons, Link Previews, Albums, Docs, and PTT Voice.
@interface ZFLRichMessageCards : NSObject

+ (nullable UIView *)cardViewForRichPayload:(nullable NSDictionary *)rich
                                  messageId:(NSString *)messageId
                                   outgoing:(BOOL)outgoing
                                   maxWidth:(CGFloat)maxWidth
                                   delegate:(nullable id<ZFLRichCardActionDelegate>)delegate;

+ (UIView *)albumMosaicViewForImages:(NSArray<UIImage *> *)images
                          totalCount:(NSUInteger)totalCount
                           messageId:(NSString *)messageId
                            maxWidth:(CGFloat)maxWidth
                            delegate:(nullable id<ZFLRichCardActionDelegate>)delegate;

+ (UIView *)pttWaveformCardWithSamples:(nullable NSArray<NSNumber *> *)samples
                              duration:(NSTimeInterval)duration
                               playing:(BOOL)playing
                             speedRate:(float)speedRate
                              progress:(float)progress
                             messageId:(NSString *)messageId
                              outgoing:(BOOL)outgoing
                              maxWidth:(CGFloat)maxWidth
                              delegate:(nullable id<ZFLRichCardActionDelegate>)delegate;

+ (UIView *)documentCardWithFilename:(NSString *)filename
                                size:(uint64_t)byteSize
                           pageCount:(NSUInteger)pageCount
                           messageId:(NSString *)messageId
                            outgoing:(BOOL)outgoing
                            maxWidth:(CGFloat)maxWidth
                            delegate:(nullable id<ZFLRichCardActionDelegate>)delegate;

@end

NS_ASSUME_NONNULL_END
