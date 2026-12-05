English | [中文](README_zh.md)

# Pure Rust Android HAL Skeleton

Traditional Android HAL development requires an AOSP source tree / Soong, the AIDL compiler and an NDK toolchain — and then wrestling back and forth between `.rc`, VINTF and SELinux.
This project takes the **pure Rust** route and collapses all of that pain into one command:

```bash
./build.sh          # → target/.../example-hal-server   a single HAL binary
```

- **Interfaces declared directly in Rust syntax** (`#[rsbinder::interface]`): no `.aidl` files, no aidl compiler, no `build.rs`
- **Binder protocol implemented in pure Rust** ([rsbinder](https://crates.io/crates/rsbinder)): byte-for-byte compatible with Android `libbinder`'s AIDL wire format, verified bidirectionally on Android 13–16 devices
- **Cross-linking uses Rust's bundled `rust-lld`**: no NDK to download or configure, no cargo-ndk, no Docker, no AOSP
- The artifact is a **fully static single ELF** (bundled CRT + libc); push it to the device and run
- Business logic is an **empty skeleton**, with `TODO` spots left for you

## Requirements

- Rust toolchain (`curl https://sh.rustup.rs | sh`)
- `readelf` (binutils, usually preinstalled; only used for artifact self-checks)
- That's it.

## One-command build

```bash
./build.sh          # arm64 (real device / emulator default)
./build.sh armv7    # 32-bit ARM
./build.sh x86_64   # x86_64 emulator
./build.sh x86      # 32-bit x86 emulator
```

Artifacts (arm64 shown, about 1.5 MB):

```
target/aarch64-unknown-linux-musl/release/example-hal-server   # HAL service (single binary)
target/aarch64-unknown-linux-musl/release/example-hal-client   # debug client (optional)
```

### Why a static artifact runs on Android

Binder is a **pure kernel ABI** (`/dev/binderfs` ioctl + mmap); it does not depend on any userspace implementation in bionic.
So packing Rust code together with musl libc into one static ELF produces a legitimate HAL process on the Android kernel —
no dynamic linker dependencies, no libc version compatibility issues, no NDK.

> If you do need a dynamically linked bionic artifact (for example to use `__android_log_print`, JNI or other bionic APIs),
> take the NDK route: `cargo ndk -t arm64-v8a build --release` (project code unchanged).
> Pure HAL logic (binder + ioctl + file/socket) does not need bionic; the static route is less hassle.

## Project structure

```
android-hal-rs/
├── build.sh                      # one-command build (no NDK)
├── docs/
│   └── REAL_HAL_GUIDE.md         # ★ Guide to turning this into a real HAL (VINTF/SELinux/multi-VNDK adaptation)
├── src/
│   ├── interface.rs              # HAL interface: declared in Rust syntax (equivalent to .aidl)
│   ├── hal.rs                    # empty implementation skeleton (TODO spots)
│   ├── lib.rs
│   └── bin/
│       ├── hal_server.rs         # HAL server binary entry point
│       └── hal_client.rs         # smoke-test client
└── android/                      # on-device integration helpers
    ├── example-hal.rc            # sample init service snippet
    └── manifest_example_hal.xml  # sample VINTF manifest fragment
```

## How to write the interface

`src/interface.rs` — maps one-to-one to `.aidl`, just expressed in Rust syntax:

```rust
#[rsbinder::interface(descriptor = "android.hardware.example.IExampleHal")]
pub trait IExampleHal {
    #[oneway]
    fn ping(&self) -> rsbinder::BinderResult<()>;
    fn getVersion(&self) -> rsbinder::BinderResult<i32>;
}
```

The macro generates `BnExampleHal` (server skeleton) + `BpExampleHal` (client proxy),
**byte-for-byte identical** to the code generated from the `.aidl` path, fully wire-compatible with AOSP's AIDL backend.

Type mapping (must match AIDL rendering; a wrong spelling makes the macro fail and report the correct spelling):

| AIDL | Rust (`in` parameter) | Rust (return value) |
|---|---|---|
| `int` | `i32` | `i32` |
| `boolean` | `bool` | `bool` |
| `String` | `&str` | `String` |
| `byte[]` | `&[u8]` | `Vec<u8>` |
| `Foo` (parcelable) | `&Foo` | `Foo` |
| `@nullable Foo` | `Option<&Foo>` | `Option<Foo>` |
| out parameter | `&mut T` | — |
| `IFoo` (interface) | `&rsbinder::Strong<dyn IFoo>` | `rsbinder::Strong<dyn IFoo>` |

Additional rules:

- `#[oneway]` = AIDL `oneway` (asynchronous, no return value)
- out parameters are `&mut T`; add `#[inout]` when the modification must be sent back
- parcelable / enum are declared directly with `#[derive(Parcelable)]` / `#[derive(BinderEnum)]`, again no `.aidl`
- **Method order is transaction-code order**; reordering is a wire break (same as `.aidl`), only append at the end

## Where to fill in the empty implementation

`src/hal.rs`:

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

## Deploying to a device

```bash
adb push target/aarch64-unknown-linux-musl/release/example-hal-server /data/local/tmp/
adb shell /data/local/tmp/example-hal-server &     # register with servicemanager
adb shell /data/local/tmp/example-hal-client       # smoke test
```

Notes for the bring-up phase:

- Registering with servicemanager requires access to `/dev/binderfs/binder`, which usually needs root or a suitable SELinux domain; for debugging use `adb root` + `setenforce 0`
- A production vendor HAL daemon needs the following (examples in `android/`):
  - init `.rc` (start the service)
  - VINTF manifest fragment (declares `android.hardware.example.IExampleHal/default`)
  - SELinux: a `hal_xxx` domain + `service_contexts` binding for the service name
- servicemanager protocol differences across Android 10–16 are covered by rsbinder's `android_10_plus`, negotiated automatically at runtime

## Host-side testing without a device (built in)

The same server/client code switches to binder-over-socket (RPC) with a different argument —
no `/dev/binderfs`, no root, no device:

```bash
cargo build --release                       # build on the host
./target/release/example-hal-server rpc     # terminal 1
./target/release/example-hal-client rpc     # terminal 2
# [example-hal-client] connected
#   getVersion() = Ok(0)
#   ping()       = Ok(())
```

When you don't need host testing, use `--no-default-features` to drop the rpc transport and get a smaller artifact.

## Next steps: make it a real HAL?

See **[docs/REAL_HAL_GUIDE.md](docs/REAL_HAL_GUIDE.md)** (Chinese): interface freezing and versioning, VINTF manifest/compatibility matrix,
SELinux policy templates, init startup, test acceptance, production delivery, and the adaptation matrix for
**different VNDK / Android versions** (core conclusion: static artifacts have zero userspace library dependencies, so VNDK constraints don't apply;
only SELinux + VINTF + rc need per-device customization).

## FAQ

**Q: Why not HIDL?**
New HALs should always use AIDL (Android 11+); this skeleton's wire format is exactly AIDL binder transactions.

**Q: How does this relate to `aidl_interface` + the Rust backend in AOSP?**
Same AIDL semantics. The AOSP route is suited to building inside the source tree along with the system image;
this project is for producing a HAL binary **outside the AOSP source tree** (sideload, bring-up, out-of-tree modules, vendor standalone repos).

**Q: How big is the artifact?**
arm64 with all features (including RPC) is about 1.5 MB; `--no-default-features` reduces it further.
