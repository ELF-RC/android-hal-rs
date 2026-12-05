//! android-hal-rs —— 纯 Rust Android HAL 骨架。
//!
//! - `interface` : Rust 语法声明的 HAL 接口（等价 .aidl）
//! - `hal`       : 空实现骨架
pub mod hal;
pub mod interface;

pub use hal::*;
pub use interface::*;

/// 服务注册名。Android 侧约定 `<接口 descriptor>/default`。
pub const SERVICE_NAME: &str = "android.hardware.example.IExampleHal/default";
