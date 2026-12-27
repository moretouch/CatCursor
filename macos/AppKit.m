#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
#import <dlfcn.h>
#include <stdbool.h>
#include <math.h>
#import <ApplicationServices/ApplicationServices.h>
#import <Carbon/Carbon.h>
#import <ServiceManagement/ServiceManagement.h>

extern bool cc_updates(bool, void (*)(const char *, bool, bool));
static NSString *updateLabel;
static BOOL installing, hasUpdate;
static void setUpdateLabel(const char *text, bool busy, bool available) {
    hasUpdate = available;
    updateLabel = [NSString stringWithUTF8String:text];
    installing = busy;
}

// Runs on the Rust focus worker. AX coordinates start at the main display's top left.
static CFTypeRef attribute(AXUIElementRef e, CFStringRef key) CF_RETURNS_RETAINED {
    CFTypeRef result = NULL;
    AXUIElementCopyAttributeValue(e,key,&result);
    return result;
}
int cc_focus(float *bounds) {
    @autoreleasepool {
        BOOL secure = IsSecureEventInputEnabled();
        AXUIElementRef system = AXUIElementCreateSystemWide();
        AXUIElementRef field = (AXUIElementRef)attribute(system,kAXFocusedUIElementAttribute);
        CFRelease(system);
        if (!field) return secure ? 2 : 0;
        CFTypeRef role = attribute(field,kAXRoleAttribute);
        CFTypeRef sub = NULL;
        AXError status = AXUIElementCopyAttributeValue(field,kAXSubroleAttribute,&sub);
        BOOL known = status == kAXErrorSuccess || status == kAXErrorAttributeUnsupported || status == kAXErrorNoValue;
        if (sub && CFEqual(sub,kAXSecureTextFieldSubrole)) secure = YES;
        int kind = secure ? 2 : (role && known ? 1 : 0);
        if (secure) {
            AXValueRef p = (AXValueRef)attribute(field,kAXPositionAttribute);
            AXValueRef s = (AXValueRef)attribute(field,kAXSizeAttribute);
            CGPoint pt; CGSize size;
            if (p && s && AXValueGetValue(p,kAXValueCGPointType,&pt) && AXValueGetValue(s,kAXValueCGSizeType,&size)) {
                bounds[0]=pt.x; bounds[1]=pt.y; bounds[2]=pt.x+size.width; bounds[3]=pt.y+size.height;
            }
            if (p) CFRelease(p);
            if (s) CFRelease(s);
        }
        if (role) CFRelease(role);
        if (sub) CFRelease(sub);
        CFRelease(field);
        return kind;
    }
}

bool cc_key_down(uint16_t code) {
    return CGEventSourceKeyState(kCGEventSourceStateCombinedSessionState, code);
}

typedef struct Scene Scene;
typedef struct {
    const uint32_t *pixels;
    uint32_t side;
    float x, y, opacity;
} CCLayer;
extern Scene *cc_new(float, float, float, float);
extern void cc_free(Scene *);
extern void cc_input(Scene *, int, float, float, float);
extern int cc_tick(Scene *, float, float, float, float, float, int, int, CCLayer *, CCLayer *);

// As in the reference app, background cursor control is optional. Don't issue
// unbalanced hide calls when the WindowServer property isn't available.
static BOOL allowBackgroundCursor(void) {
    int32_t (*connection)(void) = dlsym(RTLD_DEFAULT, "CGSMainConnectionID");
    int32_t (*set)(int32_t, int32_t, CFStringRef, CFTypeRef) =
        dlsym(RTLD_DEFAULT, "CGSSetConnectionProperty");
    if (!connection || !set) return NO;
    int32_t cid = connection();
    return set(cid, cid, CFSTR("SetsCursorInBackground"), kCFBooleanTrue) == 0;
}

static NSPanel *overlay(int level) {
    NSPanel *panel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,24,24)
        styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    panel.opaque = NO;
    panel.backgroundColor = NSColor.clearColor;
    panel.hasShadow = NO;
    panel.hidesOnDeactivate = NO;
    panel.ignoresMouseEvents = YES;
    panel.animationBehavior = NSWindowAnimationBehaviorNone;
    panel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorFullScreenAuxiliary | NSWindowCollectionBehaviorStationary |
        NSWindowCollectionBehaviorIgnoresCycle;
    panel.level = CGWindowLevelForKey(kCGCursorWindowLevelKey) + level;
    panel.contentView.layer = [CALayer layer];
    panel.contentView.wantsLayer = YES;
    return panel;
}

