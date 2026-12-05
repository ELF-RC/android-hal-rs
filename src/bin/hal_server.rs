//! HAL 服务入口：向 servicemanager 注册服务并进入 binder 线程池。
//!
//! 用法：
//!   ./example-hal-server                # kernel binder（设备上，默认）
//!   ./example-hal-server rpc            # Unix socket RPC（主机免设备联调）
//!   ./example-hal-server unix:///tmp/x.sock#name   # 或任意 endpoint URI
use android_hal_rs::{ExampleHal, BnExampleHal, SERVICE_NAME};
use rsbinder::{serve, Uri};

const RPC_SOCKET_URI: &str = "unix:///tmp/example-hal.sock";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // kernel binder 需要 /dev/binderfs + 运行中的 servicemanager；
    // RPC 不需要任何内核设施，同一套服务代码换个 URI 即可。
    let uri = match std::env::args().nth(1).as_deref() {
        Some("kernel") | None => Uri::kernel(),
        Some("rpc") => RPC_SOCKET_URI.parse::<Uri>()?,
        Some(u) => u.parse::<Uri>()?,
    };

    println!("[example-hal] starting, serving {SERVICE_NAME} at {uri}");

    serve(uri)?
        .add(SERVICE_NAME, BnExampleHal::new_binder(ExampleHal::new()))?
        .run()?;

    Ok(())
}
