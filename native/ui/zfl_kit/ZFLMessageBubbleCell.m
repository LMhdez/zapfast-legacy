#import "ZFLMessageBubbleCell.h"

@implementation ZFLMessageBubbleViewModel
@end

@implementation ZFLMessageBubbleCell {
    UIView *_selectionGutterBox;
    UIView *_bubbleContainer;
    CAGradientLayer *_messagesGradient;
    UILabel *_senderLabel;
    UILabel *_forwardedLabel;
    UIView *_quoteBox;
    UIView *_quoteBar;
    UILabel *_quoteAuthorLabel;
    UILabel *_quotePreviewLabel;
    UITextView *_bodyTextView;
    UIView *_richCardHost;
    UILabel *_metaFlagLabel;
    UILabel *_timestampLabel;
    UIImageView *_tickImageView;
    UIView *_reactionsContainer;
    ZFLMessageBubbleViewModel *_vm;
}

- (instancetype)initWithStyle:(UITableViewCellStyle)style reuseIdentifier:(NSString *)reuseIdentifier {
    self = [super initWithStyle:style reuseIdentifier:reuseIdentifier];
    if (self) {
        self.selectionStyle = UITableViewCellSelectionStyleNone;
        self.backgroundColor = [UIColor clearColor];
        self.contentView.backgroundColor = [UIColor clearColor];

        _selectionGutterBox = [[UIView alloc] init];
        _selectionGutterBox.layer.cornerRadius = 4.0;
        _selectionGutterBox.layer.borderWidth = 1.5;
        _selectionGutterBox.hidden = YES;
        [self.contentView addSubview:_selectionGutterBox];

        _bubbleContainer = [[UIView alloc] init];
        _bubbleContainer.clipsToBounds = YES;
        [self.contentView addSubview:_bubbleContainer];

        _messagesGradient = [CAGradientLayer layer];
        _messagesGradient.hidden = YES;
        [_bubbleContainer.layer insertSublayer:_messagesGradient atIndex:0];

        _senderLabel = [[UILabel alloc] init];
        _senderLabel.font = [UIFont systemFontOfSize:12.5 weight:UIFontWeightSemibold];
        [_bubbleContainer addSubview:_senderLabel];

        _forwardedLabel = [[UILabel alloc] init];
        _forwardedLabel.font = [UIFont italicSystemFontOfSize:11.5];
        _forwardedLabel.text = @"Forwarded";
        [_bubbleContainer addSubview:_forwardedLabel];

        _quoteBox = [[UIView alloc] init];
        _quoteBox.layer.cornerRadius = 6.0;
        _quoteBox.clipsToBounds = YES;
        [_bubbleContainer addSubview:_quoteBox];

        _quoteBar = [[UIView alloc] init];
        [_quoteBox addSubview:_quoteBar];

        _quoteAuthorLabel = [[UILabel alloc] init];
        _quoteAuthorLabel.font = [UIFont systemFontOfSize:12.0 weight:UIFontWeightSemibold];
        [_quoteBox addSubview:_quoteAuthorLabel];

        _quotePreviewLabel = [[UILabel alloc] init];
        _quotePreviewLabel.font = [UIFont systemFontOfSize:12.0];
        _quotePreviewLabel.numberOfLines = 2;
        [_quoteBox addSubview:_quotePreviewLabel];

        UITapGestureRecognizer *quoteTap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(handleQuoteTap)];
        [_quoteBox addGestureRecognizer:quoteTap];

        _bodyTextView = [[UITextView alloc] init];
        _bodyTextView.editable = NO;
        _bodyTextView.scrollEnabled = NO;
        _bodyTextView.backgroundColor = [UIColor clearColor];
        _bodyTextView.textContainerInset = UIEdgeInsetsZero;
        _bodyTextView.textContainer.lineFragmentPadding = 0.0;
        _bodyTextView.delegate = self;
        [_bubbleContainer addSubview:_bodyTextView];

        _richCardHost = [[UIView alloc] init];
        _richCardHost.hidden = YES;
        [_bubbleContainer addSubview:_richCardHost];

        _metaFlagLabel = [[UILabel alloc] init];
        [_bubbleContainer addSubview:_metaFlagLabel];

        _timestampLabel = [[UILabel alloc] init];
        _timestampLabel.textAlignment = NSTextAlignmentRight;
        [_bubbleContainer addSubview:_timestampLabel];

        _tickImageView = [[UIImageView alloc] init];
        _tickImageView.contentMode = UIViewContentModeScaleAspectFit;
        [_bubbleContainer addSubview:_tickImageView];

        _reactionsContainer = [[UIView alloc] init];
        _reactionsContainer.hidden = YES;
        [self.contentView addSubview:_reactionsContainer];
    }
    return self;
}

