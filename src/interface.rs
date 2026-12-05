//! HAL 接口定义 —— 用 Rust 语法直接声明，语义等价于 `.aidl`。
//!
//! `#[rsbinder::interface]` 会生成与 AIDL 后端逐字节一致的代码：
//! trait `IExampleHal` + 服务端骨架 `BnExampleHal` + 客户端代理 `BpExampleHal`。
//! 事务码按声明顺序编号，**调整方法顺序属于 wire break**（与 .aidl 相同）。
//!
//! 类型写法必须与 .aidl 的渲染拼写一致，常用对照：
//!   int → i32, boolean → bool, String → &str / String, byte[] → &[u8] / Vec<u8>,
//!   out 参数 → &mut T, #[inout] 参数 → &mut T, oneway → #[oneway]
//! 完整表见 rsbinder-macros 的 TYPES.md。

/// HAL 接口。descriptor 与客户端查找的接口名一致，跨 crate 共享时必须显式指定。
#[rsbinder::interface(descriptor = "android.hardware.example.IExampleHal")]
pub trait IExampleHal {
    /// 连通性探活。
    #[oneway]
    fn ping(&self) -> rsbinder::BinderResult<()>;

    /// 返回 HAL 实现版本。空实现骨架固定返回 0。
    fn getVersion(&self) -> rsbinder::BinderResult<i32>;

    // ------------------------------------------------------------------
    // TODO: 在这里追加你的 HAL 方法，例如：
    //   fn read(&self, sensor: i32, out: &mut Vec<f32>) -> rsbinder::BinderResult<()>;
    //   fn setCallback(&self, cb: &rsbinder::Strong<dyn IExampleHalCallback>)
    //       -> rsbinder::BinderResult<()>;
    // ------------------------------------------------------------------
}
