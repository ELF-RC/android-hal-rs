# 从骨架到真实 HAL：落地指南（含不同 VNDK / Android 版本设备适配）

骨架项目解决的是「怎么编出来」；本文解决的是「怎么让它成为设备上被 framework 正式使用的 HAL」，
以及**一台 HAL 二进制如何覆盖不同 VNDK / 不同 Android 版本的设备**。

---

## 0. 先理解一件事：这个 HAL 和 VNDK 的关系

传统 vendor 进程的兼容性约束主要来自 **Treble 的库依赖规则**：

- vendor 分区的进程只能链接 **VNDK / VNDK-SP / LLNDK / Vendor NDK** 白名单里的系统库；
- 设备的 `ro.vndk.version` 决定它能用哪一版 VNDK，GSI/VTS 会校验；
- 跨版本升级 system 镜像时，VNDK 版本不匹配 = 链接失败 / VTS 不过。

而本项目的产物是 **完全静态的单 ELF**（musl 自带 CRT + libc，Binder 走内核 ABI）：

> 它**不链接任何 system/vendor 用户态库** —— 没有 VNDK、没有 LLNDK、没有 NDK、没有 bionic。
> 因此 VNDK 版本、VNDK APEX、`ro.vndk.version`、库符号版本……这些约束对它**全部不适用**。

Google 也已确认 VNDK 走向淘汰（Android 14 QPR3 起 `ro.vndk.version` 移除，改用
**Vendor API level / VSR / vendor freeze** 管理 vendor 兼容性）。对纯内核 ABI 的 HAL 来说，
无论老的 VNDK 26~33 设备还是新的 vendor-freeze 设备，**同一个二进制都能跑**。

### 那「不同设备」真正要适配的是什么？

| 维度 | 是否随设备变化 | 处理方式 |
|---|---|---|
| CPU 架构（arm64/armv7/x86_64/x86） | ✅ | 每个 arch 出一个产物（`./build.sh <arch>`） |
| Binder 内核接口（binderfs vs /dev/binder，servicemanager 协议） | ✅（按 Android 版本） | rsbinder `android_10_plus` 运行时自动协商，无需代码分支 |
| SELinux 策略（域、上下文、宏名） | ✅ | 每个设备/平台的 sepolicy 目录里补规则（§3） |
| VINTF 声明（manifest / 兼容矩阵 / FCM 版本） | ✅ | 每个设备补 manifest fragment（§2） |
| init 拉起方式 | ✅（基本相同） | `.rc` 模板微调（§4） |
| HAL 二进制本身 | ❌ | 同一产物覆盖所有同架构设备 |
| VNDK 版本 | ❌ | 不适用（零用户态库依赖） |

---

## 1. 接口做成「正式版」

### 1.1 命名与 descriptor

- 包名跟厂商域名反写：`com.xiaomi.hardware.xxx`，或跟随 AOSP 约定 `android.hardware.xxx`；
- `descriptor` 一旦发布**不可更改**（它是客户端 `getService` 的查找键）；
- 服务实例名固定用 `/default`，多实例才增加（`/slot0`、`/slot1`…）。

### 1.2 版本化（对齐 AIDL stable 规范）

AIDL stable 接口的标准做法，在 Rust 侧同样手工实现即可：

```rust
#[rsbinder::interface(descriptor = "com.xiaomi.hardware.example.IExampleHal")]
pub trait IExampleHal {
    /// 标准版本协商方法（AIDL 约定）
    fn getInterfaceVersion(&self) -> rsbinder::BinderResult<i32>;
    fn getInterfaceHash(&self) -> rsbinder::BinderResult<String>;

    fn getVersion(&self) -> rsbinder::BinderResult<i32>;

    // ---- 只能在尾部追加，永不重排、永不删除 ----
}
```

冻结规则（与 `.aidl` 的 `aidl_api/` 快照纪律一致）：

1. **只在尾部加方法**——事务码按声明顺序编号，重排 = wire break；
2. 既有方法**不改签名**（参数/返回值/方向都是 wire 的一部分）；
3. 不删方法——废弃就留着返回错误码；
4. 每次冻结记录 `getInterfaceHash`（对方法签名文本取 hash），客户端可校验版本；
5. 枚举只加新值；parcelable 只加新字段且新字段可缺省。

### 1.3 稳定性标记

AIDL 的 `stability = "vintf"` 含义：该接口进入 VINTF 兼容性承诺。
脱离 AOSP 树的实现没有编译期检查，靠**纪律 + 版本号**保证同样语义；
VINTF manifest 里的 `<version>` 要和你承诺的接口版本一致（§2）。

---

## 2. VINTF：让 framework 认识你的 HAL

每个设备需要一个 **manifest fragment**（骨架里有模板 `android/manifest_example_hal.xml`）：

```xml
<manifest version="2.0" type="device">
    <hal format="aidl">
        <name>com.xiaomi.hardware.example</name>
        <version>1</version>
        <fqname>IExampleHal/default</fqname>
    </hal>
</manifest>
```

要点：

