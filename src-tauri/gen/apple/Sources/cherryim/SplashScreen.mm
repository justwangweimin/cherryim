#import <UIKit/UIKit.h>
#import <dispatch/dispatch.h>

static UIView *cherryimSplashView = nil;

static UIWindow *CherryimFindActiveWindow(void) {
  UIWindow *targetWindow = nil;
  if (@available(iOS 13.0, *)) {
    NSSet<UIScene *> *connectedScenes = UIApplication.sharedApplication.connectedScenes;
    for (UIScene *scene in connectedScenes) {
      if (scene.activationState != UISceneActivationStateForegroundActive &&
          scene.activationState != UISceneActivationStateForegroundInactive) {
        continue;
      }
      if (![scene isKindOfClass:[UIWindowScene class]]) {
        continue;
      }
      UIWindowScene *windowScene = (UIWindowScene *)scene;
      for (UIWindow *window in windowScene.windows) {
        if (window.isHidden) {
          continue;
        }
        if (window.isKeyWindow) {
          return window;
        }
        if (targetWindow == nil) {
          targetWindow = window;
        }
      }
    }
  }
  return targetWindow;
}

static void CherryimEnsureSplashView(void) {
  UIWindow *window = CherryimFindActiveWindow();
  if (window == nil) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(16 * NSEC_PER_MSEC)),
                   dispatch_get_main_queue(), ^{
                     CherryimEnsureSplashView();
                   });
    return;
  }

  if (cherryimSplashView != nil) {
    if (cherryimSplashView.superview != window) {
      [cherryimSplashView removeFromSuperview];
      cherryimSplashView.frame = window.bounds;
      [window addSubview:cherryimSplashView];
    }
    return;
  }

  UIImage *image = [UIImage imageNamed:@"LaunchImage"];
  if (image == nil) {
    image = [UIImage imageNamed:@"Mobile/2"];
  }

  UIImageView *imageView = [[UIImageView alloc] initWithFrame:window.bounds];
  imageView.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
  imageView.contentMode = UIViewContentModeScaleAspectFill;
  imageView.backgroundColor = UIColor.whiteColor;
  imageView.image = image;
  imageView.accessibilityIdentifier = @"cherryim.native.splash";

  cherryimSplashView = imageView;
  [window addSubview:cherryimSplashView];
}

static void CherryimShowSplashView(void) {
  CherryimEnsureSplashView();
  if (cherryimSplashView == nil) {
    return;
  }
  cherryimSplashView.alpha = 1.0;
  cherryimSplashView.hidden = NO;
}

static void CherryimHideSplashView(void) {
  if (cherryimSplashView == nil) {
    return;
  }
  [UIView animateWithDuration:0.35
                        delay:0
                      options:UIViewAnimationOptionCurveEaseInOut
                   animations:^{
                     cherryimSplashView.alpha = 0.0;
                   }
                   completion:^(BOOL finished) {
                     (void)finished;
                     [cherryimSplashView removeFromSuperview];
                     cherryimSplashView = nil;
                   }];
}

#ifdef __cplusplus
extern "C" {
#endif

void cherryim_show_splashscreen(void) {
  dispatch_async(dispatch_get_main_queue(), ^{
    CherryimShowSplashView();
  });
}

void cherryim_hide_splashscreen(void) {
  dispatch_async(dispatch_get_main_queue(), ^{
    CherryimHideSplashView();
  });
}

#ifdef __cplusplus
}
#endif
