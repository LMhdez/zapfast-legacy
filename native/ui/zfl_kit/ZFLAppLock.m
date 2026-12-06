#import "ZFLAppLock.h"
#import "ZFLDesignTokens.h"
#import <Security/Security.h>
#import <UIKit/UIGestureRecognizerSubclass.h>
#import <math.h>
#import <stdint.h>
#import "zfl_core.h"

static NSString *const ZFLLockService = @"com.lmhdez.zapfast-legacy.applock.v1";

static NSMutableDictionary *LockQuery(void) {
    return [@{(__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
              (__bridge id)kSecAttrService: ZFLLockService,
              (__bridge id)kSecAttrAccount: @"device",
              (__bridge id)kSecAttrAccessGroup: @"com.lmhdez.zapfast-legacy.preview"} mutableCopy];
}

static OSStatus ReadLockRecord(NSDictionary **record) {
    NSMutableDictionary *query = LockQuery();
    query[(__bridge id)kSecReturnData] = @YES;
    query[(__bridge id)kSecMatchLimit] = (__bridge id)kSecMatchLimitOne;
    CFTypeRef value = NULL;
    OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)query, &value);
    if (status != errSecSuccess) return status;
    NSData *encoded = CFBridgingRelease(value);
    if (![encoded isKindOfClass:[NSData class]] || encoded.length > 1024) return errSecDecode;
    NSDictionary *decoded = [NSPropertyListSerialization propertyListWithData:encoded options:0 format:NULL error:NULL];
    if (![decoded isKindOfClass:[NSDictionary class]] || ![decoded[@"version"] isEqual:@1]
        || ![decoded[@"verifier"] isKindOfClass:[NSData class]] || ![decoded[@"verifier"] length]
        || [decoded[@"verifier"] length] > 128 || ![decoded[@"failures"] isKindOfClass:[NSNumber class]]
        || ![decoded[@"retry"] isKindOfClass:[NSNumber class]] || ![decoded[@"idle"] isKindOfClass:[NSNumber class]]
        || ![@[@60,@300,@900] containsObject:decoded[@"idle"]]) return errSecDecode;
    *record = decoded;
    return errSecSuccess;
}

static BOOL SaveLockRecord(NSDictionary *record, BOOL isNew) {
    NSMutableDictionary *query = LockQuery();
    if (!record) return SecItemDelete((__bridge CFDictionaryRef)query) == errSecSuccess;
    NSData *encoded = [NSPropertyListSerialization dataWithPropertyList:record
        format:NSPropertyListBinaryFormat_v1_0 options:0 error:NULL];
    if (!encoded) return NO;
    if (isNew) {
        query[(__bridge id)kSecValueData] = encoded;
        query[(__bridge id)kSecAttrAccessible] = (__bridge id)kSecAttrAccessibleWhenUnlockedThisDeviceOnly;
        return SecItemAdd((__bridge CFDictionaryRef)query, NULL) == errSecSuccess;
    }
    return SecItemUpdate((__bridge CFDictionaryRef)query,
        (__bridge CFDictionaryRef)@{(__bridge id)kSecValueData: encoded}) == errSecSuccess;
}

@interface ZFLLockActivity : UIGestureRecognizer
@property(nonatomic, copy) void (^activity)(void);
@end

@implementation ZFLLockActivity
- (void)touchesBegan:(NSSet *)touches withEvent:(UIEvent *)event {
    if (self.activity) self.activity();
    self.state = UIGestureRecognizerStateFailed;
}
- (void)pressesBegan:(NSSet *)presses withEvent:(UIPressesEvent *)event {
    if (self.activity) self.activity();
    self.state = UIGestureRecognizerStateFailed;
}
@end

@implementation ZFLAppLock {
    __weak UIWindow *_hostWindow;
    UIWindow *_shield;
    UITextField *_password;
    UILabel *_message;
    UIButton *_unlock;
    UIButton *_forgot;
    NSDictionary *_record;
    dispatch_queue_t _kdfQueue;
    NSTimeInterval _lastActivity;
    NSTimeInterval _inProcessRetry;
    NSUInteger _generation;
    BOOL _busy, _storageFailure, _unlinked;
}

- (BOOL)isBlockingContent { return _shield != nil || _storageFailure; }
- (BOOL)isConfigured { return _record != nil; }

