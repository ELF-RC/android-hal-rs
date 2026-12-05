[English](README.md) | 中文

# 纯 Rust Android HAL 骨架

传统 Android HAL 开发要配 AOSP 源码树 / Soong、AIDL 编译器、NDK 工具链，再在 `.rc`、VINTF、SELinux 之间来回折腾。
本项目走 **纯 Rust** 路线，全部痛点收成一条命令：

```bash
./build.sh          # → target/.../example-hal-server   单个 HAL 二进制
```

- **接口用 Rust 语法直接声明**（`#[rsbinder::interface]`）：不需要 `.aidl` 文件、不需要 aidl 编译器、不需要 `build.rs`
- **Binder 协议纯 Rust 实现**（[rsbinder](https://crates.io/crates/rsbinder)）：与 Android `libbinder` 的 AIDL wire 格式逐字节兼容，已在 Android 13–16 真机双向验证
- **交叉链接用 Rust 自带 `rust-lld`**：全程不需要下载 / 配置 NDK，不需要 cargo-ndk、Docker、AOSP
- 产物是**完全静态的单个 ELF**（自带 CRT + libc），推到设备直接跑
- 业务逻辑是**空实现**骨架，`TODO` 位置留给你

## 环境要求

- Rust 工具链（`curl https://sh.rustup.rs | sh`）
- `readelf`（binutils，一般系统自带，仅用于产物自检）
- 就这些。

## 一条命令构建

```bash
./build.sh          # arm64（真机 / 模拟器默认）
./build.sh armv7    # 32 位 ARM
./build.sh x86_64   # x86_64 模拟器
./build.sh x86      # 32 位 x86 模拟器
```

产物（以 arm64 为例，约 1.5 MB）：

```
target/aarch64-unknown-linux-musl/release/example-hal-server   # HAL 服务（单二进制）
target/aarch64-unknown-linux-musl/release/example-hal-client   # 调试客户端（可选）
```

### 为什么静态产物可以在 Android 上跑

Binder 是**纯内核 ABI**（`/dev/binderfs` 的 ioctl + mmap），不依赖 bionic 的任何用户态实现。
因此把 Rust 代码连同 musl libc 静态打成一个 ELF，放进 Android 内核就是合法的 HAL 进程——
没有动态链接器依赖、没有 libc 版本兼容问题、没有 NDK。

> 想要动态链接 bionic 的产物（例如需要 `__android_log_print`、JNI 之类 bionic API）时，
> 用 NDK 路线即可：`cargo ndk -t arm64-v8a build --release`（项目代码不变）。
> 纯 HAL 逻辑（binder + ioctl + 文件/socket）不需要 bionic，静态路线更省心。

## 项目结构

```
android-hal-rs/
├── build.sh                      # 一键构建（无 NDK）
├── docs/
│   └── REAL_HAL_GUIDE.md         # ★ 做成真实 HAL 的落地指南（VINTF/SELinux/多 VNDK 设备适配）
├── src/
│   ├── interface.rs              # HAL 接口：Rust 语法声明（等价 .aidl）
│   ├── hal.rs                    # 空实现骨架（TODO 位置）
│   ├── lib.rs
│   └── bin/
│       ├── hal_server.rs         # HAL 服务二进制入口
│       └── hal_client.rs         # 冒烟测试客户端
└── android/                      # 真机集成辅助
    ├── example-hal.rc            # init 服务片段示例
    └── manifest_example_hal.xml  # VINTF manifest fragment 示例
```

## 接口怎么写

`src/interface.rs` —— 写法与 `.aidl` 一一对应，只是换了 Rust 语法：

```rust
#[rsbinder::interface(descriptor = "android.hardware.example.IExampleHal")]
pub trait IExampleHal {
    #[oneway]
    fn ping(&self) -> rsbinder::BinderResult<()>;
    fn getVersion(&self) -> rsbinder::BinderResult<i32>;
}
```

宏生成 `BnExampleHal`（服务端骨架）+ `BpExampleHal`（客户端代理），
与 `.aidl` 路径生成的代码**逐字节一致**，wire 完全兼容 AOSP 的 AIDL 后端。

类型拼写对照（必须与 AIDL 渲染一致，写错宏会直接报错并给出正确拼写）：

| AIDL | Rust (`in` 参数) | Rust (返回值) |
|---|---|---|
| `int` | `i32` | `i32` |
| `boolean` | `bool` | `bool` |
| `String` | `&str` | `String` |
| `byte[]` | `&[u8]` | `Vec<u8>` |
| `Foo` (parcelable) | `&Foo` | `Foo` |
| `@nullable Foo` | `Option<&Foo>` | `Option<Foo>` |
| out 参数 | `&mut T` | — |
| `IFoo` (接口) | `&rsbinder::Strong<dyn IFoo>` | `rsbinder::Strong<dyn IFoo>` |

补充规则：

- `#[oneway]` = AIDL `oneway`（异步，无返回值）
- out 参数写 `&mut T`；需要回传修改加 `#[inout]`
- parcelable / enum 直接用 `#[derive(Parcelable)]` / `#[derive(BinderEnum)]` 声明，同样不需要 `.aidl`
- **方法顺序即事务码顺序**，调换顺序是 wire break（和 `.aidl` 一样），只在尾部追加

## 空实现在哪填

`src/hal.rs`：

```rust
impl IExampleHal for ExampleHal {
    fn ping(&self) -> rsbinder::BinderResult<()> {
        Ok(())          // TODO
    }
    fn getVersion(&self) -> rsbinder::BinderResult<i32> {
        Ok(0)           // TODO
    }
}
```

## 部署到设备

```bash
adb push target/aarch64-unknown-linux-musl/release/example-hal-server /data/local/tmp/
adb shell /data/local/tmp/example-hal-server &     # 注册到 servicemanager
adb shell /data/local/tmp/example-hal-client       # 冒烟测试
```

bring-up 阶段注意：

- 注册到 servicemanager 需要访问 `/dev/binderfs/binder`，通常要求 root 或合适的 SELinux 域；调试可 `adb root` + `setenforce 0`
- 正式 vendor HAL 常驻需要补齐（示例见 `android/`）：
  - init `.rc`（拉起服务）
  - VINTF manifest fragment（声明 `android.hardware.example.IExampleHal/default`）
  - SELinux：`hal_xxx` 域 + `service_contexts` 绑定服务名
- Android 10~16 的 servicemanager 协议差异由 rsbinder 的 `android_10_plus` 覆盖，运行时自动协商

## 主机免设备联调（已内置）

同一套服务/客户端代码，换个参数就走 binder-over-socket（RPC），
不需要 /dev/binderfs、不需要 root、不需要设备：

```bash
cargo build --release                       # 主机直接编
./target/release/example-hal-server rpc     # 终端 1
./target/release/example-hal-client rpc     # 终端 2
# [example-hal-client] connected
#   getVersion() = Ok(0)
#   ping()       = Ok(())
```

不需要主机联调时可用 `--no-default-features` 裁掉 rpc 传输，产物更小。

## 下一步：做成真实 HAL？

见 **[docs/REAL_HAL_GUIDE.md](docs/REAL_HAL_GUIDE.md)**：接口冻结与版本化、VINTF manifest/兼容矩阵、
SELinux 策略样板、init 拉起、测试验收、量产交付，以及**不同 VNDK / 不同 Android 版本设备**的适配矩阵
（核心结论：静态产物零用户态库依赖，VNDK 约束不适用；真要按设备定制的只有 SELinux + VINTF + rc 三件）。

## FAQ

**Q: 为什么不用 HIDL？**
新 HAL 一律推荐 AIDL（Android 11+）；本骨架的 wire 格式就是 AIDL binder 事务。

**Q: 和 AOSP 里的 `aidl_interface` + Rust backend 什么关系？**
同一套 AIDL 语义。AOSP 路线适合随系统镜像在源码树内编译；
本项目适合**脱离 AOSP 源码树**单独产出 HAL 二进制（sideload、bring-up、外挂模块、厂商独立仓）。

**Q: 产物多大？**
arm64 全功能（含 RPC）约 1.5 MB；`--no-default-features` 可再减。
