#import <Cocoa/Cocoa.h>
static NSColor *rgb(unsigned value) {
    return [NSColor colorWithSRGBRed:(value>>16)/255.0 green:(value>>8&255)/255.0 blue:(value&255)/255.0 alpha:1];
}
static void title(NSString *text, CGFloat baseline, CGFloat size, CGFloat weight,unsigned color) {
    NSDictionary *style=@{ NSFontAttributeName:[NSFont systemFontOfSize:size weight:weight], NSForegroundColorAttributeName:rgb(color) };
    [text drawAtPoint:NSMakePoint(300-[text sizeWithAttributes:style].width/2, baseline) withAttributes:style];
}
static void wave(double a,double b,double c,double d,double e,double f,unsigned color){
    NSBezierPath *path=[NSBezierPath bezierPath];
    [path moveToPoint:NSMakePoint(0,0)];[path lineToPoint:NSMakePoint(0,a)];
    [path curveToPoint:NSMakePoint(295,d) controlPoint1:NSMakePoint(95,b) controlPoint2:NSMakePoint(152,c)];
    [path curveToPoint:NSMakePoint(600,f) controlPoint1:NSMakePoint(407,e) controlPoint2:NSMakePoint(527,f+5)];
    [path lineToPoint:NSMakePoint(600,0)];[path closePath];[rgb(color) setFill];[path fill];
}
int main(void) {
  @autoreleasepool {
    for (int scale=1;scale<=2;scale++){
      NSBitmapImageRep *rep=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:600*scale pixelsHigh:380*scale bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
      [NSGraphicsContext saveGraphicsState];
      NSGraphicsContext.currentContext=[NSGraphicsContext graphicsContextWithBitmapImageRep:rep];
      NSAffineTransform *transform=[NSAffineTransform transform];[transform scaleBy:scale];[transform concat];
      [[[NSGradient alloc] initWithStartingColor:rgb(0xf0edff) endingColor:rgb(0xfefeff)] drawInRect:NSMakeRect(0,0,600,380) angle:90];
      title(@"Install Ferry",304,28,NSFontWeightBold,0x241d41);
      title(@"Drag Ferry to the Applications folder.",275,15,NSFontWeightRegular,0x595372);
      wave(65,62,8,42,70,64,0xe3defc);
      wave(48,65,46,27,12,55,0xcec4fb);
      wave(34,20,10,20,35,16,0xb3a3fa);
      wave(12,9,22,12,5,10,0x927df0);
      for (int i=0; i<3; ++i) {
         double x=276+i*18,y=180;
         NSBezierPath *arrow=[NSBezierPath bezierPath];
         [arrow moveToPoint:NSMakePoint(x,y+10)];[arrow lineToPoint:NSMakePoint(x+10,y)];[arrow lineToPoint:NSMakePoint(x,y-10)];
         arrow.lineWidth=4.8;arrow.lineCapStyle=NSLineCapStyleRound;arrow.lineJoinStyle=NSLineJoinStyleRound;
         [[rgb(0x6347e4) colorWithAlphaComponent:.3+.32*i] setStroke]; [arrow stroke];
      }
      [NSGraphicsContext restoreGraphicsState];
      rep.size=NSMakeSize(600,380);
      [[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:scale==1?@"install.png":@"install@2x.png" atomically:YES];
    }
  }
  return 0;
}