- (void)attachToWindow:(UIWindow *)window {
    if (!window || _hostWindow) return;
    _hostWindow = window;
    _kdfQueue = dispatch_queue_create("com.lmhdez.zapfast-legacy.applock.kdf", DISPATCH_QUEUE_SERIAL);
    __weak ZFLAppLock *weakSelf = self;
    ZFLLockActivity *activity = [[ZFLLockActivity alloc] init];
    activity.cancelsTouchesInView = NO;
    activity.delaysTouchesBegan = NO;
    activity.activity = ^{ [weakSelf recordActivity]; };
    [window addGestureRecognizer:activity];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(resign:) name:UIApplicationWillResignActiveNotification object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(active:) name:UIApplicationDidBecomeActiveNotification object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(edited:) name:UITextFieldTextDidChangeNotification object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(edited:) name:UITextViewTextDidChangeNotification object:nil];
    [NSTimer scheduledTimerWithTimeInterval:1 target:self selector:@selector(checkIdle:) userInfo:nil repeats:YES];
    [self readInitialState];
}
- (void)recordActivity { _lastActivity = NSProcessInfo.processInfo.systemUptime; }
- (void)edited:(NSNotification *)note { if (note.object != _password) [self recordActivity]; }

- (void)readInitialState {
    NSDictionary *record = nil;
    OSStatus status = ReadLockRecord(&record);
    if (status == errSecSuccess) _record = record;
    _storageFailure = status != errSecSuccess && (status != errSecItemNotFound || _record != nil);
    if (_record || _storageFailure) [self lock];
    else [self recordActivity];
}

- (void)resign:(NSNotification *)note {
    if (_record || _storageFailure) [self lock];
}
- (void)active:(NSNotification *)note {
    if (_storageFailure) [self readInitialState];
    [self refreshShield];
}
- (void)checkIdle:(NSTimer *)timer {
    if (_shield) [self refreshShield];
    else if (_record && NSProcessInfo.processInfo.systemUptime - _lastActivity >= [_record[@"idle"] doubleValue]) [self lock];
}

- (BOOL)lockIfConfigured {
    if (!_record && !_storageFailure) return NO;
    [self lock];
    return YES;
}

