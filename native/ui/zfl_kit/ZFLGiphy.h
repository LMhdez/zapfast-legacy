#import <UIKit/UIKit.h>

@interface ZFLGiphyRequest : NSObject
+ (instancetype)catalogWithKey:(NSString *)key query:(NSString *)query offset:(uint32_t)offset
                    completion:(void (^)(NSDictionary *page, NSString *error))completion;
+ (instancetype)videoWithURL:(NSString *)url size:(uint64_t)size
                  completion:(void (^)(NSURL *file, NSString *error))completion;
- (void)cancel;
@end

@interface ZFLGifPreview : UIViewController
- (instancetype)initWithFile:(NSURL *)file title:(NSString *)title;
@property(nonatomic,copy) void (^sendFile)(NSURL *);
- (void)stopPreview;
@end

NSString *ZFLReadGiphyKey(void);
BOOL ZFLWriteGiphyKey(NSString *key);
