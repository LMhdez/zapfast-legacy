#import "ZFLRichMessageCards.h"
#import "ZFLCoreBridge.h"
#import "ZFLDesignTokens.h"
#import <CommonCrypto/CommonDigest.h>
#import <objc/runtime.h>

static NSString *ZFLPollOptionSha256Hex(NSString *name) {
    NSData *d = [name dataUsingEncoding:NSUTF8StringEncoding];
    if (!d.length) return @"";
    unsigned char digest[CC_SHA256_DIGEST_LENGTH];
    CC_SHA256(d.bytes, (CC_LONG)d.length, digest);
    NSMutableString *hex = [NSMutableString stringWithCapacity:CC_SHA256_DIGEST_LENGTH * 2];
    for (int i = 0; i < CC_SHA256_DIGEST_LENGTH; i++) {
        [hex appendFormat:@"%02x", digest[i]];
    }
    return [hex copy];
}

@interface ZFLActionBinder : NSObject
@property (nonatomic, copy) dispatch_block_t block;
- (void)invoke:(id)sender;
@end

@implementation ZFLActionBinder
- (void)invoke:(id)sender {
    (void)sender;
    if (self.block) self.block();
}
@end

static const char kZFLControlBinderKey = 0;
static const char kZFLTapBinderKey = 0;

static void ZFLBindControlBlock(UIControl *control, dispatch_block_t block) {
    ZFLActionBinder *binder = [[ZFLActionBinder alloc] init];
    binder.block = block;
    [control addTarget:binder action:@selector(invoke:) forControlEvents:UIControlEventTouchUpInside];
    objc_setAssociatedObject(control, &kZFLControlBinderKey, binder, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
}

static void ZFLBindTapBlock(UIView *view, dispatch_block_t block) {
    ZFLActionBinder *binder = [[ZFLActionBinder alloc] init];
    binder.block = block;
    UITapGestureRecognizer *tap = [[UITapGestureRecognizer alloc] initWithTarget:binder action:@selector(invoke:)];
    [view addGestureRecognizer:tap];
    objc_setAssociatedObject(view, &kZFLTapBinderKey, binder, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
}

@interface ZFLWaveformBarsView : UIView
@property (nonatomic, copy) NSArray<NSNumber *> *samples;
@property (nonatomic, assign) float progress;
@property (nonatomic, strong) UIColor *activeColor;
@property (nonatomic, strong) UIColor *trackColor;
@end

@implementation ZFLWaveformBarsView
- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        self.opaque = NO;
        self.backgroundColor = [UIColor clearColor];
    }
    return self;
}
- (void)drawRect:(CGRect)rect {
    (void)rect;
    NSUInteger count = 48;
    CGFloat w = CGRectGetWidth(self.bounds);
    CGFloat h = CGRectGetHeight(self.bounds);
    if (w <= 0.0 || h <= 0.0) return;
    CGFloat step = w / (CGFloat)count;
    CGFloat barW = MAX(1.5, step * 0.58);
    NSUInteger playedBars = (NSUInteger)floorf(MAX(0.0f, MIN(1.0f, self.progress)) * (float)count);
    for (NSUInteger i = 0; i < count; i++) {
        float amp = 0.25f;
        if (self.samples.count > 0) {
            NSUInteger si = (i * self.samples.count) / count;
            amp = MAX(0.12f, MIN(1.0f, [self.samples[si] floatValue]));
        } else {
            amp = 0.22f + 0.65f * fabsf(sinf((float)i * 0.45f));
        }
        CGFloat bh = MAX(3.0, h * amp);
        CGFloat bx = (CGFloat)i * step;
        CGFloat by = (h - bh) * 0.5;
        [(i < playedBars ? self.activeColor : self.trackColor) setFill];
        [[UIBezierPath bezierPathWithRoundedRect:CGRectMake(bx, by, barW, bh) cornerRadius:barW * 0.5] fill];
    }
}
@end