- (void)lock {
    ++_generation;
    if (_shield) { [_password resignFirstResponder]; _password.text = @""; return; }
    UIWindow *shield = [[UIWindow alloc] initWithFrame:UIScreen.mainScreen.bounds];
    shield.windowLevel = UIWindowLevelAlert + 10;
    UIViewController *screen = [[UIViewController alloc] init];
    ZFLThemePalette *p = [ZFLThemeManager sharedManager].currentPalette;
    screen.view.backgroundColor = p.windowColor;
    screen.view.accessibilityViewIsModal = YES;

    UILabel *title = [[UILabel alloc] init];
    title.text = @"ZapFast is locked";
    title.textColor = p.textColor;
    title.textAlignment = NSTextAlignmentCenter;
    title.font = [UIFont boldSystemFontOfSize:24];
    title.accessibilityTraits |= UIAccessibilityTraitHeader;
    _password = [[UITextField alloc] init];
    _password.secureTextEntry = YES;
    _password.borderStyle = UITextBorderStyleNone;
    _password.backgroundColor = p.surfaceColor;
    _password.textColor = p.textColor;
    _password.tintColor = p.accentColor;
    _password.keyboardAppearance = [ZFLThemeManager sharedManager].keyboardAppearance;
    _password.layer.cornerRadius = 8.0;
    _password.layer.borderWidth = 1.0;
    _password.layer.borderColor = p.outlineColor.CGColor;
    _password.leftView = [[UIView alloc] initWithFrame:CGRectMake(0.0, 0.0, 12.0, 1.0)];
    _password.leftViewMode = UITextFieldViewModeAlways;
    _password.attributedPlaceholder = [[NSAttributedString alloc]
        initWithString:@"App Lock password"
            attributes:@{NSForegroundColorAttributeName: p.dimColor}];
    _password.autocorrectionType = UITextAutocorrectionTypeNo;
    _password.autocapitalizationType = UITextAutocapitalizationTypeNone;
    _password.accessibilityLabel = @"App Lock password";
    [_password addTarget:self action:@selector(unlock) forControlEvents:UIControlEventEditingDidEndOnExit];
    _message = [[UILabel alloc] init];
    _message.numberOfLines = 0;
    _message.textAlignment = NSTextAlignmentCenter;
    _message.textColor = p.secondaryColor;
    _unlock = [UIButton buttonWithType:UIButtonTypeSystem];
    [_unlock setTitle:@"Unlock" forState:UIControlStateNormal];
    _unlock.backgroundColor = p.accentColor;
    [_unlock setTitleColor:p.onAccentColor forState:UIControlStateNormal];
    _unlock.layer.cornerRadius = 8.0;
    [_unlock addTarget:self action:@selector(unlock) forControlEvents:UIControlEventTouchUpInside];
    _forgot = [UIButton buttonWithType:UIButtonTypeSystem];
    [_forgot setTitle:@"Forgot password?" forState:UIControlStateNormal];
    [_forgot setTitleColor:p.dangerColor forState:UIControlStateNormal];
    [_forgot addTarget:self action:@selector(forgot) forControlEvents:UIControlEventTouchUpInside];
    UIStackView *stack = [[UIStackView alloc] initWithArrangedSubviews:@[title,_password,_unlock,_message,_forgot]];
    stack.axis = UILayoutConstraintAxisVertical;
    stack.spacing = 12;
    stack.translatesAutoresizingMaskIntoConstraints = NO;
    [screen.view addSubview:stack];
    NSLayoutConstraint *preferredWidth = [stack.widthAnchor constraintEqualToAnchor:screen.view.widthAnchor multiplier:0.8];
    preferredWidth.priority = UILayoutPriorityDefaultHigh;
    [NSLayoutConstraint activateConstraints:@[
        [stack.centerXAnchor constraintEqualToAnchor:screen.view.centerXAnchor],
        [stack.centerYAnchor constraintEqualToAnchor:screen.view.centerYAnchor constant:-60],
        [stack.widthAnchor constraintLessThanOrEqualToConstant:380],
        preferredWidth,
        [_password.heightAnchor constraintGreaterThanOrEqualToConstant:44],
        [_unlock.heightAnchor constraintGreaterThanOrEqualToConstant:44],
        [_forgot.heightAnchor constraintGreaterThanOrEqualToConstant:44],
    ]];
    shield.rootViewController = screen;
    _shield = shield;
    _hostWindow.rootViewController.view.accessibilityElementsHidden = YES;
    if (self.onLock) self.onLock();
    [shield makeKeyAndVisible];
    [self refreshShield];
    UIAccessibilityPostNotification(UIAccessibilityScreenChangedNotification, title);
}

- (NSTimeInterval)retryTime {
    return MAX(_inProcessRetry - NSProcessInfo.processInfo.systemUptime,
               [_record[@"retry"] doubleValue] - NSDate.date.timeIntervalSince1970);
}
- (void)refreshShield {
    if (!_shield) return;
    NSTimeInterval retry = [self retryTime];
    _unlock.enabled = !_busy && !_storageFailure && retry <= 0;
    _password.enabled = _unlock.enabled;
    _forgot.enabled = !_busy && !_unlinked;
    if (_storageFailure) _message.text = @"App Lock storage is unavailable.";
    else if (_unlinked) _message.text = @"Device unlinked. The password still protects local history.";
    else if (_busy) _message.text = @"Checking…";
    else if (retry > 0) _message.text = [NSString stringWithFormat:@"Try again in %ld seconds.", (long)ceil(retry)];
    else if (_message.text.length == 0 || [_message.text hasPrefix:@"Try again in"]) _message.text = @"";
}