static void present(NSPanel *panel, CCLayer f, NSRect screen, CGFloat density) {
    if (!f.pixels) {
        if (panel.visible) [panel orderOut:nil];
        return;
    }
    CGFloat side = f.side / density;
    NSRect rect = NSMakeRect(NSMinX(screen) + round(f.x*density)/density,
        NSMaxY(screen) - round(f.y*density)/density - side, side, side);
    CFDataRef data = CFDataCreate(NULL, (const UInt8 *)f.pixels, 4*f.side*f.side);
    CGDataProviderRef provider = CGDataProviderCreateWithCFData(data);
    CGColorSpaceRef colors = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef image = CGImageCreate(f.side, f.side, 8, 32, 4*f.side, colors,
        kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst, provider,
        NULL, false, kCGRenderingIntentDefault);
    [panel setFrame:rect display:NO];
    panel.alphaValue = f.opacity;
    panel.contentView.layer.contentsScale = density;
    panel.contentView.layer.contents = (__bridge id)image;
    CGImageRelease(image);
    CGColorSpaceRelease(colors);
    CGDataProviderRelease(provider);
    CFRelease(data);
    if (!panel.visible) [panel orderFrontRegardless];
}

@interface CCLaser : NSView
@end
@implementation CCLaser
- (void)drawRect:(NSRect)dirty {
    NSColor *red = [NSColor colorWithSRGBRed:1 green:0.045 blue:0.08 alpha:1];
    NSGradient *glow = [[NSGradient alloc] initWithStartingColor:[red colorWithAlphaComponent:0.8]
        endingColor:[red colorWithAlphaComponent:0]];
    [glow drawInBezierPath:[NSBezierPath bezierPathWithOvalInRect:self.bounds]
        relativeCenterPosition:NSZeroPoint];
    for (NSNumber *n in @[@7, @8.5, @11]) {
        [(n.doubleValue == 8.5 ? red : NSColor.whiteColor) setFill];
        [[NSBezierPath bezierPathWithOvalInRect:NSInsetRect(self.bounds,n.doubleValue,n.doubleValue)] fill];
    }
}
@end

@interface CCApp : NSObject <NSApplicationDelegate, NSMenuDelegate> {
    BOOL showKeys;
    Scene *scene;
    NSPanel *body, *ball, *dot;
    NSStatusItem *status;
    NSTimer *timer;
    id globalMonitor, localMonitor;
    NSRect screen;
    CGFloat density, scale;
    int coat;
    BOOL paused, supported, hidden;
    bool (*cursorVisible)(void);
    double last, started, worst;
    int frames;
}
@end

