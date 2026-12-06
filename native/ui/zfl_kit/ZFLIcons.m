#import "ZFLIcons.h"

@implementation ZFLIcons

+ (UIImage *)imageForIcon:(ZFLIconKind)kind size:(CGFloat)size color:(UIColor *)color {
    CGSize sz = CGSizeMake(size, size);
    UIGraphicsBeginImageContextWithOptions(sz, NO, 0.0);
    CGContextRef ctx = UIGraphicsGetCurrentContext();
    CGContextSetStrokeColorWithColor(ctx, color.CGColor);
    CGContextSetFillColorWithColor(ctx, color.CGColor);
    CGFloat lw = fmax(1.4, size * 0.085);
    CGContextSetLineWidth(ctx, lw);
    CGContextSetLineCap(ctx, kCGLineCapRound);
    CGContextSetLineJoin(ctx, kCGLineJoinRound);

    CGFloat s = size / 24.0;

    switch (kind) {
        case ZFLIconChats: {
            UIBezierPath *p = [UIBezierPath bezierPathWithRoundedRect:CGRectMake(3 * s, 4 * s, 18 * s, 14 * s) cornerRadius:4 * s];
            [p moveToPoint:CGPointMake(6 * s, 18 * s)];
            [p addLineToPoint:CGPointMake(4 * s, 21 * s)];
            [p addLineToPoint:CGPointMake(10 * s, 18 * s)];
            p.lineWidth = lw;
            [p stroke];
            break;
        }
        case ZFLIconCalls:
        case ZFLIconPhone: {
            UIBezierPath *p = [UIBezierPath bezierPath];
            [p moveToPoint:CGPointMake(6.5 * s, 4.5 * s)];
            [p addLineToPoint:CGPointMake(9.5 * s, 4.5 * s)];
            [p addLineToPoint:CGPointMake(11 * s, 8.5 * s)];
            [p addLineToPoint:CGPointMake(8.5 * s, 10.5 * s)];
            [p addCurveToPoint:CGPointMake(13.5 * s, 15.5 * s) controlPoint1:CGPointMake(9.5 * s, 13 * s) controlPoint2:CGPointMake(11 * s, 14.5 * s)];
            [p addLineToPoint:CGPointMake(15.5 * s, 13 * s)];
            [p addLineToPoint:CGPointMake(19.5 * s, 14.5 * s)];
            [p addLineToPoint:CGPointMake(19.5 * s, 18.5 * s)];
            [p addCurveToPoint:CGPointMake(6.5 * s, 4.5 * s) controlPoint1:CGPointMake(12 * s, 20 * s) controlPoint2:CGPointMake(5 * s, 12 * s)];
            p.lineWidth = lw;
            [p stroke];
            break;
        }
        case ZFLIconStarred: {
            UIBezierPath *p = [UIBezierPath bezierPath];
            CGPoint c = CGPointMake(12 * s, 12 * s);
            for (int i = 0; i < 10; i++) {
                CGFloat r = (i % 2 == 0) ? 9.5 * s : 4.2 * s;
                CGFloat a = -M_PI_2 + i * M_PI / 5.0;
                CGPoint pt = CGPointMake(c.x + r * cos(a), c.y + r * sin(a));
                if (i == 0) [p moveToPoint:pt]; else [p addLineToPoint:pt];
            }
            [p closePath];
            p.lineWidth = lw;
            [p stroke];
            break;
        }
        case ZFLIconArchived: {
            UIBezierPath *box = [UIBezierPath bezierPathWithRoundedRect:CGRectMake(3 * s, 4 * s, 18 * s, 4 * s) cornerRadius:1.2 * s];
            box.lineWidth = lw;
            [box stroke];
            UIBezierPath *body = [UIBezierPath bezierPathWithRect:CGRectMake(4.5 * s, 8 * s, 15 * s, 12 * s)];
            body.lineWidth = lw;
            [body stroke];
            [ [UIBezierPath bezierPathWithRoundedRect:CGRectMake(9.5 * s, 12 * s, 5 * s, 1.8 * s) cornerRadius:0.9 * s] fill];
            break;
        }
        case ZFLIconLocked: {
            UIBezierPath *shackle = [UIBezierPath bezierPathWithArcCenter:CGPointMake(12 * s, 9 * s) radius:4 * s startAngle:M_PI endAngle:0 clockwise:YES];
            shackle.lineWidth = lw;
            [shackle stroke];
            UIBezierPath *body = [UIBezierPath bezierPathWithRoundedRect:CGRectMake(5 * s, 10 * s, 14 * s, 10 * s) cornerRadius:2 * s];
            body.lineWidth = lw;
            [body stroke];
            break;
        }
        case ZFLIconSettings: {
            UIBezierPath *outer = [UIBezierPath bezierPathWithOvalInRect:CGRectMake(4.5 * s, 4.5 * s, 15 * s, 15 * s)];
            outer.lineWidth = lw;
            [outer stroke];
            UIBezierPath *inner = [UIBezierPath bezierPathWithOvalInRect:CGRectMake(9 * s, 9 * s, 6 * s, 6 * s)];
            inner.lineWidth = lw;
            [inner stroke];
            break;
        }
        case ZFLIconAccount: {
            UIBezierPath *head = [UIBezierPath bezierPathWithOvalInRect:CGRectMake(8.5 * s, 4.5 * s, 7 * s, 7 * s)];
            head.lineWidth = lw;
            [head stroke];
            UIBezierPath *sh = [UIBezierPath bezierPathWithArcCenter:CGPointMake(12 * s, 21 * s) radius:7 * s startAngle:M_PI endAngle:0 clockwise:YES];
            sh.lineWidth = lw;
            [sh stroke];
            break;
        }
        case ZFLIconSearch: {
            UIBezierPath *circ = [UIBezierPath bezierPathWithOvalInRect:CGRectMake(4 * s, 4 * s, 12 * s, 12 * s)];
            circ.lineWidth = lw;
            [circ stroke];
            UIBezierPath *h = [UIBezierPath bezierPath];
            [h moveToPoint:CGPointMake(14.5 * s, 14.5 * s)];
            [h addLineToPoint:CGPointMake(20 * s, 20 * s)];
            h.lineWidth = lw;
            [h stroke];
            break;
        }
        case ZFLIconCheckSingle: {
            UIBezierPath *p = [UIBezierPath bezierPath];
            [p moveToPoint:CGPointMake(4.5 * s, 13 * s)];
            [p addLineToPoint:CGPointMake(9.5 * s, 18 * s)];
            [p addLineToPoint:CGPointMake(19.5 * s, 7 * s)];
            p.lineWidth = lw;
            [p stroke];
            break;
        }
        case ZFLIconCheckDouble: {
            UIBezierPath *p = [UIBezierPath bezierPath];
            [p moveToPoint:CGPointMake(2.5 * s, 13 * s)];
            [p addLineToPoint:CGPointMake(7 * s, 17.5 * s)];
            [p addLineToPoint:CGPointMake(16 * s, 7 * s)];
            [p moveToPoint:CGPointMake(8.5 * s, 13 * s)];
            [p addLineToPoint:CGPointMake(12.5 * s, 17.5 * s)];
            [p addLineToPoint:CGPointMake(21.5 * s, 7 * s)];
            p.lineWidth = lw;
            [p stroke];
            break;
        }
        case ZFLIconClockPending: {
            UIBezierPath *c = [UIBezierPath bezierPathWithOvalInRect:CGRectMake(4 * s, 4 * s, 16 * s, 16 * s)];
            [c moveToPoint:CGPointMake(12 * s, 8 * s)];
            [c addLineToPoint:CGPointMake(12 * s, 12.5 * s)];
            [c addLineToPoint:CGPointMake(15.5 * s, 14 * s)];
            c.lineWidth = lw;
            [c stroke];
            break;
        }
        case ZFLIconSend: {
            UIBezierPath *p = [UIBezierPath bezierPath];
            [p moveToPoint:CGPointMake(3 * s, 12 * s)];
            [p addLineToPoint:CGPointMake(20 * s, 4 * s)];
            [p addLineToPoint:CGPointMake(15 * s, 20 * s)];
            [p addLineToPoint:CGPointMake(11 * s, 13.5 * s)];
            [p closePath];
            [p fill];
            break;
        }
        case ZFLIconMic: {
            UIBezierPath *cap = [UIBezierPath bezierPathWithRoundedRect:CGRectMake(9 * s, 3 * s, 6 * s, 11 * s) cornerRadius:3 * s];
            cap.lineWidth = lw;
            [cap stroke];
            UIBezierPath *arc = [UIBezierPath bezierPathWithArcCenter:CGPointMake(12 * s, 11 * s) radius:6 * s startAngle:0 endAngle:M_PI clockwise:YES];
            [arc moveToPoint:CGPointMake(12 * s, 17 * s)];
            [arc addLineToPoint:CGPointMake(12 * s, 21 * s)];
            arc.lineWidth = lw;
            [arc stroke];
            break;
        }
        case ZFLIconAttach: {
            UIBezierPath *p = [UIBezierPath bezierPath];
            [p moveToPoint:CGPointMake(12 * s, 5 * s)];
            [p addLineToPoint:CGPointMake(12 * s, 19 * s)];
            [p moveToPoint:CGPointMake(5 * s, 12 * s)];
            [p addLineToPoint:CGPointMake(19 * s, 12 * s)];
            p.lineWidth = lw;
            [p stroke];
            break;
        }
        case ZFLIconVideo: {
            UIBezierPath *box = [UIBezierPath bezierPathWithRoundedRect:CGRectMake(3 * s, 6.5 * s, 13 * s, 11 * s) cornerRadius:2 * s];
            [box moveToPoint:CGPointMake(16 * s, 10 * s)];
            [box addLineToPoint:CGPointMake(21 * s, 7.5 * s)];
            [box addLineToPoint:CGPointMake(21 * s, 16.5 * s)];
            [box addLineToPoint:CGPointMake(16 * s, 14 * s)];
            box.lineWidth = lw;
            [box stroke];
            break;
        }
        case ZFLIconBack: {
            UIBezierPath *p = [UIBezierPath bezierPath];
            [p moveToPoint:CGPointMake(15 * s, 5 * s)];
            [p addLineToPoint:CGPointMake(8 * s, 12 * s)];
            [p addLineToPoint:CGPointMake(15 * s, 19 * s)];
            p.lineWidth = lw;
            [p stroke];
            break;
        }
        case ZFLIconChevronRight: {
            UIBezierPath *p = [UIBezierPath bezierPath];
            [p moveToPoint:CGPointMake(9 * s, 5 * s)];
            [p addLineToPoint:CGPointMake(16 * s, 12 * s)];
            [p addLineToPoint:CGPointMake(9 * s, 19 * s)];
            p.lineWidth = lw;
            [p stroke];
            break;
        }
        default: {
            UIBezierPath *r = [UIBezierPath bezierPathWithRoundedRect:CGRectMake(4 * s, 4 * s, 16 * s, 16 * s) cornerRadius:3 * s];
            r.lineWidth = lw;
            [r stroke];
            break;
        }
    }

    UIImage *img = UIGraphicsGetImageFromCurrentImageContext();
    UIGraphicsEndImageContext();
    return [img imageWithRenderingMode:UIImageRenderingModeAlwaysOriginal];
}