- (void)unlock {
    if (!_shield || _busy || _storageFailure || [self retryTime] > 0 || !_password.text.length) return;
    NSData *password = [_password.text dataUsingEncoding:NSUTF8StringEncoding];
    _password.text = @"";
    [_password resignFirstResponder];
    NSData *stored = _record[@"verifier"];
    uint32_t previous = [_record[@"failures"] unsignedIntValue];
    uint32_t failures = previous == UINT32_MAX ? previous : previous + 1;
    uint32_t delay = zfl_core_app_lock_wait_seconds(failures);
    NSMutableDictionary *attempt = [_record mutableCopy];
    attempt[@"failures"] = @(failures);
    attempt[@"retry"] = @(NSDate.date.timeIntervalSince1970 + delay);
    if (!SaveLockRecord(attempt, NO)) { _storageFailure = YES; [self refreshShield]; return; }
    _record = attempt;
    _inProcessRetry = NSProcessInfo.processInfo.systemUptime + delay;
    _busy = YES;
    NSUInteger token = _generation;
    [self refreshShield];
    dispatch_async(_kdfQueue, ^{
        BOOL matched = password.length <= 256
            && zfl_core_app_lock_verify(stored.bytes, (uint32_t)stored.length, password.bytes, (uint32_t)password.length) == 1;
        dispatch_async(dispatch_get_main_queue(), ^{
            self->_busy = NO;
            self->_message.text = matched ? @"" : @"Incorrect password.";
            NSMutableDictionary *result = [attempt mutableCopy];
            if (!matched) {
                result[@"retry"] = @(NSDate.date.timeIntervalSince1970 + delay);
                self->_inProcessRetry = NSProcessInfo.processInfo.systemUptime + delay;
            } else if (token == self->_generation && UIApplication.sharedApplication.applicationState == UIApplicationStateActive) {
                result[@"failures"] = @0;
                result[@"retry"] = @0;
            }
            if (!SaveLockRecord(result, NO)) self->_storageFailure = YES;
            else self->_record = result;
            if (matched && !self->_storageFailure && [result[@"failures"] unsignedIntValue] == 0) {
                self->_inProcessRetry = 0;
                self->_hostWindow.rootViewController.view.accessibilityElementsHidden = NO;
                [self->_hostWindow makeKeyAndVisible];
                self->_shield.hidden = YES;
                self->_shield = nil;
                if(self.onUnlock)self.onUnlock();
                self->_password = nil;
                self->_message = nil;
                [self recordActivity];
                UIAccessibilityPostNotification(UIAccessibilityScreenChangedNotification, nil);
            } else [self refreshShield];
        });
    });
}

- (void)forgot {
    UIAlertController *alert = [UIAlertController alertControllerWithTitle:@"Unlink this device?"
        message:@"This revokes this device’s linked session. Local history remains locked and unchanged."
        preferredStyle:UIAlertControllerStyleAlert];
    [alert addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [alert addAction:[UIAlertAction actionWithTitle:@"Unlink" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *action) {
        if (self.requestConfirmedUnlink && self.requestConfirmedUnlink()) self->_message.text = @"Waiting for unlink confirmation…";
        else self->_message.text = @"A linked connection is required to unlink.";
    }]];
    [_shield.rootViewController presentViewController:alert animated:YES completion:nil];
}
- (void)confirmedUnlinkFinished:(BOOL)success {
    if (!_shield) return;
    _unlinked = success;
    if (!success) _message.text = @"Unlink was not confirmed.";
    [self refreshShield];
}

- (void)presentSettingsFrom:(UIViewController *)presenter {
    if (!_hostWindow || self.blockingContent) return;
    UIAlertController *menu = [UIAlertController alertControllerWithTitle:@"App Lock"
        message:_record ? @"This password is required at launch and after inactivity." : @"Set a password for this device."
        preferredStyle:UIAlertControllerStyleAlert];
    [menu addAction:[UIAlertAction actionWithTitle:_record ? @"Change password" : @"Set password" style:UIAlertActionStyleDefault
        handler:^(UIAlertAction *action){ [self editFrom:presenter remove:NO]; }]];
    if (_record) {
        [menu addAction:[UIAlertAction actionWithTitle:@"Lock now" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action){ [self lock]; }]];
        [menu addAction:[UIAlertAction actionWithTitle:@"Auto-lock timeout" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action){ [self chooseIdleFrom:presenter]; }]];
        [menu addAction:[UIAlertAction actionWithTitle:@"Turn off" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *action){ [self editFrom:presenter remove:YES]; }]];
    }
    [menu addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [presenter presentViewController:menu animated:YES completion:nil];
}