@implementation CCApp
- (void)reset {
    if (hidden && CGDisplayShowCursor(CGMainDisplayID()) == kCGErrorSuccess) hidden = NO;
    [body orderOut:nil];
    [ball orderOut:nil];
    [dot orderOut:nil];
    cc_free(scene);
    scene = NULL;
    last = started = worst = frames = 0;
}
- (void)add:(NSMenu *)menu title:(NSString *)title tag:(NSInteger)tag checked:(BOOL)checked {
    NSMenuItem *item = [menu addItemWithTitle:title action:@selector(selectItem:) keyEquivalent:@""];
    item.tag = tag;
    item.target = self;
    item.state = checked ? NSControlStateValueOn : NSControlStateValueOff;
}
- (void)menuWillOpen:(NSMenu *)menu {
    [menu itemWithTag:6].state = SMAppService.mainAppService.status == SMAppServiceStatusEnabled ? NSControlStateValueOn : NSControlStateValueOff;
    [menu itemWithTag:7].title = updateLabel ?: @"检查更新";
    [menu itemWithTag:4].hidden = installing;
}
- (void)menu {
    NSMenu *menu = [NSMenu new];
    [self add:menu title:(paused ? @"恢复猫猫光标" : @"暂停并恢复系统指针") tag:3 checked:NO];
    if (!supported) [menu addItemWithTitle:@"此系统保留原指针" action:NULL keyEquivalent:@""];
    [menu addItem:NSMenuItem.separatorItem];
    NSInteger index = 0;
    for (NSString *label in @[@"黑猫",@"橘猫",@"三花猫",@"布偶猫",@"狸花猫",@"暹罗猫",@"阿比西尼亚猫",@"小蓝咪"]) {
        [self add:menu title:label tag:100+index checked:coat==index];
        index++;
    }
    [menu addItem:NSMenuItem.separatorItem];
    [self add:menu title:@"小" tag:55 checked:lround(scale*100)==55];
    [self add:menu title:@"中" tag:78 checked:lround(scale*100)==78];
    [self add:menu title:@"大" tag:116 checked:lround(scale*100)==116];
    if (!paused) {
        NSMenu *sub = [NSMenu new];
        NSInteger tag = 200;
        for (NSString *label in @[@"待机",@"走路",@"奔跑",@"坐下",@"加载",@"趴下",@"睡觉",@"睡醒",
                @"左爪",@"右爪",@"双爪",@"转圈摔倒",@"呼噜转身",@"伸懒腰",@"喵叫",@"翻滚"]) {
            [self add:sub title:label tag:tag++ checked:NO];
        }
        [menu addItemWithTitle:@"动作预览" action:NULL keyEquivalent:@""].submenu = sub;
    }
    [menu addItem:NSMenuItem.separatorItem];
    [self add:menu title:@"按键气泡（会显示敏感按键）" tag:5 checked:showKeys];
    [self add:menu title:@"开机启动" tag:6 checked:NO];
    [self add:menu title:@"检查更新" tag:7 checked:NO];
    [self add:menu title:@"退出猫猫光标" tag:4 checked:NO];
    menu.delegate = self;
    status.menu = menu;
}
- (NSPoint)local:(NSPoint)p {
    return NSMakePoint(p.x - NSMinX(screen), NSMaxY(screen) - p.y);
}
- (void)tick:(NSTimer *)sender {
    if (paused) return;
    NSPoint p = NSEvent.mouseLocation;
    NSScreen *current = nil;
    for (NSScreen *candidate in NSScreen.screens) {
        if (NSPointInRect(p,candidate.frame)) { current = candidate; break; }
    }
    if (!current) current = NSScreen.mainScreen;
    if (!current) { [self reset]; return; }
    BOOL left = (NSEvent.pressedMouseButtons & 1) != 0;
    if (!scene || !NSEqualRects(screen,current.frame) || density != current.backingScaleFactor) {
        [self reset];
        screen = current.frame;
        density = current.backingScaleFactor;
        NSPoint start = [self local:p];
        scene = cc_new(start.x,start.y,scale,density);
        if (showKeys) cc_input(scene,6,NSMinX(screen),NSMaxY(NSScreen.screens.firstObject.frame)-NSMaxY(screen),0);
        if (left) cc_input(scene,1,start.x,start.y,0);
    }
    NSPoint cursor = [self local:p];
    double now = CACurrentMediaTime();
    double dt = last ? now - last : 1./60.;
    last = now;
    CCLayer cat = {0}, yarn = {0};
    int dragging = cc_tick(scene,cursor.x,cursor.y,NSWidth(screen),NSHeight(screen),dt,
                           left,coat,&cat,&yarn);
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    present(body,cat,screen,density);
    present(ball,yarn,screen,density);
    if (dragging) {
        if (dot.visible) [dot orderOut:nil];
    } else {
        [dot setFrameOrigin:NSMakePoint(p.x-12,p.y-12)];
        if (!dot.visible) [dot orderFrontRegardless];
    }
    [CATransaction commit];
    if (dragging) {
        if (hidden && CGDisplayShowCursor(CGMainDisplayID())==kCGErrorSuccess) hidden = NO;
    } else if (hidden && cursorVisible && cursorVisible() && CGDisplayShowCursor(CGMainDisplayID())==kCGErrorSuccess) {
        hidden = NO;
    }
    if (supported && !dragging && !hidden) {
        hidden = CGDisplayHideCursor(CGMainDisplayID())==kCGErrorSuccess;
        if (!hidden) { supported = NO; [self menu]; }
    }
    if (!started) started = now;
    worst = MAX(worst,dt);
    frames++;
    if (now-started >= 3.) {
        status.button.toolTip = [NSString stringWithFormat:@"猫猫光标%@ · %.1f FPS · 最长帧间隔 %.1f ms", hasUpdate ? @" · 有新版本" : @"",
            frames/(now-started),worst*1000.];
        started = now; frames = 0; worst = 0;
    }
}
- (void)selectItem:(NSMenuItem *)item {
    NSInteger tag = item.tag;
    if (tag == 7) { if (cc_updates(true, setUpdateLabel)) [NSApp terminate:nil]; return; }
    if (tag == 6) {
        SMAppService *service = SMAppService.mainAppService;
        if (service.status == SMAppServiceStatusRequiresApproval) {
            [SMAppService openSystemSettingsLoginItems];
            return;
        }
        NSError *error = nil;
        BOOL ok = service.status == SMAppServiceStatusEnabled ? [service unregisterAndReturnError:&error] : [service registerAndReturnError:&error];
        if (!ok && error) [[NSAlert alertWithError:error] runModal];
        else if (service.status == SMAppServiceStatusRequiresApproval) [SMAppService openSystemSettingsLoginItems];
        return;
    }
    if (tag == 4) { [NSApp terminate:nil]; return; }
    if (tag >= 200) {
        [self reset]; [self tick:nil];
        if (scene) cc_input(scene,(int)tag,0,0,0);
        return;
    }
    if (tag == 5) {
        if (!showKeys && !CGPreflightListenEventAccess() && !CGRequestListenEventAccess()) return;
        if (!showKeys && !AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)@{(__bridge NSString *)kAXTrustedCheckOptionPrompt:@YES})) return;
        showKeys = !showKeys;
        [NSUserDefaults.standardUserDefaults setBool:showKeys forKey:@"showKeys"];
    }
    if (tag == 3) paused = !paused;
    if (tag >= 100 && tag < 108) coat = (int)tag - 100;
    if (tag == 55 || tag == 78 || tag == 116) scale = tag/100.;
    [NSUserDefaults.standardUserDefaults setInteger:coat forKey:@"coat"];
    [NSUserDefaults.standardUserDefaults setDouble:scale forKey:@"scale"];
    [self reset];
    timer.fireDate = paused ? NSDate.distantFuture : NSDate.date;
    status.button.toolTip = paused ? @"猫猫光标 · 已暂停" : @"猫猫光标";
    [self menu];
    if (!paused) [self tick:nil];
}
- (void)input:(NSEvent *)event {
    if (!scene || paused) return;
    NSPoint p = [self local:NSEvent.mouseLocation];
    int action;
    float delta = 0;
    switch (event.type) {
        case NSEventTypeLeftMouseDown: action = (event.modifierFlags & NSEventModifierFlagControl) ? 3 : 1; break;
        case NSEventTypeLeftMouseUp: action = 2; break;
        case NSEventTypeRightMouseDown: action = 3; break;
        case NSEventTypeOtherMouseDown: action = 4; break;
        case NSEventTypeScrollWheel: {
            action = 5;
            CGFloat dx = event.scrollingDeltaX, dy = -event.scrollingDeltaY;
            delta = fabs(dx)>fabs(dy) ? dx : dy;
            break;
        }
        default: return;
    }
    cc_input(scene,action,p.x,p.y,delta);
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    cc_updates(false, setUpdateLabel);
    [NSTimer scheduledTimerWithTimeInterval:1 repeats:YES block:^(NSTimer *t) {
        if (cc_updates(false, setUpdateLabel)) [NSApp terminate:nil];
    }];
    supported = allowBackgroundCursor();
    cursorVisible = dlsym(RTLD_DEFAULT,"CGCursorIsVisible");
    NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
    NSInteger savedCoat = [defaults objectForKey:@"coat"] ? [defaults integerForKey:@"coat"] : [defaults boolForKey:@"orange"];
    coat = savedCoat >= 0 && savedCoat < 8 ? (int)savedCoat : 0;
    showKeys = [defaults boolForKey:@"showKeys"] && CGPreflightListenEventAccess() && AXIsProcessTrusted();
    scale = [defaults doubleForKey:@"scale"];
    if (scale != 0.55 && scale != 1.16) scale = 0.78;
    body = overlay(-2); ball = overlay(-1); dot = overlay(0);
    dot.contentView = [[CCLaser alloc] initWithFrame:NSMakeRect(0,0,24,24)];
    status = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    status.button.image = [NSImage imageWithSystemSymbolName:@"cat.fill" accessibilityDescription:@"猫猫光标"]
        ?: [NSImage imageWithSystemSymbolName:@"pawprint.fill" accessibilityDescription:@"猫猫光标"];
    [self menu];
    NSEventMask mask = NSEventMaskLeftMouseDown | NSEventMaskLeftMouseUp | NSEventMaskRightMouseDown |
                       NSEventMaskOtherMouseDown | NSEventMaskScrollWheel;
    __weak CCApp *weakSelf = self;
    globalMonitor = [NSEvent addGlobalMonitorForEventsMatchingMask:mask handler:^(NSEvent *e){ [weakSelf input:e]; }];
    localMonitor = [NSEvent addLocalMonitorForEventsMatchingMask:mask handler:^NSEvent *(NSEvent *e){
        [weakSelf input:e]; return e;
    }];
    [self tick:nil];
    timer = [NSTimer timerWithTimeInterval:1./60. target:self selector:@selector(tick:) userInfo:nil repeats:YES];
    [NSRunLoop.mainRunLoop addTimer:timer forMode:NSRunLoopCommonModes];
}
- (void)applicationWillTerminate:(NSNotification *)note {
    [timer invalidate];
    if (localMonitor) [NSEvent removeMonitor:localMonitor];
    if (globalMonitor) [NSEvent removeMonitor:globalMonitor];
    [self reset];
}
@end

void cc_run(void) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
        __attribute__((objc_precise_lifetime)) CCApp *delegate = [CCApp new];
        app.delegate = delegate;
        [app run];
    }
}
