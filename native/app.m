// Cocoa owns only the window, pickers, USB event notifications and Quick Look.
// The application state, phone and all file operations live in Rust.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import <Quartz/Quartz.h>
#import <IOKit/IOKitLib.h>

extern void ferry_submit(const char *);
extern bool ferry_copying(void);

static void submit(NSDictionary *request) {
    NSData *data = [NSJSONSerialization dataWithJSONObject:request options:0 error:nil];
    ferry_submit([[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String);
}

@interface FerryWindow : NSWindow <QLPreviewPanelDataSource, QLPreviewPanelDelegate>
@property(strong) NSURL *preview;
@end
@implementation FerryWindow
- (BOOL)acceptsPreviewPanelControl:(QLPreviewPanel *)panel { return self.preview != nil; }
- (void)beginPreviewPanelControl:(QLPreviewPanel *)panel { panel.dataSource=self; panel.delegate=self; }
- (void)endPreviewPanelControl:(QLPreviewPanel *)panel { panel.dataSource=nil; panel.delegate=nil; }
- (NSInteger)numberOfPreviewItemsInPreviewPanel:(QLPreviewPanel *)panel { return self.preview ? 1 : 0; }
- (id<QLPreviewItem>)previewPanel:(QLPreviewPanel *)panel previewItemAtIndex:(NSInteger)index { return self.preview; }
- (void)windowWillClose:(NSNotification *)note {
    if ([note.object isKindOfClass:QLPreviewPanel.class]) {
        self.preview = nil;
        submit(@{@"action":@"closePreview"});
    }
}
@end

@interface Ferry : NSObject <NSApplicationDelegate,NSWindowDelegate,WKScriptMessageHandler,WKNavigationDelegate>
@property(strong) FerryWindow *window;
@property(strong) WKWebView *web;
@property(strong) NSString *page;
@property(assign) IONotificationPortRef port;
@property(assign) io_iterator_t added, removed;
@property(assign) BOOL stopping;
@end
static Ferry *app;

static void sendEvent(NSDictionary *event) {
    [app.web callAsyncJavaScript:@"window.receive(event)" arguments:@{@"event":event}
        inFrame:nil inContentWorld:WKContentWorld.pageWorld completionHandler:^(id value, NSError *error) {
            (void)value;
            if (error && !app.stopping) NSLog(@"Ferry interface: %@",error.localizedDescription);
        }];
}
void ferry_event(const char *json) {
    @autoreleasepool {
        NSData *data=[NSData dataWithBytes:json length:strlen(json)];
        NSDictionary *event=[NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
        if (event) dispatch_async(dispatch_get_main_queue(),^{sendEvent(event);});
    }
}
void ferry_preview(const char *path) {
    @autoreleasepool {
        NSString *file=[NSString stringWithUTF8String:path];
        dispatch_async(dispatch_get_main_queue(),^{
            app.window.preview=[NSURL fileURLWithPath:file];
            QLPreviewPanel *panel=[QLPreviewPanel sharedPreviewPanel];
            [panel updateController];
            [panel reloadData];
            [panel makeKeyAndOrderFront:nil];
        });
    }
}

static void drain(io_iterator_t iter) {
    io_object_t service;
    while ((service=IOIteratorNext(iter))) IOObjectRelease(service);
}
static void usbChanged(void *context,io_iterator_t iter) {
    (void)context;
    drain(iter);
    if (!app.stopping) sendEvent(@{@"type":@"usb",@"attached":@(iter==app.added)});
}
static NSMenu *submenu(NSMenu *bar,NSString *title) {
    NSMenuItem *item=[bar addItemWithTitle:title action:nil keyEquivalent:@""];
    item.submenu=[[NSMenu alloc] initWithTitle:title];
    return item.submenu;
}
static void shortcut(NSMenu *menu,NSString *title,NSString *action,NSString *key) {
    NSMenuItem *item=[menu addItemWithTitle:title action:@selector(shortcut:) keyEquivalent:key];
    item.representedObject=action;
    item.target=app;
}

@implementation Ferry
- (void)shortcut:(NSMenuItem *)item {sendEvent(@{@"type":@"shortcut",@"action":item.representedObject});}
- (void)menu {
    NSMenu *bar=[[NSMenu alloc] init];
    NSMenu *main=submenu(bar,@"Ferry");
    [main addItemWithTitle:@"About Ferry" action:@selector(orderFrontStandardAboutPanel:) keyEquivalent:@""];
    [main addItem:NSMenuItem.separatorItem];
    shortcut(main,@"Settings…",@"settings",@",");
    [main addItem:NSMenuItem.separatorItem];
    [main addItemWithTitle:@"Hide Ferry" action:@selector(hide:) keyEquivalent:@"h"];
    [main addItemWithTitle:@"Quit Ferry" action:@selector(terminate:) keyEquivalent:@"q"];
    NSMenu *file=submenu(bar,@"File");
    shortcut(file,@"Send to Phone…",@"upload",@"u");
    shortcut(file,@"Save to Mac…",@"download",@"s");
    shortcut(file,@"Quick Look",@"preview",@"y");
    [file addItem:NSMenuItem.separatorItem];
    [file addItemWithTitle:@"Close Window" action:@selector(performClose:) keyEquivalent:@"w"];
    NSMenu *edit=submenu(bar,@"Edit");
    [edit addItemWithTitle:@"Undo" action:@selector(undo:) keyEquivalent:@"z"];
    [edit addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
    [edit addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"];
    [edit addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"];
    [edit addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"];
    shortcut(edit,@"Find in Folder",@"find",@"f");
    NSMenu *view=submenu(bar,@"View");
    shortcut(view,@"Files",@"files",@"1");
    shortcut(view,@"Transfers",@"transfers",@"2");
    shortcut(view,@"Refresh",@"refresh",@"r");
    NSMenu *window=submenu(bar,@"Window");
    [window addItemWithTitle:@"Minimize" action:@selector(performMiniaturize:) keyEquivalent:@"m"];
    [window addItemWithTitle:@"Zoom" action:@selector(performZoom:) keyEquivalent:@""];
    NSApp.windowsMenu=window;
    shortcut(submenu(bar,@"Help"),@"Connection Help",@"help",@"?");
    NSApp.mainMenu=bar;
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    [self menu];
    NSWindowStyleMask style=NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskMiniaturizable|NSWindowStyleMaskResizable|NSWindowStyleMaskFullSizeContentView;
    self.window=[[FerryWindow alloc] initWithContentRect:NSMakeRect(0,0,1030,700) styleMask:style backing:NSBackingStoreBuffered defer:NO];
    self.window.title=@"Ferry";
    self.window.titleVisibility=NSWindowTitleHidden;
    self.window.titlebarAppearsTransparent=YES;
    self.window.movableByWindowBackground=YES;
    self.window.minSize=NSMakeSize(810,570);
    self.window.releasedWhenClosed=NO;
    self.window.delegate=self;
    [self.window center];
    [self.window setFrameAutosaveName:@"FerryWindow"];
    WKWebViewConfiguration *config=[[WKWebViewConfiguration alloc] init];
    config.websiteDataStore=WKWebsiteDataStore.nonPersistentDataStore;
    [config.userContentController addScriptMessageHandler:self name:@"ferry"];
    self.web=[[WKWebView alloc] initWithFrame:self.window.contentView.bounds configuration:config];
    self.web.navigationDelegate=self;
    self.web.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;
    self.web.allowsLinkPreview=NO;
    self.window.contentView=self.web;
    [self.web loadHTMLString:self.page baseURL:nil];
    [self.window makeKeyAndOrderFront:nil];
    [NSApp activate];
}
- (void)monitorUSB {
    if (_port) return;
    _port=IONotificationPortCreate(kIOMainPortDefault);
    if (!_port) return;
    IONotificationPortSetDispatchQueue(_port,dispatch_get_main_queue());
    if (IOServiceAddMatchingNotification(_port,kIOFirstMatchNotification,IOServiceMatching("IOUSBHostDevice"),usbChanged,NULL,&_added)==KERN_SUCCESS) drain(_added);
    if (IOServiceAddMatchingNotification(_port,kIOTerminatedNotification,IOServiceMatching("IOUSBHostDevice"),usbChanged,NULL,&_removed)==KERN_SUCCESS) drain(_removed);
}
- (void)webView:(WKWebView *)webView decidePolicyForNavigationAction:(WKNavigationAction *)action decisionHandler:(void (^)(WKNavigationActionPolicy))decide {
    decide([action.request.URL.absoluteString isEqualToString:@"about:blank"] ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)webView {
    if (!ferry_copying()) [webView loadHTMLString:self.page baseURL:nil];
}
- (void)pick:(NSDictionary *)request {
    BOOL upload=[request[@"action"] isEqual:@"upload"];
    NSOpenPanel *picker=NSOpenPanel.openPanel;
    picker.canChooseFiles=upload;
    picker.canChooseDirectories=YES;
    picker.allowsMultipleSelection=upload;
    picker.canCreateDirectories=!upload;
    picker.resolvesAliases=NO;
    picker.prompt=upload?@"Send to Phone":@"Save Here";
    picker.message=upload?@"Choose files or folders to copy to the open phone folder.":@"Choose where to save the selected items on your Mac.";
    [picker beginSheetModalForWindow:self.window completionHandler:^(NSModalResponse response){
        if (response!=NSModalResponseOK){sendEvent(@{@"type":@"dismiss"});return;}
        NSMutableDictionary *args=[request mutableCopy];
        if (upload) args[@"paths"]=[picker.URLs valueForKey:@"path"];
        else args[@"dest"]=picker.URL.path;
        sendEvent(@{@"type":@"start",@"action":args[@"action"],@"name":picker.URLs.firstObject.lastPathComponent,@"count":@(picker.URLs.count)});
        submit(args);
    }];
}
- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)m {
    if (!m.frameInfo.isMainFrame||![m.body isKindOfClass:NSDictionary.class]) return;
    NSDictionary *r=m.body;
    NSString *a=r[@"action"];
    NSUserDefaults *prefs=NSUserDefaults.standardUserDefaults;
    if ([a isEqual:@"ready"]) {
        [self monitorUSB];
        sendEvent(@{@"type":@"ready",@"autoScan":@(![prefs boolForKey:@"manual"]),@"hidden":@([prefs boolForKey:@"hidden"])});
    } else if ([a isEqual:@"prefs"]) {
        [prefs setBool:![r[@"autoScan"] boolValue] forKey:@"manual"];
        [prefs setBool:[r[@"hidden"] boolValue] forKey:@"hidden"];
    } else if ([a isEqual:@"upload"]||[a isEqual:@"download"]) {
        [self pick:r];
    } else if ([a isEqual:@"reveal"]) {
        NSMutableArray *urls=[NSMutableArray array];
        for (NSString *p in r[@"paths"]) if ([p isKindOfClass:NSString.class]&&p.isAbsolutePath) [urls addObject:[NSURL fileURLWithPath:p]];
        if (urls.count) [NSWorkspace.sharedWorkspace activateFileViewerSelectingURLs:urls];
    } else if ([@[@"scan",@"refresh",@"volume",@"enter",@"back",@"disconnect",@"mkdir",@"preview",@"cancel"] containsObject:a]) {
        submit(r);
    }
}
- (BOOL)windowShouldClose:(NSWindow *)sender { [NSApp terminate:nil]; return NO; }
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)sender {
    if (ferry_copying()) {
        NSAlert *alert=[[NSAlert alloc] init];
        alert.messageText=@"A transfer is running";
        alert.informativeText=@"Cancelling keeps completed files. The phone may retain an unfinished upload.";
        [alert addButtonWithTitle:@"Keep Transferring"];
        [alert addButtonWithTitle:@"Cancel Transfer and Quit"];
        if ([alert runModal]!=NSAlertSecondButtonReturn) return NSTerminateCancel;
        submit(@{@"action":@"cancel"});
    }
    self.stopping=YES;
    [self.window orderOut:nil];
    [NSApp stop:nil];
    [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0 context:nil subtype:0 data1:0 data2:0] atStart:NO];
    return NSTerminateCancel;
}
@end

void ferry_run(const char *html) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        app=[Ferry new];
        app.page=[NSString stringWithUTF8String:html];
        NSApp.delegate=app;
        [NSApp run];
        if (app.added) IOObjectRelease(app.added);
        if (app.removed) IOObjectRelease(app.removed);
        if (app.port) IONotificationPortDestroy(app.port);
    }
}