@implementation ZFLRichMessageCards

+ (nullable UIView *)cardViewForRichPayload:(nullable NSDictionary *)rich
                                  messageId:(NSString *)messageId
                                   outgoing:(BOOL)outgoing
                                   maxWidth:(CGFloat)maxWidth
                                   delegate:(nullable id<ZFLRichCardActionDelegate>)delegate {
    if (![rich isKindOfClass:[NSDictionary class]]) return nil;
    NSString *kind = [rich[@"kind"] isKindOfClass:[NSString class]] ? rich[@"kind"] : @"";
    if (!kind.length) return nil;

    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    UIColor *fg = nil, *sec = nil, *dim = nil, *lnk = nil, *rd = nil;
    [p contrastAdjustedColorsForOutgoing:outgoing textColor:&fg secondaryColor:&sec dimColor:&dim linkColor:&lnk readColor:&rd];
    CGFloat width = MAX(180.0, MIN(maxWidth, ZFLMetricCardWidth));

    if ([kind isEqualToString:@"poll"]) {
        NSString *title = [rich[@"title"] isKindOfClass:[NSString class]] ? rich[@"title"] :
            ([rich[@"question"] isKindOfClass:[NSString class]] ? rich[@"question"] : @"Poll");
        NSArray *opts = [rich[@"options"] isKindOfClass:[NSArray class]] ? rich[@"options"] : @[];
        NSDictionary *votes = [rich[@"votes"] isKindOfClass:[NSDictionary class]] ? rich[@"votes"] : @{};
        UIView *card = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 40.0)];
        card.backgroundColor = p.surfaceColor;
        card.layer.cornerRadius = 10.0;
        card.layer.borderWidth = 1.0;
        card.layer.borderColor = p.outlineColor.CGColor;

        CGFloat y = 8.0;
        UILabel *qLbl = [[UILabel alloc] initWithFrame:CGRectMake(10.0, y, width - 20.0, 20.0)];
        qLbl.font = [UIFont systemFontOfSize:13.5 weight:UIFontWeightSemibold];
        qLbl.textColor = p.textColor;
        qLbl.numberOfLines = 2;
        qLbl.text = [NSString stringWithFormat:@"Poll · %@", title];
        CGSize qFit = [qLbl sizeThatFits:CGSizeMake(width - 20.0, 80.0)];
        qLbl.frame = CGRectMake(10.0, y, width - 20.0, MAX(18.0, qFit.height));
        [card addSubview:qLbl];
        y += CGRectGetHeight(qLbl.frame) + 6.0;

        NSMutableArray<NSDictionary *> *normOpts = [NSMutableArray arrayWithCapacity:opts.count];
        NSUInteger totalVotes = 0;
        for (id rawOpt in opts) {
            NSString *oname = nil;
            NSString *ohash = nil;
            NSNumber *directVotes = nil;
            if ([rawOpt isKindOfClass:[NSDictionary class]]) {
                NSDictionary *od = (NSDictionary *)rawOpt;
                oname = [od[@"name"] isKindOfClass:[NSString class]] ? od[@"name"] : @"Option";
                if ([od[@"sha256_hex"] isKindOfClass:[NSString class]] && [od[@"sha256_hex"] length]) {
                    ohash = od[@"sha256_hex"];
                } else if ([od[@"hash"] isKindOfClass:[NSString class]] && [od[@"hash"] length]) {
                    ohash = od[@"hash"];
                }
                if ([od[@"votes"] isKindOfClass:[NSNumber class]]) directVotes = od[@"votes"];
            } else if ([rawOpt isKindOfClass:[NSString class]]) {
                oname = (NSString *)rawOpt;
            } else {
                continue;
            }
            if (!ohash.length && oname.length) ohash = ZFLPollOptionSha256Hex(oname);
            NSNumber *vc = directVotes;
            if (!vc && ohash.length && [votes[ohash] isKindOfClass:[NSNumber class]]) vc = votes[ohash];
            if (!vc && oname.length) {
                NSString *computed = ZFLPollOptionSha256Hex(oname);
                if (computed.length && [votes[computed] isKindOfClass:[NSNumber class]]) vc = votes[computed];
            }
            if (!vc && oname.length && [votes[oname] isKindOfClass:[NSNumber class]]) vc = votes[oname];
            if (!vc) vc = @0;
            totalVotes += vc.unsignedIntegerValue;
            [normOpts addObject:@{@"name": oname ?: @"Option", @"votes": vc}];
        }
        for (NSDictionary *opt in normOpts) {
            NSString *oname = opt[@"name"];
            NSNumber *vc = opt[@"votes"];
            CGFloat ratio = totalVotes > 0 ? ((CGFloat)vc.unsignedIntegerValue / (CGFloat)totalVotes) : 0.0;
            UIButton *btn = [UIButton buttonWithType:UIButtonTypeCustom];
            btn.frame = CGRectMake(10.0, y, width - 20.0, 32.0);
            btn.backgroundColor = p.panelColor;
            btn.layer.cornerRadius = 7.0;
            btn.layer.borderWidth = 1.0;
            btn.layer.borderColor = p.outlineColor.CGColor;
            btn.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
            btn.contentEdgeInsets = UIEdgeInsetsMake(0, 10, 0, 10);
            NSString *label = vc.unsignedIntegerValue > 0 ? [NSString stringWithFormat:@"%@ (%lu)", oname, (unsigned long)vc.unsignedIntegerValue] : oname;
            [btn setTitle:label forState:UIControlStateNormal];
            [btn setTitleColor:p.textColor forState:UIControlStateNormal];
            btn.titleLabel.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightMedium];
            if (ratio > 0.0) {
                UIView *bar = [[UIView alloc] initWithFrame:CGRectMake(0, 0, (width - 20.0) * ratio, 32.0)];
                bar.backgroundColor = [p.accentColor colorWithAlphaComponent:0.22];
                bar.userInteractionEnabled = NO;
                bar.layer.cornerRadius = 7.0;
                [btn insertSubview:bar atIndex:0];
            }
            __weak id<ZFLRichCardActionDelegate> wd = delegate;
            NSString *mid = [messageId copy];
            NSString *optCopy = [oname copy];
            ZFLBindControlBlock(btn, ^{
                if ([wd respondsToSelector:@selector(richCardDidTapPollOption:messageId:)]) {
                    [wd richCardDidTapPollOption:optCopy messageId:mid];
                }
            });
            [card addSubview:btn];
            y += 37.0;
        }
        card.frame = CGRectMake(0, 0, width, y + 4.0);
        return card;
    }

    if ([kind isEqualToString:@"location"]) {
        double lat = [rich[@"lat"] doubleValue];
        double lon = [rich[@"lon"] doubleValue];
        NSString *name = [rich[@"name"] isKindOfClass:[NSString class]] ? rich[@"name"] : @"Shared Location";
        UIView *card = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 68.0)];
        card.backgroundColor = p.surfaceColor;
        card.layer.cornerRadius = 10.0;
        card.layer.borderWidth = 1.0;
        card.layer.borderColor = p.outlineColor.CGColor;

        UILabel *t = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 8.0, width - 20.0, 18.0)];
        t.font = [UIFont systemFontOfSize:13.5 weight:UIFontWeightSemibold];
        t.textColor = p.textColor;
        t.text = name.length ? name : @"Shared Location";
        [card addSubview:t];

        UILabel *c = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 28.0, width - 20.0, 16.0)];
        c.font = p.monospaceFont;
        c.textColor = p.secondaryColor;
        c.text = [NSString stringWithFormat:@"%.5f, %.5f", lat, lon];
        [card addSubview:c];

        UILabel *act = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 46.0, width - 20.0, 16.0)];
        act.font = [UIFont systemFontOfSize:12.0 weight:UIFontWeightMedium];
        act.textColor = p.linkColor;
        act.text = @"Open in Maps ↗";
        [card addSubview:act];

        __weak id<ZFLRichCardActionDelegate> wd = delegate;
        NSString *titleCopy = [name copy];
        ZFLBindTapBlock(card, ^{
            if ([wd respondsToSelector:@selector(richCardDidTapLocationLat:lon:title:)]) {
                [wd richCardDidTapLocationLat:lat lon:lon title:titleCopy];
            }
        });
        return card;
    }

    if ([kind isEqualToString:@"contact"] || [kind isEqualToString:@"vcard"]) {
        NSString *vcardRaw = [rich[@"vcard"] isKindOfClass:[NSString class]] ? rich[@"vcard"] : nil;
        NSDictionary *parsed = vcardRaw.length ? [ZFLCoreBridge parseVCard:vcardRaw] : nil;
        NSString *fn = [parsed[@"full_name"] isKindOfClass:[NSString class]] ? parsed[@"full_name"] : ([rich[@"display_name"] isKindOfClass:[NSString class]] ? rich[@"display_name"] : @"Contact");
        NSArray *phones = [parsed[@"phones"] isKindOfClass:[NSArray class]] ? parsed[@"phones"] : @[];
        NSString *sub = phones.count ? [phones componentsJoinedByString:@", "] : ([parsed[@"org"] isKindOfClass:[NSString class]] ? parsed[@"org"] : @"vCard Contact");

        UIView *card = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 58.0)];
        card.backgroundColor = p.surfaceColor;
        card.layer.cornerRadius = 10.0;
        card.layer.borderWidth = 1.0;
        card.layer.borderColor = p.outlineColor.CGColor;

        UILabel *fnLbl = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 8.0, width - 20.0, 19.0)];
        fnLbl.font = [UIFont systemFontOfSize:13.5 weight:UIFontWeightSemibold];
        fnLbl.textColor = p.textColor;
        fnLbl.text = [NSString stringWithFormat:@"Contact · %@", fn];
        [card addSubview:fnLbl];

        UILabel *subLbl = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 30.0, width - 20.0, 18.0)];
        subLbl.font = [UIFont systemFontOfSize:12.0];
        subLbl.textColor = p.secondaryColor;
        subLbl.text = sub;
        [card addSubview:subLbl];

        __weak id<ZFLRichCardActionDelegate> wd = delegate;
        NSDictionary *payload = parsed ?: rich;
        ZFLBindTapBlock(card, ^{
            if ([wd respondsToSelector:@selector(richCardDidTapContactVCard:)]) {
                [wd richCardDidTapContactVCard:payload];
            }
        });
        return card;
    }

    if ([kind hasPrefix:@"interactive"]) {
        NSArray *btns = [rich[@"buttons"] isKindOfClass:[NSArray class]] ? rich[@"buttons"] : @[];
        if (!btns.count) return nil;
        UIView *card = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 40.0)];
        card.backgroundColor = [UIColor clearColor];
        CGFloat y = 2.0;
        for (id b in btns) {
            NSString *bid = [b isKindOfClass:[NSDictionary class]] && [b[@"id"] isKindOfClass:[NSString class]] ? b[@"id"] : @"btn";
            NSString *btitle = [b isKindOfClass:[NSDictionary class]]
                ? ([b[@"title"] isKindOfClass:[NSString class]] ? b[@"title"] : ([b[@"label"] isKindOfClass:[NSString class]] ? b[@"label"] : @"Action"))
                : ([b isKindOfClass:[NSString class]] ? b : @"Action");
            UIButton *btn = [UIButton buttonWithType:UIButtonTypeSystem];
            btn.frame = CGRectMake(0.0, y, width, 32.0);
            btn.backgroundColor = p.surfaceColor;
            btn.layer.cornerRadius = 8.0;
            btn.layer.borderWidth = 1.0;
            btn.layer.borderColor = p.outlineColor.CGColor;
            [btn setTitle:btitle forState:UIControlStateNormal];
            [btn setTitleColor:p.accentColor forState:UIControlStateNormal];
            btn.titleLabel.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightSemibold];
            __weak id<ZFLRichCardActionDelegate> wd = delegate;
            NSString *mid = [messageId copy];
            ZFLBindControlBlock(btn, ^{
                if ([wd respondsToSelector:@selector(richCardDidTapInteractiveButton:title:messageId:)]) {
                    [wd richCardDidTapInteractiveButton:bid title:btitle messageId:mid];
                }
            });
            [card addSubview:btn];
            y += 36.0;
        }
        card.frame = CGRectMake(0, 0, width, y);
        return card;
    }

    if ([kind isEqualToString:@"link_preview"]) {
        NSString *urlStr = [rich[@"url"] isKindOfClass:[NSString class]] ? rich[@"url"] : @"";
        NSString *title = [rich[@"title"] isKindOfClass:[NSString class]] ? rich[@"title"] : urlStr;
        NSString *desc = [rich[@"description"] isKindOfClass:[NSString class]] ? rich[@"description"] : urlStr;
        UIView *card = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 60.0)];
        card.backgroundColor = p.surfaceColor;
        card.layer.cornerRadius = 8.0;
        UIView *bar = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 3.0, 60.0)];
        bar.backgroundColor = p.accentColor;
        [card addSubview:bar];

        UILabel *tl = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 6.0, width - 16.0, 18.0)];
        tl.font = [UIFont systemFontOfSize:12.5 weight:UIFontWeightSemibold];
        tl.textColor = p.textColor;
        tl.text = title;
        [card addSubview:tl];

        UILabel *dl = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 26.0, width - 16.0, 28.0)];
        dl.font = [UIFont systemFontOfSize:11.5];
        dl.textColor = p.secondaryColor;
        dl.numberOfLines = 2;
        dl.text = desc;
        [card addSubview:dl];

        NSURL *parsedURL = urlStr.length ? [NSURL URLWithString:urlStr] : nil;
        if (parsedURL) {
            __weak id<ZFLRichCardActionDelegate> wd = delegate;
            ZFLBindTapBlock(card, ^{
                if ([wd respondsToSelector:@selector(richCardDidTapLinkURL:)]) {
                    [wd richCardDidTapLinkURL:parsedURL];
                }
            });
        }
        return card;
    }

    if ([kind isEqualToString:@"protected_view_once"]) {
        UIView *card = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 36.0)];
        card.backgroundColor = p.surfaceColor;
        card.layer.cornerRadius = 8.0;
        UILabel *lbl = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 8.0, width - 20.0, 20.0)];
        lbl.font = [UIFont systemFontOfSize:12.5 weight:UIFontWeightMedium];
        lbl.textColor = sec;
        lbl.text = @"View-once media · Protected";
        [card addSubview:lbl];
        return card;
    }
    (void)fg; (void)dim; (void)lnk; (void)rd;
    return nil;
}

