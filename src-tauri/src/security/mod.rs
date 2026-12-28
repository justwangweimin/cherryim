//! P1/P2 原生安全层：全局手势/热键入口、窗口级防截屏、环境对抗与事件常量。

pub mod env_guard;
pub mod gesture;
pub mod screen_guard;

pub const PRIVACY_GESTURE_EVENT: &str = "privacy-gesture";
pub const SECURITY_CAPTURE_EVENT: &str = "security-screen-capture";
pub const SECURITY_VIOLATION_EVENT: &str = "security-violation";
