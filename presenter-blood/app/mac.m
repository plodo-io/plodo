// What Blood's `ui` package does not give: the menu-bar item, the Keychain, the pasteboard, screens, window levels,
// image decoding and the QR matrix. Everything returns plain data; the decisions are made in Blood.
#import <AppKit/AppKit.h>
#import <CoreImage/CoreImage.h>
#import <Security/Security.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>

static NSString *str(const uint8_t *p, size_t n) {
    return [[NSString alloc] initWithBytes:p length:n encoding:NSUTF8StringEncoding] ?: @"";
}

// Copies `s` into `out` and returns its length in bytes, or -2 when it does not fit.
static int64_t give(NSString *s, uint8_t *out, size_t cap) {
    NSData *d = [s dataUsingEncoding:NSUTF8StringEncoding];
    if (d.length > cap) return -2;
    memcpy(out, d.bytes, d.length);
    return (int64_t)d.length;
}

#pragma mark - Wake-up pipe

// A channel message does not wake an idle UI, so senders write one byte here and the window loop watches the other end.
static int g_wake[2] = {-1, -1};

int32_t pb_wake_fd(void) {
    if (g_wake[0] < 0 && pipe(g_wake) == 0) {
        fcntl(g_wake[0], F_SETFL, O_NONBLOCK);
        fcntl(g_wake[1], F_SETFL, O_NONBLOCK);
    }
    return g_wake[0];
}

void pb_wake(void) {
    uint8_t one = 1;
    if (g_wake[1] >= 0) (void)write(g_wake[1], &one, 1);
}

void pb_drain(void) {
    uint8_t buf[64];
    while (g_wake[0] >= 0 && read(g_wake[0], buf, sizeof buf) > 0) {}
}

#pragma mark - Menu-bar item

enum { CMD_NONE = 0, CMD_TOGGLE = 1, CMD_QUIT = 2 };

static NSStatusItem *g_item;
static NSMenu *g_menu;
static int32_t g_cmd;

@interface PbTray : NSObject
- (void)click:(id)sender;
- (void)pick:(NSMenuItem *)item;
@end
@implementation PbTray
- (void)pick:(NSMenuItem *)item {
    g_cmd = (int32_t)item.tag;
    pb_wake();
}
// A left click shows or hides the window; a right or Control click opens the menu.
- (void)click:(id)sender {
    NSEvent *e = NSApp.currentEvent;
    if (e.type == NSEventTypeRightMouseUp || (e.modifierFlags & NSEventModifierFlagControl)) {
        [g_menu popUpMenuPositioningItem:nil atLocation:NSMakePoint(0, g_item.button.bounds.size.height + 5)
                                  inView:g_item.button];
    } else {
        g_cmd = CMD_TOGGLE;
        pb_wake();
    }
}
@end
static PbTray *g_tray;

void pb_tray_install(const uint8_t *icon, size_t icon_len, const uint8_t *version, size_t version_len) {
    g_tray = [PbTray new];
    g_item = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    NSImage *image = [[NSImage alloc] initWithContentsOfFile:str(icon, icon_len)];
    image.size = NSMakeSize(22, 22);
    image.template = YES;
    if (image) g_item.button.image = image;
    else g_item.button.title = @"p";
    g_item.button.toolTip = @"plodo (Blood)";
    g_item.button.target = g_tray;
    g_item.button.action = @selector(click:);
    [g_item.button sendActionOn:NSEventMaskLeftMouseUp | NSEventMaskRightMouseUp];

    g_menu = [NSMenu new];
    NSMenuItem *toggle = [g_menu addItemWithTitle:@"Toggle plodo" action:@selector(pick:) keyEquivalent:@""];
    toggle.target = g_tray;
    toggle.tag = CMD_TOGGLE;
    NSString *v = [@"plodo v" stringByAppendingString:str(version, version_len)];
    [g_menu addItemWithTitle:v action:nil keyEquivalent:@""].enabled = NO;
    [g_menu addItem:NSMenuItem.separatorItem];
    NSMenuItem *quit = [g_menu addItemWithTitle:@"Quit" action:@selector(pick:) keyEquivalent:@""];
    quit.target = g_tray;
    quit.tag = CMD_QUIT;
}

