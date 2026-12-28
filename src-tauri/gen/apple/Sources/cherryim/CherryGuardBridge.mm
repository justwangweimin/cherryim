// CherryGuardBridge.mm —— P4 iOS 原生防护桥（ObjC++，C ABI 供 Rust 调用）。
//
// 能力矩阵（与 Android FLAG_SECURE / Windows WDA_EXCLUDEFROMCAPTURE 对齐）：
//   1. cherryim_set_secure        防截屏/防录屏：secureTextEntry 遮蔽。
//      iOS 无窗口级防截屏公开 API，业界标准方案是创建 isSecureTextEntry=YES 的
//      UITextField，把受保护内容（WKWebView）reparent 进其子树 —— 该子树整体
//      进入安全渲染上下文，系统截屏/录屏/最近任务缩略图中均为黑块。
//   2. cherryim_clear_clipboard   UIPasteboard 清空（P2 剪贴板隔离 iOS 落地）。
//   3. 截屏事件监听               UIApplicationUserDidTakeScreenshotNotification
//      → evaluateJavaScript("window.__cherryScreenCapture(...)")，与 Android
//      ScreenCaptureCallback / 桌面 security-screen-capture 事件同链路。
//   4. 录屏事件监听               UIScreen.capturedDidChangeNotification（iOS 11+）
//      → isCaptured = YES 时通知前端（eventType=SCREEN_RECORDING_DETECTED）。
//
// 调试器检测在 Rust 侧以 sysctl P_TRACED 原生实现，不经本桥。
// 录音检测：iOS 沙箱无第三方录音检测公开 API，诚实降级（不伪造）。
//
// 编译：由 gen/apple/project.yml 的 target cherryim_iOS（sources: Sources）纳入
// Xcode 构建。本文件仅能在 macOS + Xcode 环境编译（需 iOS SDK）。

#import <UIKit/UIKit.h>
#import <WebKit/WebKit.h>
#import <dispatch/dispatch.h>

#pragma mark - Window / WebView 查找（沿用 SplashScreen.mm 模式）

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

static WKWebView *CherryimFindWebView(UIView *root) {
  if ([root isKindOfClass:[WKWebView class]]) {
    return (WKWebView *)root;
  }
  for (UIView *sub in root.subviews) {
    WKWebView *found = CherryimFindWebView(sub);
    if (found != nil) {
      return found;
    }
  }
  return nil;
}

#pragma mark - secureTextEntry 遮蔽

static UITextField *cherrySecureField = nil;

static void CherryimTryApplySecureMask(UIWindow *window, int attempt) {
  WKWebView *webview = CherryimFindWebView(window);
  if (webview == nil || webview.superview == nil) {
    // WebView 尚未就绪（启动早期策略已下发）：16ms 步进重试，上限 3 秒。
    if (attempt < 180) {
      dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(16 * NSEC_PER_MSEC)),
                     dispatch_get_main_queue(), ^{
                       UIWindow *w = CherryimFindActiveWindow();
                       if (w != nil) {
                         CherryimTryApplySecureMask(w, attempt + 1);
                       }
                     });
    } else {
      NSLog(@"[CherryGuard] secureTextEntry mask: webview not found after retry, giving up");
    }
    return;
  }
  if (cherrySecureField != nil) {
    return; // 已生效
  }

  UITextField *field = [[UITextField alloc] initWithFrame:window.bounds];
  field.secureTextEntry = YES;
  field.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
  field.userInteractionEnabled = NO; // 不拦截触摸，事件仍由 WebView 内部处理

  // 把 WebView reparent 进安全子树：帧与自动遮罩保持全屏。
  UIView *webviewView = webview;
  [field addSubview:webviewView];
  webviewView.frame = field.bounds;
  webviewView.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;

  [window addSubview:field];
  [window bringSubviewToFront:field];
  cherrySecureField = field;

  NSLog(@"[CherryGuard] secureTextEntry mask applied");
}

