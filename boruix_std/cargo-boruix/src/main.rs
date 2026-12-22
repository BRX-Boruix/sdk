//! cargo-boruix —— 用 sysroot 构建 BORUIX 程序的 cargo 子命令（3P2-2）。
//!
//! 用法：
//! ```text
//! set BORUIX_SYSROOT=<install --prefix 的产物>   (或每次传 --sysroot <dir>)
//! cargo boruix build [--release]
//! ```
//!
//! **它包办了什么**：用户工程里只需要 `Cargo.toml` + `src/main.rs`——不需要
//! `#![no_std]` / `#![no_main]`（经 `-Zcrate-attr` 注入）、不需要 `.cargo/config.toml`
//! （目标定义、链接脚本、TLS 模型、`build-std` 全部由本命令经 `--config` 传入）、
//! 不需要 `build.rs`、不需要自带 `linker.ld`。
//!
//! **为什么用 `--config` 而不是让用户抄一份 .cargo/config.toml**：配置里必须带
//! sysroot 的**绝对路径**；写进仓库就是机器相关的（S01）。由命令在调用点注入，
//! 仓库里的源文件保持机器无关。
//!
//! **为什么注入走目标域**：`-Zcrate-attr` 若经全局 `RUSTFLAGS`，会连带作用于宿主
//! （build script / proc-macro），且与依赖自身已声明的 `#![no_std]` 重复。cargo 的
//! `target.<name>.rustflags` 只作用于目标侧。
use std::env;
use std::path::PathBuf;
use std::process::{exit, Command};

fn die(msg: &str) -> ! {
    eprintln!("cargo-boruix: {}", msg);
    exit(1);
}

fn main() {
    let mut argv: Vec<String> = env::args().collect();
    // cargo 以 `cargo-boruix boruix <子命令> ...` 调用；直接跑时允许省略 "boruix"。
    let rest: Vec<String> = if argv.len() > 1 && argv[1] == "boruix" {
        argv.split_off(2)
    } else {
        argv.split_off(1)
    };

    // ---- 取 sysroot：--sysroot <dir> 优先，其次 BORUIX_SYSROOT ----
    let mut sysroot: Option<String> = env::var("BORUIX_SYSROOT").ok();
    let mut forwarded: Vec<String> = Vec::new();
    let mut it = rest.into_iter();
    while let Some(a) = it.next() {
        if a == "--sysroot" {
            sysroot = it.next();
        } else {
            forwarded.push(a);
        }
    }
    let Some(sysroot) = sysroot else {
        die("缺少 sysroot：传 --sysroot <dir> 或设 BORUIX_SYSROOT（由 `python tools/main.py install --prefix <dir>` 产出）");
    };
    let sysroot = PathBuf::from(sysroot);
    // 规范三元组名（3P2-4）：RUST_TARGET_PATH 指向 sysroot，cargo/rustc 在那里按名查找。
    // 优先使用 **std 兼容目标**（os=linux/env=musl/family=unix）：std 需要它的 cfg 分派，
    // 用 native 目标（os=boruix）会得到 "none of the predicates in this cfg_select"。
    let std_json = sysroot.join("x86_64-unknown-boruix-std.json");
    let used_std_target = std_json.is_file();
    let json = if used_std_target { std_json } else { sysroot.join("x86_64-unknown-boruix.json") };
    let ld = sysroot.join("lib").join("linker.ld");
    if !json.is_file() || !ld.is_file() {
        die(&format!("sysroot 不完整：缺 {} 或 {}", json.display(), ld.display()));
    }
    // 目标名 = json 文件名（不含扩展名）——cargo 对 `--target <path.json>` 即用该名字。
    let name = json
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("boruix")
        .to_string();

    // ---- 目标域 rustflags：注入两个 crate 属性 + TLS 模型 + 链接脚本 ----
    let flags = [
        // rustc 加载**自定义**目标规格要求该旗标（实测报错 "custom targets are unstable and
        // require -Zunstable-options"）。
        "-Zunstable-options".to_string(),
        "-Ztls-model=local-exec".to_string(),
        format!("-Clink-arg=-T{}", ld.display()),
        // std 需要的 C ABI 兼容层与入口（在 sysroot/libstd-compat，独立于 C 用的 libc.a）
        format!("-L{}", sysroot.join("libstd-compat").display()),
    ];
    let toml_list = flags
        .iter()
        .map(|f| format!("{:?}", f))
        .collect::<Vec<_>>()
        .join(", ");
    let cfg = format!("target.{}.rustflags=[{}]", name, toml_list);

    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let mut cmd = Command::new(cargo);
    // 自定义目标需要 build-std（自定义目标没有预编译 core/alloc）与 json-target-spec。
    // 参数层次：`-Z` 与 `--config` 是**全局**选项（在子命令前）；`--target` 是**子命令级**
    // 选项（必须在子命令后）——实测放在子命令前会报 `unexpected argument '--target' found`。
    // 按名使用自定义目标：RUST_TARGET_PATH 指向 sysroot（按名时不需要 -Zjson-target-spec）。
    cmd.env("RUST_TARGET_PATH", &sysroot);
    // **按目标选择 build-std**（2026-12-22 修正）：
    //
    // - `-std` 兼容目标（os=linux）：上游 std 有对应 cfg 分支 ⇒ std,panic_abort；
    // - **原生目标**（os=boruix）：std 对它没有任何 `cfg_select` 分支，
    //   编 std 会满屏 `none of the predicates ... evaluated to true`。
    //   这类程序（`boruix_std` 的 no_std 程序，如 rtld/init/shell）只能 core,alloc。
    //
    // 此前无条件用 std 是我为「公开流程接入 std」做的改动，代价是**打断了 no_std 路径**。
    if used_std_target {
        cmd.args(["-Z", "build-std=std,panic_abort"]);
    } else {
        cmd.args(["-Z", "build-std=core,alloc"]);
    }
    cmd.arg("--config").arg(cfg);
    let Some((sub, tail)) = forwarded.split_first() else {
        die("缺少子命令（例如 `cargo boruix build`）");
    };
    cmd.arg(sub);
    cmd.arg("--target").arg(&name);
    cmd.args(tail);
    let status = cmd.status().unwrap_or_else(|e| die(&format!("无法启动 cargo: {}", e)));
    exit(status.code().unwrap_or(1));
}