int32_t pb_tray_poll(void) {
    int32_t c = g_cmd;
    g_cmd = CMD_NONE;
    return c;
}

#pragma mark - Application and screens

void pb_set_accessory(bool accessory) {
    [NSApp setActivationPolicy:accessory ? NSApplicationActivationPolicyAccessory : NSApplicationActivationPolicyRegular];
}

void pb_activate(void) { [NSApp activateIgnoringOtherApps:YES]; }

bool pb_is_dark(void) {
    NSString *style = [NSUserDefaults.standardUserDefaults stringForKey:@"AppleInterfaceStyle"];
    return [style isEqualToString:@"Dark"];
}

// One line per screen: name, frame in Cocoa points (origin bottom left), scale, primary.
int64_t pb_screens(uint8_t *out, size_t cap) {
    NSMutableString *s = [NSMutableString new];
    for (NSScreen *screen in NSScreen.screens) {
        NSRect f = screen.frame;
        [s appendFormat:@"%@\t%d\t%d\t%d\t%d\t%g\t%d\n", screen.localizedName, (int)f.origin.x, (int)f.origin.y,
                        (int)f.size.width, (int)f.size.height, screen.backingScaleFactor, screen == NSScreen.screens.firstObject];
    }
    return give(s, out, cap);
}

static NSWindow *window_titled(NSString *title) {
    for (NSWindow *w in NSApp.windows) {
        if ([w.title isEqualToString:title]) return w;
    }
    return nil;
}

int64_t pb_window_number(const uint8_t *title, size_t n) {
    NSWindow *w = window_titled(str(title, n));
    return w ? w.windowNumber : 0;
}

// The main window: fixed size, above everything but the celebration while pinned.
void pb_window_setup(const uint8_t *title, size_t n, bool pinned) {
    NSWindow *w = window_titled(str(title, n));
    if (!w) return;
    w.styleMask &= ~(NSWindowStyleMaskResizable);
    [w standardWindowButton:NSWindowZoomButton].enabled = NO;
    w.level = pinned ? 26 : NSNormalWindowLevel;
    NSWindowCollectionBehavior joins =
        NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorFullScreenAuxiliary;
    if (pinned) {
        w.collectionBehavior &= ~NSWindowCollectionBehaviorFullScreenPrimary;
        w.collectionBehavior |= joins;
    } else {
        w.collectionBehavior &= ~joins;
    }
}

// Puts the window under the menu-bar item.
void pb_window_under_tray(const uint8_t *title, size_t n) {
    NSWindow *w = window_titled(str(title, n));
    NSWindow *bar = g_item.button.window;
    if (!w || !bar) return;
    NSRect icon = bar.frame;
    NSRect work = (bar.screen ?: NSScreen.mainScreen).visibleFrame;
    CGFloat x = NSMidX(icon) - w.frame.size.width / 2;
    x = MIN(MAX(x, NSMinX(work) + 8), NSMaxX(work) - w.frame.size.width - 8);
    [w setFrameTopLeftPoint:NSMakePoint(x, NSMaxY(work) - 4)];
}

// The card with the join code: rounded, draggable by any part, above a slideshow.
void pb_window_card(const uint8_t *title, size_t n, double radius) {
    NSWindow *w = window_titled(str(title, n));
    if (!w) return;
    w.movableByWindowBackground = YES;
    w.level = 26;
    w.hasShadow = YES;
    w.contentView.wantsLayer = YES;
    w.contentView.layer.cornerRadius = radius;
    w.contentView.layer.masksToBounds = YES;
}

#pragma mark - Pasteboard and browser

