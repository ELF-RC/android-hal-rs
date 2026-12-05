//! HAL 空实现骨架 —— 业务逻辑全部留空，等你填。
use crate::interface::IExampleHal;
use rsbinder::Interface;

/// HAL 服务实现体。一个进程可以挂多个接口（多 `impl` 多个 trait）。
#[derive(Default)]
pub struct ExampleHal;

impl ExampleHal {
    pub fn new() -> Self {
        Self::default()
    }
}

/// 本地 binder 对象的必要标记 trait。
impl Interface for ExampleHal {}

impl IExampleHal for ExampleHal {
    fn ping(&self) -> rsbinder::BinderResult<()> {
        // TODO: 实现探活逻辑
        Ok(())
    }

    fn getVersion(&self) -> rsbinder::BinderResult<i32> {
        // TODO: 返回真实版本号
        Ok(0)
    }
}