+ (UIView *)albumMosaicViewForImages:(NSArray<UIImage *> *)images
                          totalCount:(NSUInteger)totalCount
                           messageId:(NSString *)messageId
                            maxWidth:(CGFloat)maxWidth
                            delegate:(nullable id<ZFLRichCardActionDelegate>)delegate {
    CGFloat width = MAX(180.0, MIN(maxWidth, ZFLMetricCardWidth));
    CGFloat height = width * (totalCount == 2 ? 0.60 : 0.90);
    UIView *container = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, height)];
    container.backgroundColor = [UIColor clearColor];
    NSDictionary *layout = [ZFLCoreBridge layoutAlbum:@{@"count": @(MAX(1, totalCount))}];
    NSArray *tiles = [layout[@"tiles"] isKindOfClass:[NSArray class]] ? layout[@"tiles"] : @[];
    NSUInteger overflow = [layout[@"overflow_count"] unsignedIntegerValue];
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;

    for (NSUInteger i = 0; i < tiles.count; i++) {
        NSDictionary *tr = tiles[i];
        CGRect f = CGRectMake([tr[@"x"] doubleValue] * width,
                              [tr[@"y"] doubleValue] * height,
                              [tr[@"w"] doubleValue] * width,
                              [tr[@"h"] doubleValue] * height);
        UIImageView *iv = [[UIImageView alloc] initWithFrame:f];
        iv.contentMode = UIViewContentModeScaleAspectFill;
        iv.clipsToBounds = YES;
        iv.layer.cornerRadius = 6.0;
        iv.backgroundColor = p.surfaceColor;
        iv.userInteractionEnabled = YES;
        if (i < images.count) iv.image = images[i];
        __weak id<ZFLRichCardActionDelegate> wd = delegate;
        NSString *mid = [messageId copy];
        ZFLBindTapBlock(iv, ^{
            if ([wd respondsToSelector:@selector(richCardDidTapOpenMediaItemAtIndex:messageId:)]) {
                [wd richCardDidTapOpenMediaItemAtIndex:i messageId:mid];
            }
        });
        [container addSubview:iv];
        if (i == 3 && overflow > 0) {
            UILabel *ov = [[UILabel alloc] initWithFrame:iv.bounds];
            ov.backgroundColor = [[UIColor blackColor] colorWithAlphaComponent:0.55];
            ov.textColor = [UIColor whiteColor];
            ov.font = [UIFont systemFontOfSize:22.0 weight:UIFontWeightBold];
            ov.textAlignment = NSTextAlignmentCenter;
            ov.text = [NSString stringWithFormat:@"+%lu", (unsigned long)overflow];
            [iv addSubview:ov];
        }
    }
    return container;
}

