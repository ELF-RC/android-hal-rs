//! 调试用客户端：连接 HAL 服务并做冒烟测试。
//!
//! 用法（与服务端选择同一传输）：
//!   ./example-hal-client                # kernel binder（设备上，默认）
//!   ./example-hal-client rpc            # Unix socket RPC（主机免设备联调）
//!   ./example-hal-client unix:///tmp/x.sock#name
use android_hal_rs::{IExampleHal, SERVICE_NAME};
use rsbinder::{connect, Strong, Uri};

const RPC_SOCKET_URI: &str = "unix:///tmp/example-hal.sock";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = match std::env::args().nth(1).as_deref() {
        Some("kernel") | None => Uri::kernel(),
        Some("rpc") => RPC_SOCKET_URI.parse::<Uri>()?,
        Some(u) => u.parse::<Uri>()?,
    };

    // 等服务注册完成后取代理并做接口类型转换
    let hal: Strong<dyn IExampleHal> = connect(base.with_service(SERVICE_NAME))?;

    println!("[example-hal-client] connected");
    println!("  getVersion() = {:?}", hal.getVersion());
    println!("  ping()       = {:?}", hal.ping());

    Ok(())
}