static void CherryimRemoveSecureMask(void) {
  if (cherrySecureField == nil) {
    return;
  }
  UIWindow *window = cherrySecureField.window;
  for (UIView *sub in [cherrySecureField.subviews copy]) {
    [sub removeFromSuperview];
    if (window != nil) {
      [window addSubview:sub];
      sub.frame = window.bounds;
      sub.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    }
  }
  [cherrySecureField removeFromSuperview];
  cherrySecureField = nil;

  NSLog(@"[CherryGuard] secureTextEntry mask removed");
}

#pragma mark - Rust C ABI

/// 策略驱动的防截屏/防录屏开关（Rust screen_guard::set_guard 经此调用）。
extern "C" void cherryim_set_secure(bool enabled) {
  dispatch_async(dispatch_get_main_queue(), ^{
    UIWindow *window = CherryimFindActiveWindow();
    if (window == nil) {
      NSLog(@"[CherryGuard] set_secure(%d): no active window", enabled);
      return;
    }
    if (enabled) {
      CherryimTryApplySecureMask(window, 0);
    } else {
      CherryimRemoveSecureMask();
    }
  });
}

/// P2 剪贴板隔离 iOS 落地。
extern "C" void cherryim_clear_clipboard(void) {
  dispatch_async(dispatch_get_main_queue(), ^{
    [UIPasteboard generalPasteboard].items = @[];
    NSLog(@"[CherryGuard] clipboard cleared");
  });
}

#pragma mark - 截屏 / 录屏事件 → 前端钩子

static void CherryimNotifyJs(NSString *eventType) {
  UIWindow *window = CherryimFindActiveWindow();
  if (window == nil) {
    return;
  }
  WKWebView *webview = CherryimFindWebView(window);
  if (webview == nil) {
    return;
  }
  NSString *js =
      [NSString stringWithFormat:@"window.__cherryScreenCapture&&window.__cherryScreenCapture(%@)",
                                 eventType];
  dispatch_async(dispatch_get_main_queue(), ^{
    [webview evaluateJavaScript:js
              completionHandler:^(id _Nullable result, NSError *_Nullable error) {
                if (error != nil) {
                  NSLog(@"[CherryGuard] notify js failed: %@", error.localizedDescription);
                }
              }];
  });
}

/// 主线程定时安装截屏/录屏观察者（全局只装一次）。App 启动即装
///（main.mm 调用），防护遮蔽关闭时事件链仍然生效。
static dispatch_once_t cherryGuardObserverOnce;

extern "C" void cherryim_install_observers(void) {
  dispatch_async(dispatch_get_main_queue(), ^{
    dispatch_once(&cherryGuardObserverOnce, ^{
      [[NSNotificationCenter defaultCenter]
          addObserverForName:UIApplicationUserDidTakeScreenshotNotification
                      object:nil
                       queue:[NSOperationQueue mainQueue]
                usingBlock:^(NSNotification *_Nonnull note) {
                  NSLog(@"[CherryGuard] screenshot_detected");
                  CherryimNotifyJs(@"null");
                }];

      if (@available(iOS 11.0, *)) {
        [[NSNotificationCenter defaultCenter]
            addObserverForName:UIScreen.capturedDidChangeNotification
                        object:nil
                         queue:[NSOperationQueue mainQueue]
                    usingBlock:^(NSNotification *_Nonnull note) {
                      BOOL captured = UIScreen.mainScreen.isCaptured;
                      NSLog(@"[CherryGuard] screen_captured_changed -> %d", captured);
                      if (captured) {
                        // 录屏进行中：与截屏同链路，前端焚毁 + 上报 + 重锁。
                        CherryimNotifyJs(@"'SCREEN_RECORDING_DETECTED'");
                      }
                    }];
      }
      NSLog(@"[CherryGuard] iOS observers installed");
    });
  });
}