+ (UIView *)pttWaveformCardWithSamples:(nullable NSArray<NSNumber *> *)samples
                              duration:(NSTimeInterval)duration
                               playing:(BOOL)playing
                             speedRate:(float)speedRate
                              progress:(float)progress
                             messageId:(NSString *)messageId
                              outgoing:(BOOL)outgoing
                              maxWidth:(CGFloat)maxWidth
                              delegate:(nullable id<ZFLRichCardActionDelegate>)delegate {
    CGFloat width = MAX(200.0, MIN(maxWidth, ZFLMetricCardWidth));
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    UIColor *fg = nil, *sec = nil, *dim = nil, *lnk = nil, *rd = nil;
    [p contrastAdjustedColorsForOutgoing:outgoing textColor:&fg secondaryColor:&sec dimColor:&dim linkColor:&lnk readColor:&rd];

    UIView *card = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 46.0)];
    card.backgroundColor = [UIColor clearColor];

    UIButton *playBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    playBtn.frame = CGRectMake(0.0, 5.0, 36.0, 36.0);
    playBtn.backgroundColor = p.accentColor;
    playBtn.layer.cornerRadius = 18.0;
    [playBtn setTitle:(playing ? @"❚❚" : @"▶") forState:UIControlStateNormal];
    [playBtn setTitleColor:p.onAccentColor forState:UIControlStateNormal];
    playBtn.titleLabel.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightBold];
    playBtn.accessibilityLabel = playing ? @"Pause voice message" : @"Play voice message";
    __weak id<ZFLRichCardActionDelegate> wd = delegate;
    NSString *mid = [messageId copy];
    ZFLBindControlBlock(playBtn, ^{
        if ([wd respondsToSelector:@selector(richCardDidTapPlayVoiceMessageId:)]) {
            [wd richCardDidTapPlayVoiceMessageId:mid];
        }
    });
    [card addSubview:playBtn];

    UIButton *spdBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    spdBtn.frame = CGRectMake(width - 42.0, 10.0, 40.0, 24.0);
    spdBtn.backgroundColor = [p.surfaceColor colorWithAlphaComponent:0.85];
    spdBtn.layer.cornerRadius = 12.0;
    NSString *spdTitle = (speedRate >= 1.9f) ? @"2x" : ((speedRate >= 1.4f) ? @"1.5x" : @"1x");
    [spdBtn setTitle:spdTitle forState:UIControlStateNormal];
    [spdBtn setTitleColor:p.textColor forState:UIControlStateNormal];
    spdBtn.titleLabel.font = [UIFont systemFontOfSize:11.0 weight:UIFontWeightSemibold];
    spdBtn.accessibilityLabel = @"Voice playback speed";
    ZFLBindControlBlock(spdBtn, ^{
        if ([wd respondsToSelector:@selector(richCardDidTapCycleVoiceSpeedForMessageId:)]) {
            [wd richCardDidTapCycleVoiceSpeedForMessageId:mid];
        }
    });
    [card addSubview:spdBtn];

    ZFLWaveformBarsView *wave = [[ZFLWaveformBarsView alloc] initWithFrame:CGRectMake(44.0, 6.0, width - 94.0, 22.0)];
    wave.samples = samples ?: @[];
    wave.progress = progress;
    wave.activeColor = p.accentColor;
    wave.trackColor = [sec colorWithAlphaComponent:0.4];
    [card addSubview:wave];

    UILabel *durLbl = [[UILabel alloc] initWithFrame:CGRectMake(44.0, 30.0, width - 94.0, 14.0)];
    durLbl.font = [UIFont systemFontOfSize:10.5];
    durLbl.textColor = dim;
    int mins = (int)duration / 60;
    int secs = (int)duration % 60;
    durLbl.text = [NSString stringWithFormat:@"%d:%02d", mins, secs];
    [card addSubview:durLbl];

    return card;
}