+ (nullable UIImage *)receiptTickImageForState:(ZFLReceiptVisualState)state
                                    normalTint:(UIColor *)normalTint
                                      readTint:(UIColor *)readTint {
    switch (state) {
        case ZFLReceiptVisualNone: return nil;
        case ZFLReceiptVisualPending:
            return [self imageForIcon:ZFLIconClockPending size:14.0 color:normalTint];
        case ZFLReceiptVisualSent:
            return [self imageForIcon:ZFLIconCheckSingle size:14.0 color:normalTint];
        case ZFLReceiptVisualDelivered:
            return [self imageForIcon:ZFLIconCheckDouble size:14.0 color:normalTint];
        case ZFLReceiptVisualRead:
        case ZFLReceiptVisualPlayed:
            return [self imageForIcon:ZFLIconCheckDouble size:14.0 color:readTint];
    }
}

+ (UIImage *)qrCodeImageFromMatrixJSON:(NSArray<NSArray<NSNumber *> *> *)rows
                             dimension:(CGFloat)dimension
                               darkHex:(UIColor *)darkColor
                              lightHex:(UIColor *)lightColor {
    CGSize sz = CGSizeMake(dimension, dimension);
    UIGraphicsBeginImageContextWithOptions(sz, YES, 0.0);
    CGContextRef ctx = UIGraphicsGetCurrentContext();
    CGContextSetFillColorWithColor(ctx, lightColor.CGColor);
    CGContextFillRect(ctx, CGRectMake(0, 0, dimension, dimension));

    NSUInteger n = rows.count;
    if (n > 0) {
        NSUInteger quiet = 4;
        CGFloat module = dimension / (CGFloat)(n + quiet * 2);
        CGContextSetFillColorWithColor(ctx, darkColor.CGColor);
        for (NSUInteger r = 0; r < n; r++) {
            NSArray<NSNumber *> *row = rows[r];
            for (NSUInteger c = 0; c < row.count; c++) {
                if ([row[c] boolValue]) {
                    CGRect rect = CGRectMake((c + quiet) * module, (r + quiet) * module, ceil(module), ceil(module));
                    CGContextFillRect(ctx, rect);
                }
            }
        }
    }
    UIImage *img = UIGraphicsGetImageFromCurrentImageContext();
    UIGraphicsEndImageContext();
    return img;
}

@end
