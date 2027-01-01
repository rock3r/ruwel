// Makes a virtual 2x display, makes it the main one, and keeps it until the process ends.
// The on-screen goldens are 2x, and GitHub's Mac runner has only a 1x display.
// CGVirtualDisplay is not a public API: only CI uses this program, and no app contains it.
// usage: clang -fobjc-arc -framework Cocoa virtual_display.m -o virtual_display && ./virtual_display &
#import <Cocoa/Cocoa.h>

@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(unsigned)width height:(unsigned)height refreshRate:(double)rate;
@end
@interface CGVirtualDisplaySettings : NSObject
@property(nonatomic) unsigned hiDPI;
@property(nonatomic, strong) NSArray<CGVirtualDisplayMode *> *modes;
@end
@interface CGVirtualDisplayDescriptor : NSObject
@property(nonatomic, strong) NSString *name;
@property(nonatomic) unsigned maxPixelsWide, maxPixelsHigh, vendorID, productID, serialNum;
@property(nonatomic) CGSize sizeInMillimeters;
@property(nonatomic) CGPoint redPrimary, greenPrimary, bluePrimary, whitePoint;
@property(nonatomic, strong) dispatch_queue_t queue;
@end
@interface CGVirtualDisplay : NSObject
@property(nonatomic, readonly) CGDirectDisplayID displayID;
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)descriptor;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)settings;
@end

int main(void) {
    @autoreleasepool {
        const unsigned width = 1600, height = 1000;
        CGVirtualDisplayDescriptor *d = [NSClassFromString(@"CGVirtualDisplayDescriptor") new];
        if (!d) { fprintf(stderr, "no CGVirtualDisplay on this macOS\n"); return 1; }
        d.name = @"CI 2x";
        d.maxPixelsWide = 2 * width; d.maxPixelsHigh = 2 * height;
        d.sizeInMillimeters = CGSizeMake(360, 225);
        d.vendorID = 0x1234; d.productID = 0x5678; d.serialNum = 1;
        // sRGB
        d.redPrimary = CGPointMake(0.640, 0.330); d.greenPrimary = CGPointMake(0.300, 0.600);
        d.bluePrimary = CGPointMake(0.150, 0.060); d.whitePoint = CGPointMake(0.3127, 0.3290);
        d.queue = dispatch_get_global_queue(QOS_CLASS_DEFAULT, 0);
        CGVirtualDisplay *display = [[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
        CGVirtualDisplaySettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
        s.hiDPI = 1;
        s.modes = @[[[NSClassFromString(@"CGVirtualDisplayMode") alloc] initWithWidth:width height:height refreshRate:60]];
        if (!display || ![display applySettings:s]) { fprintf(stderr, "macOS made no virtual display\n"); return 1; }
        [NSThread sleepForTimeInterval:2];

        // The main display is the one at the origin. The others go to its right.
        CGDirectDisplayID all[8]; uint32_t n = 0;
        CGGetOnlineDisplayList(8, all, &n);
        CGDisplayConfigRef config;
        CGError e = CGBeginDisplayConfiguration(&config);
        CGConfigureDisplayOrigin(config, display.displayID, 0, 0);
        int x = width;
        for (uint32_t i = 0; i < n; i++) if (all[i] != display.displayID) { CGConfigureDisplayOrigin(config, all[i], x, 0); x += (int)CGDisplayPixelsWide(all[i]); }
        if (!e) e = CGCompleteDisplayConfiguration(config, kCGConfigureForSession);
        CGDisplayModeRef mode = CGDisplayCopyDisplayMode(display.displayID);
        printf("virtual display %u: %zu x %zu points, %zu x %zu pixels, main %d, error %d\n", display.displayID, CGDisplayModeGetWidth(mode), CGDisplayModeGetHeight(mode),
               CGDisplayModeGetPixelWidth(mode), CGDisplayModeGetPixelHeight(mode), CGDisplayIsMain(display.displayID), e);
        fflush(stdout);
        [[NSRunLoop currentRunLoop] addPort:[NSPort port] forMode:NSDefaultRunLoopMode];
        [[NSRunLoop currentRunLoop] run];
    }
}