void pb_copy_text(const uint8_t *s, size_t n) {
    [NSPasteboard.generalPasteboard clearContents];
    [NSPasteboard.generalPasteboard setString:str(s, n) forType:NSPasteboardTypeString];
}

bool pb_copy_image(const uint8_t *rgba, size_t len, uint32_t w, uint32_t h) {
    if ((size_t)w * h * 4 != len) return false;
    NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:w pixelsHigh:h
        bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace
        bitmapFormat:NSBitmapFormatAlphaNonpremultiplied bytesPerRow:w * 4 bitsPerPixel:32];
    if (!rep) return false;
    memcpy(rep.bitmapData, rgba, len);
    NSData *png = [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    [NSPasteboard.generalPasteboard clearContents];
    return [NSPasteboard.generalPasteboard setData:png forType:NSPasteboardTypePNG];
}

// Puts the recap card on the pasteboard: the part of a picture of the window that the card's navy spans.
bool pb_copy_card(const uint8_t *path, size_t n) {
    NSBitmapImageRep *rep = [NSBitmapImageRep imageRepWithContentsOfFile:str(path, n)];
    if (!rep) return false;
    // Navy also colours small text and the logo, so only rows and columns with a long stretch of it are the card.
    NSInteger left = rep.pixelsWide, top = rep.pixelsHigh, right = -1, bottom = -1;
    NSInteger *rows = calloc(rep.pixelsHigh, sizeof *rows), *cols = calloc(rep.pixelsWide, sizeof *cols);
    for (NSInteger y = 0; y < rep.pixelsHigh; y++) {
        for (NSInteger x = 0; x < rep.pixelsWide; x++) {
            NSUInteger p[5] = {0};
            [rep getPixel:p atX:x y:y];
            // #06064F, as near as colour management leaves it.
            if (p[0] < 24 && p[1] < 24 && p[2] > 60 && p[2] < 100) { rows[y]++; cols[x]++; }
        }
    }
    for (NSInteger y = 0; y < rep.pixelsHigh; y++)
        if (rows[y] > 100) { top = MIN(top, y); bottom = MAX(bottom, y); }
    for (NSInteger x = 0; x < rep.pixelsWide; x++)
        if (cols[x] > 100) { left = MIN(left, x); right = MAX(right, x); }
    free(rows);
    free(cols);
    if (right < 0) return false;
    CGImageRef card = CGImageCreateWithImageInRect(rep.CGImage, CGRectMake(left, top, right - left + 1, bottom - top + 1));
    if (!card) return false;
    NSData *png = [[[NSBitmapImageRep alloc] initWithCGImage:card] representationUsingType:NSBitmapImageFileTypePNG
                                                                              properties:@{}];
    CGImageRelease(card);
    [NSPasteboard.generalPasteboard clearContents];
    return [NSPasteboard.generalPasteboard setData:png forType:NSPasteboardTypePNG];
}

bool pb_open_url(const uint8_t *s, size_t n) {
    NSURL *url = [NSURL URLWithString:str(s, n)];
    return url && [NSWorkspace.sharedWorkspace openURL:url];
}

#pragma mark - Pictures

