#include "bindings/bindings.h"

extern "C" void cherryim_disable_keyboard_accessory(void);
extern "C" void cherryim_install_observers(void);

int main(int argc, char * argv[]) {
    // 提前启动 iOS 键盘工具栏隐藏补丁（会在主线程定时尝试）
    cherryim_disable_keyboard_accessory();

    // P4 隐私安全：安装截屏/录屏事件观察者（UIApplicationUserDidTakeScreenshotNotification、
    // UIScreen.capturedDidChangeNotification），事件经 evaluateJavaScript 进入前端焚毁链。
    cherryim_install_observers();

    ffi::start_app();
    return 0;
}