- (void)prepareForReuse {
    [super prepareForReuse];
    for (UIView *sub in _richCardHost.subviews) {
        [sub removeFromSuperview];
    }
    for (UIView *sub in _reactionsContainer.subviews) {
        [sub removeFromSuperview];
    }
    _tickImageView.image = nil;
    _vm = nil;
}

- (void)configureWithViewModel:(ZFLMessageBubbleViewModel *)vm {
    _vm = vm;
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    BOOL outgoing = vm.isOutgoing;

    UIColor *fgText = nil, *fgSecondary = nil, *fgDim = nil, *fgLink = nil, *fgRead = nil;
    [p contrastAdjustedColorsForOutgoing:outgoing
                               textColor:&fgText
                          secondaryColor:&fgSecondary
                                dimColor:&fgDim
                               linkColor:&fgLink
                               readColor:&fgRead];

    _selectionGutterBox.hidden = !vm.selectionMode;
    _selectionGutterBox.layer.borderColor = vm.selected ? p.accentColor.CGColor : p.dimColor.CGColor;
    _selectionGutterBox.backgroundColor = vm.selected ? p.accentColor : [UIColor clearColor];

    CGFloat radius = (p.bubbleStyle == ZFLBubbleStyleMessages) ? 15.0 : 10.0;
    _bubbleContainer.layer.cornerRadius = radius;
    if (p.bubbleStyle == ZFLBubbleStyleMessages && outgoing && p.bubbleOutGradientBottomColor) {
        _messagesGradient.hidden = NO;
        _messagesGradient.colors = @[
            (id)p.bubbleOutColor.CGColor,
            (id)p.bubbleOutGradientBottomColor.CGColor,
        ];
        _bubbleContainer.backgroundColor = p.bubbleOutColor;
    } else {
        _messagesGradient.hidden = YES;
        _bubbleContainer.backgroundColor = outgoing ? p.bubbleOutColor : p.bubbleInColor;
    }

    _senderLabel.hidden = !vm.showSenderHeader || vm.senderName.length == 0;
    _senderLabel.text = vm.senderName ?: @"";
    _senderLabel.textColor = vm.senderColor ?: p.accentColor;

    _forwardedLabel.hidden = !vm.isForwarded;
    _forwardedLabel.textColor = fgSecondary;

    BOOL hasQuote = vm.quotedAuthor.length > 0 || vm.quotedPreview.length > 0;
    _quoteBox.hidden = !hasQuote;
    if (hasQuote) {
        _quoteBox.backgroundColor = [UIColor colorWithWhite:p.isDark ? 1.0 : 0.0 alpha:0.08];
        _quoteBar.backgroundColor = p.accentColor;
        _quoteAuthorLabel.text = vm.quotedAuthor ?: @"";
        _quoteAuthorLabel.textColor = p.accentColor;
        _quotePreviewLabel.text = vm.quotedPreview ?: @"";
        _quotePreviewLabel.textColor = fgSecondary;
    }

    _bodyTextView.attributedText = [self buildAttributedBodyForVM:vm textColor:fgText linkColor:fgLink palette:p];
    _bodyTextView.linkTextAttributes = @{
        NSForegroundColorAttributeName: fgLink,
        NSUnderlineStyleAttributeName: @(NSUnderlineStyleSingle),
    };

    if (vm.customRichCardView) {
        _richCardHost.hidden = NO;
        [_richCardHost addSubview:vm.customRichCardView];
    } else {
        _richCardHost.hidden = YES;
    }

    NSMutableArray<NSString *> *flags = [NSMutableArray array];
    if (vm.isPinned) [flags addObject:@"Pinned"];
    if (vm.isStarred) [flags addObject:@"★"];
    if (vm.isEdited) [flags addObject:@"Edited"];
    _metaFlagLabel.text = [flags componentsJoinedByString:@" · "];
    _metaFlagLabel.hidden = flags.count == 0;
    _metaFlagLabel.font = [p timestampFont];
    _metaFlagLabel.textColor = fgDim;

    // Guard against Unix epoch fallback strings
    NSString *ts = vm.timestampText ?: @"";
    _timestampLabel.text = ([ts isEqualToString:@"01.01.70"] || [ts isEqualToString:@"1970-01-01"]) ? @"" : ts;
    _timestampLabel.font = [p timestampFont];
    _timestampLabel.textColor = fgDim;

    UIImage *tick = outgoing
        ? [ZFLIcons receiptTickImageForState:vm.receiptState normalTint:fgDim readTint:fgRead]
        : nil;
    _tickImageView.image = tick;
    _tickImageView.hidden = (tick == nil);

    [self rebuildReactionsForVM:vm palette:p];
    [self setNeedsLayout];
}