// Draws an image file (PNG or SVG) into straight-alpha RGBA of `w` by `h`. A non-zero `tint` (0xRRGGBB) repaints it.
bool pb_raster(const uint8_t *path, size_t path_len, uint32_t w, uint32_t h, int32_t tint, uint8_t *out, size_t len) {
    if ((size_t)w * h * 4 != len) return false;
    NSImage *image = [[NSImage alloc] initWithContentsOfFile:str(path, path_len)];
    if (!image) return false;
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(out, w, h, 8, w * 4, space, (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
    CGColorSpaceRelease(space);
    if (!ctx) return false;
    CGContextClearRect(ctx, CGRectMake(0, 0, w, h));
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:ctx flipped:NO];
    NSSize s = image.size;
    double k = MIN(w / s.width, h / s.height);
    NSRect r = NSMakeRect((w - s.width * k) / 2, (h - s.height * k) / 2, s.width * k, s.height * k);
    [image drawInRect:r fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1];
    [NSGraphicsContext restoreGraphicsState];
    CGContextRelease(ctx);
    for (size_t i = 0; i < len; i += 4) {
        uint8_t a = out[i + 3];
        if (tint >= 0) {
            out[i] = (tint >> 16) & 255;
            out[i + 1] = (tint >> 8) & 255;
            out[i + 2] = tint & 255;
        } else if (a > 0 && a < 255) {
            for (int c = 0; c < 3; c++) out[i + c] = (uint8_t)MIN(255, (out[i + c] * 255 + a / 2) / a);
        }
    }
    return true;
}

// The modules of a QR code (error correction H), one byte each, 1 for dark. Returns the side, or 0.
int64_t pb_qr(const uint8_t *text, size_t n, uint8_t *out, size_t cap) {
    CIFilter *f = [CIFilter filterWithName:@"CIQRCodeGenerator"];
    [f setValue:[NSData dataWithBytes:text length:n] forKey:@"inputMessage"];
    [f setValue:@"H" forKey:@"inputCorrectionLevel"];
    CIImage *image = f.outputImage;
    if (!image) return 0;
    size_t w = (size_t)image.extent.size.width;
    uint8_t *pixels = calloc(w * w, 4);
    [[CIContext context] render:image toBitmap:pixels rowBytes:w * 4 bounds:image.extent
                         format:kCIFormatRGBA8 colorSpace:nil];
    // The generator leaves a quiet margin of one module; the code itself starts inside it.
    size_t side = w - 2;
    if (side * side <= cap) {
        for (size_t y = 0; y < side; y++)
            for (size_t x = 0; x < side; x++) out[y * side + x] = pixels[((y + 1) * w + x + 1) * 4] < 128;
    }
    free(pixels);
    return side * side <= cap ? (int64_t)side : 0;
}

#pragma mark - Keychain

#define SERVICE @"io.plodo.presenter.blood"

static NSMutableDictionary *item(NSString *account) {
    return [@{ (id)kSecClass : (id)kSecClassGenericPassword,
               (id)kSecAttrService : SERVICE,
               (id)kSecAttrAccount : account } mutableCopy];
}

// A rebuilt, unsigned binary is another program to the Keychain, which would ask the presenter for permission.
// It must fail instead: a dialog in the middle of a talk is worse than a session that cannot be resumed.
static void quiet_keychain(void) {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    SecKeychainSetUserInteractionAllowed(false);
#pragma clang diagnostic pop
}

// The length of the token, -1 when there is none, -2 when the Keychain would not say.
int64_t pb_key_get(const uint8_t *account, size_t n, uint8_t *out, size_t cap) {
    quiet_keychain();
    NSMutableDictionary *q = item(str(account, n));
    q[(id)kSecReturnData] = @YES;
    CFTypeRef found = NULL;
    OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)q, &found);
    if (status == errSecItemNotFound) return -1;
    if (status != errSecSuccess) return -2;
    NSData *d = CFBridgingRelease(found);
    if (d.length > cap) return -2;
    memcpy(out, d.bytes, d.length);
    return (int64_t)d.length;
}

bool pb_key_set(const uint8_t *account, size_t n, const uint8_t *token, size_t token_len) {
    quiet_keychain();
    NSMutableDictionary *q = item(str(account, n));
    SecItemDelete((__bridge CFDictionaryRef)q);
    q[(id)kSecValueData] = [NSData dataWithBytes:token length:token_len];
    return SecItemAdd((__bridge CFDictionaryRef)q, NULL) == errSecSuccess;
}

bool pb_key_delete(const uint8_t *account, size_t n) {
    quiet_keychain();
    OSStatus status = SecItemDelete((__bridge CFDictionaryRef)item(str(account, n)));
    return status == errSecSuccess || status == errSecItemNotFound;
}