- (void)chooseIdleFrom:(UIViewController *)presenter {
    UIAlertController *menu = [UIAlertController alertControllerWithTitle:@"Auto-lock after inactivity" message:nil preferredStyle:UIAlertControllerStyleAlert];
    for (NSNumber *seconds in @[@60,@300,@900]) {
        [menu addAction:[UIAlertAction actionWithTitle:[NSString stringWithFormat:@"%d min",seconds.intValue/60]
            style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) {
                if (self.blockingContent || !self->_record) return;
                NSMutableDictionary *updated = [self->_record mutableCopy];
                updated[@"idle"] = seconds;
                if (SaveLockRecord(updated, NO)) self->_record = updated;
                else [self showSettingsError:@"Could not save the timeout." from:presenter];
                [self recordActivity];
            }]];
    }
    [menu addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [presenter presentViewController:menu animated:YES completion:nil];
}

- (void)showSettingsError:(NSString *)message from:(UIViewController *)presenter {
    if (self.blockingContent) return;
    UIAlertController *alert = [UIAlertController alertControllerWithTitle:@"App Lock" message:message preferredStyle:UIAlertControllerStyleAlert];
    [alert addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
    [presenter presentViewController:alert animated:YES completion:nil];
}

- (void)editFrom:(UIViewController *)presenter remove:(BOOL)remove {
    NSDictionary *original = _record;
    UIAlertController *form = [UIAlertController alertControllerWithTitle:remove ? @"Turn off App Lock" : @"App Lock password"
        message:remove ? nil : @"Use at least six characters." preferredStyle:UIAlertControllerStyleAlert];
    for (NSString *label in (original ? (remove ? @[@"Current password"] : @[@"Current password",@"New password",@"Confirm new password"])
                                      : @[@"New password",@"Confirm new password"])) {
        [form addTextFieldWithConfigurationHandler:^(UITextField *field) {
            field.secureTextEntry = YES;
            field.placeholder = label;
            field.autocorrectionType = UITextAutocorrectionTypeNo;
        }];
    }
    __weak UIAlertController *weakForm = form;
    [form addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [form addAction:[UIAlertAction actionWithTitle:@"Save" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) {
        if (self->_busy || self.blockingContent || original != self->_record) return;
        NSArray<UITextField *> *fields = weakForm.textFields;
        NSData *current = original ? [fields.firstObject.text dataUsingEncoding:NSUTF8StringEncoding] : nil;
        NSData *next = remove ? nil : [fields[original ? 1 : 0].text dataUsingEncoding:NSUTF8StringEncoding];
        NSData *confirm = remove ? nil : [fields.lastObject.text dataUsingEncoding:NSUTF8StringEncoding];
        for (UITextField *field in fields) field.text = @"";
        if (!remove && (!next || next.length > 256 || ![confirm isEqual:next])) {
            [self showSettingsError:@"Enter matching passwords of at least six characters." from:presenter];
            return;
        }
        NSUInteger token = self->_generation;
        NSData *stored = original[@"verifier"];
        self->_busy = YES;
        dispatch_async(self->_kdfQueue, ^{
            BOOL matches = !original || (current.length <= 256 && zfl_core_app_lock_verify(
                stored.bytes, (uint32_t)stored.length, current.bytes, (uint32_t)current.length) == 1);
            uint8_t bytes[128]; uint32_t written = 0;
            BOOL created = matches && !remove && zfl_core_app_lock_create(
                next.bytes, (uint32_t)next.length, bytes, sizeof(bytes), &written) == 0;
            NSData *newVerifier = created ? [NSData dataWithBytes:bytes length:written] : nil;
            dispatch_async(dispatch_get_main_queue(), ^{
                self->_busy = NO;
                if (token != self->_generation || self.blockingContent || original != self->_record
                    || UIApplication.sharedApplication.applicationState != UIApplicationStateActive) return;
                if (!matches) {
                    [self lock];
                    self->_message.text = @"Incorrect current password.";
                    return;
                }
                if (!remove && !newVerifier) {
                    [self showSettingsError:@"Could not create the password verifier." from:presenter];
                    return;
                }
                NSDictionary *updated = remove ? nil : @{@"version":@1,@"verifier":newVerifier,
                    @"failures":@0,@"retry":@0,@"idle":original[@"idle"] ?: @300};
                if (SaveLockRecord(updated, original == nil)) {
                    self->_record = updated;
                    [self recordActivity];
                } else [self showSettingsError:@"App Lock settings could not be saved." from:presenter];
            });
        });
    }]];
    [presenter presentViewController:form animated:YES completion:nil];
}
@end
