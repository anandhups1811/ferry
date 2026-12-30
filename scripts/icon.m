// Render the Ferry mark at all standard resolutions using AppKit paths.
#import <Cocoa/Cocoa.h>

static NSColor *rgb(unsigned c) {
    return [NSColor colorWithSRGBRed:(c>>16)/255.0 green:(c>>8&255)/255.0 blue:(c&255)/255.0 alpha:1];
}
static NSBezierPath *shape(NSPoint *p,int n) {
    NSBezierPath *path=[NSBezierPath bezierPath];
    [path moveToPoint:p[0]];
    for(int i=1;i<n;i++) [path lineToPoint:p[i]];
    [path closePath];
    return path;
}
static void draw(NSInteger size,NSString *path) {
    NSBitmapImageRep *bitmap=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:size pixelsHigh:size bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext=[NSGraphicsContext graphicsContextWithBitmapImageRep:bitmap];
    NSAffineTransform *t=[NSAffineTransform transform];
    [t scaleBy:size/1024.0];[t concat];
    NSBezierPath *tile=[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(100,100,824,824) xRadius:194 yRadius:194];
    NSShadow *shadow=[NSShadow new];shadow.shadowColor=[NSColor colorWithWhite:0 alpha:0.25];
    shadow.shadowBlurRadius=size*.027;shadow.shadowOffset=NSMakeSize(0,-size*.015);
    [NSGraphicsContext saveGraphicsState];[shadow set];[rgb(0x6342cf) setFill];[tile fill];[NSGraphicsContext restoreGraphicsState];
    NSGradient *bg=[[NSGradient alloc] initWithColors:@[rgb(0xad98ff),rgb(0x7655ed),rgb(0x4e2bc3)]];
    [bg drawInBezierPath:tile angle:-67];
    [[NSColor colorWithWhite:1 alpha:.16] setStroke];tile.lineWidth=5;[tile stroke];
    NSPoint sail[]={{306,536},{592,781},{654,609}};
    NSPoint hull[]={{197,476},{809,598},{593,287},{365,287}};
    NSPoint fold[]={{365,287},{809,598},{593,287}};
    [NSGraphicsContext saveGraphicsState];
    shadow.shadowColor=[rgb(0x28168f) colorWithAlphaComponent:.37];[shadow set];
    [rgb(0xd3cdff) setFill];[shape(sail,3) fill];[NSColor.whiteColor setFill];[shape(hull,4) fill];
    [NSGraphicsContext restoreGraphicsState];
    [[[NSGradient alloc] initWithStartingColor:rgb(0xc9bcff) endingColor:rgb(0xf7f5ff)] drawInBezierPath:shape(fold,3) angle:65];
    [NSGraphicsContext restoreGraphicsState];
    [[bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:path atomically:YES];
}
int main(int argc,char **argv) {
    @autoreleasepool{
        for(int n=16;n<=512;n*=2){
            if(n==64)continue;
            for(int scale=1;scale<=2;scale++)
                draw(n*scale,[NSString stringWithFormat:@"%s/icon_%dx%d%@.png",argv[1],n,n,scale==1?@"":@"@2x"]);
        }
    }
    return 0;
}
