# sdk

BORUIX 的第三方开发工具集：**不克隆系统源码**，就能写出并部署一个能在 BORUIX 上运行的程序。

[English](README.en.md)

## 三步走（2026-12-20 端到端验证过）

```text
1) 编译         boruix-sdk/sysroot/bin/boruix-clang  hello.c -o hello.elf
2) 造数据盘     python boruix-sdk/tools/mkdisk.py --src ./app --out data.img
3) 启动         python boruix-sdk/tools/boruix-run.py --iso boruix.iso --disk data.img
```

进系统后从 shell 敲 `/volumes/BORUIX_DATA/3p/hello.elf` 即可运行。

**前置**：宿主上有 `clang`（sysroot 的驱动用它编 C），以及 `qemu-system-x86_64`。

## 你需要的东西（全是产物，不是源码）

| 产物 | 从哪来 | 说明 |
| --- | --- | --- |
| `boruix.iso` | 维护方发布 | 系统本体（LiveCD） |
| `sysroot/` | 维护方发布（`install --prefix` 的产物） | 头文件 / `libc.a` / 链接脚本 / C 驱动 |
| `tools/mkdisk.py` | 本仓 | 把目录打成数据盘（MBR + EXT2） |
| `tools/boruix-run.py` | 本仓 | 用 QEMU 启动 ISO + 数据盘 |

## 为什么 `mkdisk.py` 是**生成**的

EXT2 写入逻辑（块分配、间接表、目录块、MBR）与系统自身的数据盘构建是**同一份语义**。
另写一份就是第二个漂移源。故它由 `tools/tools_build/gen_mkdisk.py` 从
`tools/tools_build/disk.py` 按符号抽取生成，并由 `tools/checks/dist/mkdisk_in_sync.py`
门禁盯着——两层检查：源同步 + **行为等价**（同一内容造盘，两镜像除 superblock 的 16 字节
随机 uuid 外逐字节相同）。

## Rust（std）——2026-12-21 起可用

普通 `fn main()` + `println!` + `String`/`Vec`/`thread`，**不写 `#![no_std]`**：

```text
cargo boruix build --release --sysroot <sysroot>
```

- `cargo-boruix` 随 sysroot 下发：`<sysroot>/bin/cargo-boruix`（也可以 `cargo install --path boruix_std/cargo-boruix`）；
- **sysroot 必须是由** `python tools/main.py install --prefix <dir>` **产出的**——它含 `libstd-compat/`
  与 `x86_64-unknown-boruix-std.json`。**这是交给第三方的东西，不需要系统源码**。
- 目标定义必须带 `"has-thread-local": true`（已在随附的 `-std` 目标里）；缺了它线程会 #PF。

**边界（如实）**：`cfg(target_os = "linux")` 为真、`env::consts::OS == "linux"`——
这是「零 fork 复用上游 std」的取舍；网络（socket）不可用。

## 诚实边界

- 目标定义的上游化（`3P2-4`）只做到**本地 Tier-3 形态**；进入上游 rustc 是外部流程，**未完成**。
- `.so` 生态（`3P5-2`）不做动态库；C 侧只支持静态链接。
- 「开机自动跑某程序」不可用：`init` 的自动化通道 `BORUIX_INIT_RUN` 是**构建期**
  `option_env!` 烘进二进制的，运行期设环境变量无效。第三方用法是从 shell 敲路径。
- ~~Rust 侧仍需 `no_std` + `boruix_std`（std 未移植）~~ **已过时**：2026-12-21 起 **std 可用**，见下节。

## 目录

- `boruix_std/`：`boruix_std` 门面 crate + `boruix_std_macros` + `cargo-boruix` 包装器
- `tools/`：`mkdisk.py`（生成物）+ `boruix-run.py`
- `x86_64-unknown-boruix.json`：目标定义
- `examples/`：`wclite`（Rust）、`three-lines`/`cbreadth`（C）

## 与系统工具的区别

与 [`tools`](https://github.com/BRX-Boruix/tools) 的区别在服务对象：tools 服务系统自身的开发者
（编译内核、打包镜像、验收），本仓库服务第三方开发者。划分规则：**只放「给第三方的东西」**。

## 许可

MIT License，版权归 Yang Borui 所有。详见 [LICENSE](LICENSE)。