+ (UIView *)documentCardWithFilename:(NSString *)filename
                                size:(uint64_t)byteSize
                           pageCount:(NSUInteger)pageCount
                           messageId:(NSString *)messageId
                            outgoing:(BOOL)outgoing
                            maxWidth:(CGFloat)maxWidth
                            delegate:(nullable id<ZFLRichCardActionDelegate>)delegate {
    (void)outgoing;
    CGFloat width = MAX(180.0, MIN(maxWidth, ZFLMetricCardWidth));
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    UIView *card = [[UIView alloc] initWithFrame:CGRectMake(0, 0, width, 54.0)];
    card.backgroundColor = p.surfaceColor;
    card.layer.cornerRadius = 9.0;
    card.layer.borderWidth = 1.0;
    card.layer.borderColor = p.outlineColor.CGColor;

    UILabel *nameLbl = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 7.0, width - 20.0, 20.0)];
    nameLbl.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightSemibold];
    nameLbl.textColor = p.textColor;
    nameLbl.lineBreakMode = NSLineBreakByTruncatingMiddle;
    nameLbl.text = filename.length ? filename : @"Document";
    [card addSubview:nameLbl];

    NSString *sizeStr = [NSByteCountFormatter stringFromByteCount:(long long)byteSize countStyle:NSByteCountFormatterCountStyleFile];
    NSString *meta = pageCount > 0 ? [NSString stringWithFormat:@"%lu pages · %@", (unsigned long)pageCount, sizeStr] : sizeStr;
    UILabel *metaLbl = [[UILabel alloc] initWithFrame:CGRectMake(10.0, 28.0, width - 20.0, 18.0)];
    metaLbl.font = [UIFont systemFontOfSize:11.5];
    metaLbl.textColor = p.secondaryColor;
    metaLbl.text = meta;
    [card addSubview:metaLbl];

    __weak id<ZFLRichCardActionDelegate> wd = delegate;
    NSString *mid = [messageId copy];
    ZFLBindTapBlock(card, ^{
        if ([wd respondsToSelector:@selector(richCardDidTapOpenDocumentMessageId:)]) {
            [wd richCardDidTapOpenDocumentMessageId:mid];
        }
    });
    return card;
}

@end