- (NSAttributedString *)buildAttributedBodyForVM:(ZFLMessageBubbleViewModel *)vm
                                       textColor:(UIColor *)fgText
                                       linkColor:(UIColor *)fgLink
                                         palette:(ZFLThemePalette *)p {
    UIFont *baseFont = [p messageBodyFont];
    NSMutableParagraphStyle *para = [[NSMutableParagraphStyle alloc] init];
    para.baseWritingDirection = vm.isRTL ? NSWritingDirectionRightToLeft : NSWritingDirectionLeftToRight;

    if (vm.markupSpans.count == 0) {
        return [[NSAttributedString alloc] initWithString:vm.bodyText ?: @""
                                               attributes:@{
            NSFontAttributeName: baseFont,
            NSForegroundColorAttributeName: fgText,
            NSParagraphStyleAttributeName: para,
        }];
    }

    NSMutableAttributedString *out = [[NSMutableAttributedString alloc] init];
    for (NSDictionary *span in vm.markupSpans) {
        NSString *txt = [span[@"text"] isKindOfClass:[NSString class]] ? span[@"text"] : @"";
        if (txt.length == 0) continue;
        BOOL bold = [span[@"bold"] boolValue];
        BOOL italic = [span[@"italic"] boolValue];
        BOOL strike = [span[@"strike"] boolValue];
        BOOL mono = [span[@"mono"] boolValue];
        BOOL mention = [span[@"mention"] boolValue];
        NSString *link = [span[@"link"] isKindOfClass:[NSString class]] ? span[@"link"] : nil;

        UIFont *font = baseFont;
        if (mono) {
            font = [p monospaceFont];
        } else if (bold) {
            font = [UIFont systemFontOfSize:baseFont.pointSize weight:UIFontWeightBold];
        } else if (italic) {
            font = [UIFont italicSystemFontOfSize:baseFont.pointSize];
        }

        NSMutableDictionary *attrs = [@{
            NSFontAttributeName: font,
            NSForegroundColorAttributeName: mention ? p.accentColor : fgText,
            NSParagraphStyleAttributeName: para,
        } mutableCopy];
        if (strike) {
            attrs[NSStrikethroughStyleAttributeName] = @(NSUnderlineStyleSingle);
        }
        if (link.length > 0) {
            NSURL *url = [NSURL URLWithString:link];
            if (url) {
                attrs[NSLinkAttributeName] = url;
                attrs[NSForegroundColorAttributeName] = fgLink;
            }
        }
        [out appendAttributedString:[[NSAttributedString alloc] initWithString:txt attributes:attrs]];
    }
    return out;
}