- 编入 **vendor 分区**：`/vendor/etc/vintf/manifest/`（碎片自动合并进 device manifest）；
- `<version>` 是**接口版本**（§1.2 的 VERSION），不是 Android 版本；
- 如果 framework 侧有客户端**要求**该 HAL 必须存在（mandatory），还要把它加进
  **compatibility matrix**（设备树里 `DEVICE_FRAMEWORK_COMPATIBILITY_MATRIX_FILE` 或
  `DEVICE_PRODUCT_COMPATIBILITY_MATRIX_FILE` 指向的 xml）：

```xml
<hal format="aidl" optional="false">
    <name>com.xiaomi.hardware.example</name>
    <version>1</version>
    <interface>
        <name>IExampleHal</name>
        <instance>default</instance>
    </interface>
</hal>
```

- **frozen 陷阱**（AOSP 构建常见报错）：
  `Removing HAL from the manifest because it is declaring V1 of a new unfrozen interface`
  ——AOSP 树内构建要求接口先冻结（`aidl_api` 快照 + `frozen: true`）才允许进 manifest。
  树外 sideload/自带构建无此检查，但要自己保证 §1.2 纪律；
- 校验命令（设备上）：

```bash
adb shell dumpsys -l | grep -i vintf
adb shell lshal                  # 列出已注册 HAL（AIDL/HIDL）
adb shell cmd package list libraries 2>/dev/null | true
# 或 vintf 校验工具（AOSP 树内）：vintf_object / check_vintf_all
```

---

## 3. SELinux：每个平台必须补的部分

Android 8+ 强制 enforcing，HAL 进程要自己的域。样板（设备 sepolicy 目录，
如 `device/<vendor>/<device>/sepolicy/vendor/`）：

```te
# ---- hal_example.te：HAL 侧域 ----
type hal_example, hal_type;            # 或用 hal_attribute(example) 宏自动生成 client/server 属性
type hal_example_default, domain;
type hal_example_default_exec, vendor_file_type, file_type, exec_type;

hal_server_domain(hal_example_default, hal_example)
init_daemon_domain(hal_example_default)

binder_use(hal_example_default)                        # 与 servicemanager 通信
hal_attribute_service(hal_example, hal_example_service) # 允许注册服务
```

```te
# ---- 客户端侧（如 system 进程需要调用） ----
binder_call(system_server, hal_example_default)
hal_client_domain(system_server, hal_example)
```

```
# ---- service_contexts（AIDL 服务名绑定类型） ----
com.xiaomi.hardware.example.IExampleHal/default u:object_r:hal_example_service:s0
```

```te
# ---- file_contexts ----
/vendor/bin/example-hal-server    u:object_r:hal_example_default_exec:s0
```

不同 Android 版本的注意点：

- **Android 11+（binderfs）**：进程打开的是 `/dev/binderfs/binder`，域里加 `binder_use` 即可；
  部分老策略宏在新版本改名（`binder_call` 参数语义没变）；
- **Android 10 及以下**：legacy `/dev/binder` + 可能的 `hwservicemanager`（HIDL 时代）；
  AIDL 服务注册到 `servicemanager` 没问题，但旧 framework 客户端如果只认 HIDL，就得另行适配；
- **neverallow**：vendor 域禁止访问 system 私有域是全局规则，别试图绕；
  需要跨 system/vendor 调用一律走 binder；
- 上手调试顺序：bring-up 阶段 `adb shell setenforce 0` 先验证功能，再回头补策略、恢复 enforcing，
  `adb shell dmesg | grep avc` 看缺哪条 allow。

---

## 4. init 拉起（常驻 / 按需）

骨架里 `android/example-hal.rc` 是常驻示例。两种形态：

```rc
# 常驻：开机即起
service example-hal /vendor/bin/example-hal-server
    class hal
    user system
    group system
    oneshot        # 崩溃不自动重启；要去掉 oneshot 让 init 拉活
```

```rc
# 按需（lazy HAL）：由第一次 getService 触发
service example-hal /vendor/bin/example-hal-server
    class hal
    user system
    group system
    disabled
on property:vendor.example.hal.enable=1
    start example-hal
```

rsbinder 侧配合 `lazy_service` 模块（LazyServiceRegistrar，aidl_lazy_service 语义）：
引用计数归零后退出，由 init 按需再拉起——省驻留内存，适合低频 HAL。
发布到 `/vendor/etc/init/`，或编入 vendor 分区构建。

---

## 5. 不同 VNDK / 不同 Android 版本设备的适配矩阵

同一份代码、同一个（同架构）二进制，落到不同年代的设备上：

| 设备年代 | 典型版本 | 需要做的事 | 二进制是否要重出 |
|---|---|---|---|
| Android 10（VNDK 29） | 老项目 | legacy binder 设备 + 老 servicemanager 协议（rsbinder 自动）；SELinux 宏按老版本写；HIDL 客户端需另行适配 | 同架构不用 |
| Android 11–12（VNDK 30–31） | 在售机型 | binderfs + AIDL HAL 标准流程（§2–§4 全套） | 同架构不用 |
| Android 13–14（VNDK 33，走向 vendor freeze） | 主力新机 | 同上；注意 AOSP 树内构建的 frozen 接口要求；`ro.vndk.version` 逐步移除 | 同架构不用 |
| Android 15 | 新机 | servicemanager 协议有 renumbering（rsbinder `android_15` 同时覆盖两种编号） | 同架构不用 |
| Android 16+ | 新机 | 协议与 15 相同；VSR/vendor API level 按新要求过 | 同架构不用 |

