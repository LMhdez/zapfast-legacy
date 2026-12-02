#import <UIKit/UIKit.h>
#import "NGServiceContainer.h"
#import "NGDialog.h"
#import "NGMessage.h"
#import "NGChatViewController.h"
#import "NGChatsViewController.h"
#import "zfl_abi.h"
#include <mach/mach.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <unistd.h>
#include <string.h>

// The existing donor UI and mock backend stay untouched. This tab exercises
// the real engine using the actual UIKit main run loop, never a WA account.
@interface ZFLQualification : UIViewController
@property(nonatomic,strong) NGServiceContainer *services;
@end

@implementation ZFLQualification {
    zfl_engine *_engine;
    NSTimer *_timer;
    UILabel *_label;
    UIButton *_button;
    NSMutableDictionary *_report;
    NSString *_scratch;
    NSString *_oldCwd;
    NSString *_db;
    NSString *_reportPath;
    NSTimeInterval _deadline;
    NSUInteger _phase;
    BOOL _active;
    BOOL _mockDone;
    BOOL _autoStarted;
}
- (instancetype)init {
    if ((self=[super init])) {
        self.title=@"Diagnostics";
        self.tabBarItem=[[UITabBarItem alloc] initWithTitle:@"Diagnostics" image:nil tag:2];
    }
    return self;
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor=[UIColor whiteColor];
    _label=[[UILabel alloc] initWithFrame:CGRectZero];
    _label.numberOfLines=0;
    _label.font=[UIFont systemFontOfSize:16];
    _label.text=@"Offline only. Chats use sample data. Run qualification to test the real Rust engine and donor backend.";
    [self.view addSubview:_label];
    _button=[UIButton buttonWithType:UIButtonTypeSystem];
    [_button setTitle:@"Run offline tests" forState:UIControlStateNormal];
    [_button addTarget:self action:@selector(runTests) forControlEvents:UIControlEventTouchUpInside];
    [self.view addSubview:_button];
}
- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    if(!_autoStarted) {
        _autoStarted=YES;
        // Only this independent offline Lab runs automatically, never Preview.
        [self performSelector:@selector(runTests) withObject:nil afterDelay:0.25];
    }
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGFloat width=MAX(0,self.view.bounds.size.width-32);
    _button.frame=CGRectMake(16,12,width,44);
    _label.frame=CGRectMake(16,64,width,MAX(0,self.view.bounds.size.height-76));
}
- (void)save {
    // Aggregate booleans/timing only. Never record chat text or identity.
    if (_reportPath && _report) [_report writeToFile:_reportPath atomically:YES];
}
- (void)sample:(NSString *)key {
    mach_task_basic_info_data_t info;
    mach_msg_type_number_t count=MACH_TASK_BASIC_INFO_COUNT;
    if(task_info(mach_task_self(), MACH_TASK_BASIC_INFO, (task_info_t)&info,&count)==KERN_SUCCESS)
        _report[key]=@((unsigned long long)info.resident_size);
}
- (void)fail:(NSString *)reason {
    _report[@"failure"]=reason;
    _report[@"result"]=@"FAIL";
    [self save];
    _label.text=[NSString stringWithFormat:@"FAIL: %@. Close app before retrying.",reason];
    // Do not free a live handle. No second run after uncertain ownership.
    [_timer invalidate]; _timer=nil;
    _button.enabled=NO;
}
- (void)runTests {
    if (_active || _engine || ![NSThread isMainThread]) return;
    _active=YES; _mockDone=NO; _button.enabled=NO;
    _report=[@{@"result":@"RUNNING",@"abi_version":@(zfl_abi_version()),
        @"launch_pid":@(getpid()),@"started_at":@([[NSDate date] timeIntervalSince1970])} mutableCopy];
    NSString *docs=[NSSearchPathForDirectoriesInDomains(NSDocumentDirectory,NSUserDomainMask,YES) firstObject];
    _reportPath=[docs stringByAppendingPathComponent:@"zfl-offline-report.plist"];
    [self sample:@"startup_rss_bytes"];
    [self save];
    _label.text=@"Testing engine and sample backend…";
    if(zfl_abi_version()!=1 || sizeof(zfl_event)!=16 || sizeof(void*)!=4) { [self fail:@"ABI layout"]; return; }
    _oldCwd=[[NSFileManager defaultManager] currentDirectoryPath];
    _scratch=[NSTemporaryDirectory() stringByAppendingPathComponent:[NSString stringWithFormat:@"zfl-abi-%@",[[NSUUID UUID] UUIDString]]];
    if(![[NSFileManager defaultManager] createDirectoryAtPath:_scratch withIntermediateDirectories:NO attributes:@{NSFilePosixPermissions:@0700} error:nil]) { [self fail:@"scratch"]; return; }
    // Qualified P3.1 API accepts only relative synthetic basenames. Capture
    // cwd for the limited offline diagnostic; donor uses no relative paths.
    if(chdir([_scratch fileSystemRepresentation])!=0) { [self fail:@"scratch cwd"]; return; }
    _db=@"p3-abi-ui.sqlite";
    const char *name=[_db UTF8String];
    if(zfl_open_offline((const uint8_t *)name,(uint32_t)strlen(name),&_engine)!=ZFL_OK) { chdir([_oldCwd fileSystemRepresentation]); [self fail:@"open"]; return; }
    _phase=0; _deadline=[NSProcessInfo processInfo].systemUptime+75;
    _timer=[NSTimer timerWithTimeInterval:0.05 target:self selector:@selector(tick:) userInfo:nil repeats:YES];
    [[NSRunLoop mainRunLoop] addTimer:_timer forMode:NSRunLoopCommonModes];
    // Test the same donor service implementation; use a separate mock
    // instance so the user's visible sample conversations are not changed.
    NGServiceContainer *test=[[NGServiceContainer alloc] init];
    [test.backend fetchDialogsWithCompletion:^(NSArray<NGDialog *> *dialogs) {
        if (![NSThread isMainThread] || dialogs.count==0) { [self fail:@"mock dialogs"]; return; }
        NGDialog *d=dialogs.firstObject;
        [test.backend fetchMessagesForDialogIdentifier:d.identifier completion:^(NSArray<NGMessage *> *messages) {
            if (![NSThread isMainThread] || !messages) { [self fail:@"mock history"]; return; }
            NSUInteger before=messages.count;
            NSString *sample=@"ZFL offline fixture";
            [test.backend sendText:sample toDialogIdentifier:d.identifier completion:^(NGMessage *m) {
                if (![NSThread isMainThread] || !m.isOutgoing || ![m.text isEqualToString:sample]) { [self fail:@"mock send"]; return; }
                [test.backend fetchMessagesForDialogIdentifier:d.identifier completion:^(NSArray<NGMessage *> *after) {
                    if (![NSThread isMainThread] || after.count!=before+1 || ![after.lastObject.identifier isEqualToString:m.identifier]) { [self fail:@"mock reload"]; return; }
                    self->_report[@"mock_backend_roundtrip"]=@YES;
                    self->_mockDone=YES;
                    [self save];
                }];
            }];
        }];
    }];
}
- (void)tick:(NSTimer *)timer {
    if(![NSThread isMainThread]) { [self fail:@"main thread"]; return; }
    if([NSProcessInfo processInfo].systemUptime>_deadline) { [self fail:@"timeout"]; return; }
    if(_phase==5) {
        int32_t rc=zfl_destroy(&_engine);
        if(rc==ZFL_BUSY) return;
        if(rc!=ZFL_OK || _engine) { [self fail:@"destroy"]; return; }
        if(chdir([_oldCwd fileSystemRepresentation])!=0) { [self fail:@"restore cwd"]; return; }
        NSError *err=nil;
        if(![[NSFileManager defaultManager] removeItemAtPath:_scratch error:&err]) { [self fail:@"scratch cleanup"]; return; }
        _report[@"engine_cleanup"]=@YES; _phase=6; [self save];
    }
    if(_phase==6) {
        if(!_mockDone) return;
        if([_report[@"result"] isEqual:@"FAIL"]) return;
        [self sample:@"final_rss_bytes"];
        _report[@"finished_at"]=@([[NSDate date] timeIntervalSince1970]);
        _report[@"result"]=@"PASS";
        [self save];
        [_timer invalidate]; _timer=nil;
        _active=NO; _button.enabled=YES;
        _label.text=@"PASS — actual Rust engine lifecycle, main run loop, cancellation, and mock chat roundtrip. No WhatsApp connection or real messages.";
        return;
    }
    zfl_event e={0};
    int32_t rc=zfl_poll(_engine,&e);
    if(rc==ZFL_EMPTY) return;
    if(rc!=ZFL_OK || e.status!=ZFL_OK) { [self fail:@"event status"]; return; }
    switch(_phase) {
      case 0:
        if(e.kind!=ZFL_READY || zfl_probe(_engine,1,0)!=ZFL_OK || zfl_probe(_engine,2,0)!=ZFL_BUSY) { [self fail:@"ready/backpressure"]; return; }
        [self sample:@"engine_ready_rss_bytes"]; _report[@"engine_ready"]=@YES; _phase=1; break;
      case 1:
        if(e.kind!=ZFL_PROBE || e.request_id!=1 || e.value!=0 || zfl_probe(_engine,2,500)!=ZFL_OK || zfl_cancel(_engine,2)!=ZFL_OK) { [self fail:@"probe/cancel"]; return; }
        _phase=2; break;
      case 2:
        if(e.kind!=ZFL_CANCELLED || e.request_id!=2 || zfl_probe(_engine,3,0)!=ZFL_OK) { [self fail:@"cancel completion"]; return; }
        _report[@"cancellation"]=@YES; _phase=3; break;
      case 3:
        if(e.kind!=ZFL_PROBE || e.request_id!=3 || e.value!=0 || zfl_stop(_engine)!=ZFL_OK) { [self fail:@"reuse/stop"]; return; }
        _phase=4; break;
      case 4:
        if(e.kind!=ZFL_STOPPED) { [self fail:@"stopped"]; return; }
        _report[@"main_run_loop"]=@YES; _phase=5; break;
      default: [self fail:@"unexpected phase"]; return;
    }
    [self save];
}
@end

// Called once from the original donor coordinator after root creation.
void ZFLAttachDiagnostics(UITabBarController *tabs, NGServiceContainer *services) {
    ZFLQualification *vc=[[ZFLQualification alloc] init];
    vc.services=services;
    UINavigationController *nav=[[UINavigationController alloc] initWithRootViewController:vc];
    nav.tabBarItem=vc.tabBarItem;
    tabs.viewControllers=[tabs.viewControllers arrayByAddingObject:nav];
    // Select the diagnostic tab once for SSH-only launch qualification.
    tabs.selectedIndex=tabs.viewControllers.count-1;
    [[NSNotificationCenter defaultCenter] addObserverForName:UIApplicationDidReceiveMemoryWarningNotification
        object:nil queue:[NSOperationQueue mainQueue] usingBlock:^(NSNotification *note) { [services clearTransientCaches]; }];
}
