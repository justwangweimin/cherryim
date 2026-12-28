//! P1 原生安全层：全局手势/热键入口、窗口级防截屏与事件常量。

pub mod gesture;
pub mod screen_guard;

pub const PRIVACY_GESTURE_EVENT: &str = "privacy-gesture";
pub const SECURITY_CAPTURE_EVENT: &str = "security-screen-capture";
pub const SECURITY_VIOLATION_EVENT: &str = "security-violation";