### 需要按设备定制的三件事（建议做成模板 + 生成器）

1. **SELinux 策略**：随设备/平台 sepolicy 目录提交；把 §3 样板参数化（HAL 名、域名、服务名）；
2. **VINTF fragment**：manifest（+ 必要时 compatibility matrix），随设备树提交；
3. **init rc**：服务名、用户/组、启动时机。

> 量产建议：一个仓库出 4 个架构产物（`./build.sh arm64 / armv7 / x86_64 / x86`），
> sepolicy + rc + vintf 做成 per-device 模板，CI 里跑「矩阵构建 + 静态检查」。
> 升级 system 镜像（GSI / 跨版本 OTA）不需要动 HAL 二进制——它零用户态依赖。

### 与 system 侧交互的边界（唯一真正的版本敏感点）

二进制不依赖 VNDK，但**行为**要遵守 vendor 兼容规则：

- 只通过 **binder 接口**和 framework 交互，不直接读写 system 私有目录/属性；
- 系统属性：vendor 侧只碰 `vendor.*` / `persist.vendor.*`（compatible property 规则）；
- 需要新内核能力（如新 ioctl、新 binderfs 挂载点）时按 **VSR（Vendor Software Requirements）**
  对应 vendor API level 检查——这是「不同 vendor freeze 版本」真正要对表的地方；
- SELinux 策略在新版本可能收紧（neverallow 变严），升级大版本后重跑 enforcing 测试。

---

## 6. 测试与验收

- **功能**：自带 `example-hal-client` 就是冒烟测试；正式项目扩展成完整客户端回归套件；
- **跨进程正确性**：主机 RPC 回环（`server rpc` + `client rpc`）跑 CI，不需要设备；
- **真机矩阵**：每类设备至少验证——
  1. 注册成功（`lshal` / `dumpsys` 可见）；
  2. 调用往返 + 压力（并发线程、oneway 风暴）；
  3. 进程被杀后行为（lazy 拉起 / init 重启策略）；
  4. SELinux enforcing 下全功能 + `dmesg` 无新增 avc；
  5. 开机/关机/休眠唤醒稳定性（HAL 随 vendor 休眠策略）；
- **VTS**：VTS 只覆盖 AOSP 定义的接口；自定义 HAL 需要自建 VTS-like 测试
  （可复用 VTS 的 binder 测试框架思路：进程外客户端 + 断言）；
- **dump 能力**：实现 `dumpsys` 风格的调试方法（返回内部状态字符串），线上排障全靠它。

---

## 7. 交付形态

| 形态 | 适用 | 说明 |
|---|---|---|
| adb sideload / 独立升级包 | bring-up、外挂模块 | `push + rc + setenforce 0` 起步最快 |
| vendor 分区预置 | 量产 | `PRODUCT_COPY_FILES` 或 AOSP 树内 `cc_prebuilt_binary`（`vendor: true`）把产物放进 `/vendor/bin`，rc/sepolicy/vintf 随设备树编入 |
| AOSP 树内源码构建 | 需要和系统镜像一起签名/校验 | 把仓库挂进 `vendor/` 下，用 `rust_binary` 或 prebuilt 模块声明；接口冻结纪律同 §1.2 |

树内集成的 `Android.bp` 示意（prebuilt，不需要 Soong 编 Rust）：

```bp
cc_prebuilt_binary {
    name: "example-hal-server",
    srcs: ["prebuilts/example-hal-server-arm64"],
    compile_multilib: "64",
    vendor: true,          // 或 device_specific: true
    strip: { none: true }, // 静态产物保持原样
}
```

配合 `PRODUCT_PACKAGES += example-hal-server` + `PRODUCT_COPY_FILES`（rc/vintf/sepolicy）即可随镜像出厂。

---

## 8. 常见坑速查

| 现象 | 原因 | 处理 |
|---|---|---|
| `getService` 返回 null | 服务名/实例名不一致；或 SELinux 拦截 | 核对 descriptor 与 `/default`；看 avc 日志 |
| 注册成功但客户端版本不对 | 接口改过签名没递增版本 | 遵守 §1.2 冻结纪律，新增方法只加尾部 |
| manifest 被构建系统丢弃 | AOSP 树内要求接口 frozen | 冻结接口（aidl_api 快照）再进 manifest |
| 升级 system 后 HAL 不见了 | compatibility matrix 没声明 mandatory | 补 DEVICE_FRAMEWORK_COMPATIBILITY_MATRIX_FILE |
| Android 15 设备调用错乱 | servicemanager 协议 renumber | 确保 rsbinder 开启 `android_15`（`android_10_plus` 已含） |
| enforcing 下起不来 | 缺域/缺 allow | §3 样板 + `dmesg | grep avc` 逐条补 |