- (void)rebuildReactionsForVM:(ZFLMessageBubbleViewModel *)vm palette:(ZFLThemePalette *)p {
    if (vm.reactionChips.count == 0) {
        _reactionsContainer.hidden = YES;
        return;
    }
    _reactionsContainer.hidden = NO;
    for (NSDictionary *chip in vm.reactionChips) {
        NSString *emoji = chip[@"emoji"] ?: @"👍";
        NSUInteger count = [chip[@"count"] unsignedIntegerValue];
        BOOL mine = [chip[@"mine"] boolValue];
        UIButton *btn = [UIButton buttonWithType:UIButtonTypeCustom];
        NSString *title = count > 1
            ? [NSString stringWithFormat:@"%@ %lu", emoji, (unsigned long)count]
            : emoji;
        [btn setTitle:title forState:UIControlStateNormal];
        [btn setTitleColor:mine ? p.accentColor : p.textColor forState:UIControlStateNormal];
        btn.titleLabel.font = [UIFont systemFontOfSize:12.0];
        btn.backgroundColor = mine ? p.surfaceActiveColor : p.surfaceColor;
        btn.layer.cornerRadius = 11.0;
        btn.layer.borderWidth = 1.0;
        btn.layer.borderColor = mine ? p.accentColor.CGColor : p.outlineColor.CGColor;
        btn.contentEdgeInsets = UIEdgeInsetsMake(2.0, 7.0, 2.0, 7.0);
        [btn sizeToFit];
        [btn addTarget:self action:@selector(handleReactionTap:) forControlEvents:UIControlEventTouchUpInside];
        [_reactionsContainer addSubview:btn];
    }
}

- (void)layoutSubviews {
    [super layoutSubviews];
    if (!_vm) return;

    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    CGFloat w = self.contentView.bounds.size.width;
    CGFloat gutter = _vm.selectionMode ? 32.0 : 0.0;
    if (_vm.selectionMode) {
        _selectionGutterBox.frame = CGRectMake(12.0, 14.0, 18.0, 18.0);
    }

    CGFloat sideMargin = (p.bubbleStyle == ZFLBubbleStyleMessages) ? 17.0 : 18.0;
    CGFloat widthShare = (p.bubbleStyle == ZFLBubbleStyleMessages) ? 0.65 : 0.72;
    CGFloat maxBubbleW = fmin(560.0, fmax(160.0, (w - gutter) * widthShare));
    CGFloat innerMaxW = maxBubbleW - 22.0;

    CGFloat y = 8.0;
    CGFloat contentW = 60.0;

    if (!_senderLabel.hidden) {
        CGSize s = [_senderLabel sizeThatFits:CGSizeMake(innerMaxW, 20.0)];
        _senderLabel.frame = CGRectMake(11.0, y, fmin(innerMaxW, s.width), 16.0);
        contentW = fmax(contentW, s.width);
        y += 19.0;
    }
    if (!_forwardedLabel.hidden) {
        _forwardedLabel.frame = CGRectMake(11.0, y, innerMaxW, 14.0);
        contentW = fmax(contentW, 74.0);
        y += 17.0;
    }
    if (!_quoteBox.hidden) {
        CGSize qa = [_quoteAuthorLabel sizeThatFits:CGSizeMake(innerMaxW - 14.0, 18.0)];
        CGSize qp = [_quotePreviewLabel sizeThatFits:CGSizeMake(innerMaxW - 14.0, 34.0)];
        CGFloat qW = fmax(fmin(innerMaxW, fmax(qa.width, qp.width) + 18.0), 120.0);
        CGFloat qH = 10.0 + 16.0 + qp.height;
        _quoteBox.frame = CGRectMake(11.0, y, qW, qH);
        _quoteBar.frame = CGRectMake(0.0, 0.0, 4.0, qH);
        _quoteAuthorLabel.frame = CGRectMake(9.0, 4.0, qW - 14.0, 16.0);
        _quotePreviewLabel.frame = CGRectMake(9.0, 21.0, qW - 14.0, qp.height);
        contentW = fmax(contentW, qW);
        y += qH + 6.0;
    }

    CGSize bodySize = [_bodyTextView sizeThatFits:CGSizeMake(innerMaxW, CGFLOAT_MAX)];
    _bodyTextView.frame = CGRectMake(11.0, y, bodySize.width, bodySize.height);
    contentW = fmax(contentW, bodySize.width);
    y += bodySize.height + 4.0;

    if (!_richCardHost.hidden && _richCardHost.subviews.firstObject) {
        UIView *card = _richCardHost.subviews.firstObject;
        CGSize cs = [card sizeThatFits:CGSizeMake(innerMaxW, 440.0)];
        CGFloat cw = fmin(innerMaxW, fmax(160.0, cs.width));
        CGFloat ch = fmax(36.0, cs.height);
        _richCardHost.frame = CGRectMake(11.0, y, cw, ch);
        card.frame = _richCardHost.bounds;
        contentW = fmax(contentW, cw);
        y += ch + 6.0;
    }

    CGFloat tickW = _tickImageView.hidden ? 0.0 : 16.0;
    CGSize tsSize = [_timestampLabel sizeThatFits:CGSizeMake(100.0, 14.0)];
    CGSize flagSize = _metaFlagLabel.hidden ? CGSizeZero : [_metaFlagLabel sizeThatFits:CGSizeMake(140.0, 14.0)];
    CGFloat footerW = flagSize.width + (flagSize.width > 0 ? 6.0 : 0.0) + tsSize.width + (tickW > 0 ? 4.0 + tickW : 0.0);
    contentW = fmax(contentW, footerW);

    CGFloat bubbleW = fmin(maxBubbleW, contentW + 22.0);
    CGFloat footerRight = bubbleW - 11.0;
    if (!_tickImageView.hidden) {
        _tickImageView.frame = CGRectMake(footerRight - 14.0, y, 14.0, 14.0);
        footerRight -= 18.0;
    }
    _timestampLabel.frame = CGRectMake(footerRight - tsSize.width, y, tsSize.width, 14.0);
    if (!_metaFlagLabel.hidden) {
        _metaFlagLabel.frame = CGRectMake(footerRight - tsSize.width - 6.0 - flagSize.width, y, flagSize.width, 14.0);
    }

    CGFloat bubbleH = y + 14.0 + 7.0;
    CGFloat bubbleX = _vm.isOutgoing
        ? (w - sideMargin - bubbleW)
        : (gutter + sideMargin);
    _bubbleContainer.frame = CGRectMake(bubbleX, 4.0, bubbleW, bubbleH);
    _messagesGradient.frame = _bubbleContainer.bounds;

    if (!_reactionsContainer.hidden) {
        CGFloat rx = 0.0;
        for (UIView *pill in _reactionsContainer.subviews) {
            CGRect r = pill.frame;
            r.origin = CGPointMake(rx, 0.0);
            r.size.height = 22.0;
            pill.frame = r;
            rx += r.size.width + 4.0;
        }
        CGFloat rStart = _vm.isOutgoing ? fmax(sideMargin, CGRectGetMaxX(_bubbleContainer.frame) - rx) : bubbleX;
        _reactionsContainer.frame = CGRectMake(rStart, CGRectGetMaxY(_bubbleContainer.frame) - 4.0, rx, 22.0);
    }
}

+ (CGFloat)estimatedHeightForViewModel:(ZFLMessageBubbleViewModel *)vm width:(CGFloat)width {
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    CGFloat share = (p.bubbleStyle == ZFLBubbleStyleMessages) ? 0.65 : 0.72;
    CGFloat maxInner = fmin(560.0, fmax(160.0, width * share)) - 22.0;
    CGFloat h = 8.0 + 14.0 + 7.0 + 8.0;
    if (vm.showSenderHeader && vm.senderName.length > 0) h += 19.0;
    if (vm.isForwarded) h += 17.0;
    if (vm.quotedAuthor.length > 0 || vm.quotedPreview.length > 0) h += 52.0;
    NSString *body = vm.bodyText ?: @"";
    CGRect box = [body boundingRectWithSize:CGSizeMake(maxInner, CGFLOAT_MAX)
                                    options:NSStringDrawingUsesLineFragmentOrigin
                                 attributes:@{NSFontAttributeName: [p messageBodyFont]}
                                    context:nil];
    h += ceil(box.size.height) + 6.0;
    if (vm.customRichCardView) h += 160.0;
    if (vm.reactionChips.count > 0) h += 20.0;
    return fmax(44.0, h);
}

- (void)handleQuoteTap {
    [self.delegate messageBubbleCellDidTapQuote:self];
}

- (void)handleReactionTap:(UIButton *)sender {
    NSString *title = [sender titleForState:UIControlStateNormal] ?: @"👍";
    NSString *emoji = [[title componentsSeparatedByString:@" "] firstObject] ?: title;
    [self.delegate messageBubbleCell:self didTapReactionEmoji:emoji];
}

- (BOOL)textView:(UITextView *)textView shouldInteractWithURL:(NSURL *)URL inRange:(NSRange)characterRange {
    [self.delegate messageBubbleCell:self didActivateLink:URL];
    return NO;
}

@end
