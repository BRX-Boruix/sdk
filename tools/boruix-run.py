#!/usr/bin/env python3
"""启动 BORUIX（官方 ISO + 可选自定义数据盘）—— 给**第三方**用的最小启动器。

## 为什么需要它

系统自带的 `tools/main.py br` 假设你**身在源码树里**：它会构建内核、重建数据盘、
按仓库约定找 ISO。第三方手里只有两个产物——官方 `boruix.iso` 和自己用
`mkdisk.py` 造的数据盘——不需要也不应该拿到仓库。

本脚本只做一件事：把 QEMU 拉起来，把这两个盘挂对。

## 用法

    python boruix-run.py --iso boruix.iso
    python boruix-run.py --iso boruix.iso --disk data.img
    # 进系统后从 shell 里跑：/volumes/BORUIX_DATA/3p/hello.elf

## 前置

- QEMU 的 `qemu-system-x86_64`：用 `--qemu <路径>` 或环境变量 `BORUIX_QEMU` 指定，
  否则在 PATH 上找。版本没要求（实测 9.2 与 11.1 都可）。

## 为什么没有「启动后自动跑某程序」这个开关

`init` 的自动化通道（`BORUIX_INIT_RUN`）是**构建期**经 `option_env!` 烘进二进制的
（见 `init/build.rs`），**运行期设环境变量对它无效**。所以「开机自动跑某个程序」
只能由构建 ISO 的人决定，不是启动器的能力。第三方用法：进系统后从 shell 敲路径。

## 盘拓扑（与仓库内构建脚本同一约定，不另立一套）

- ISO 走 `-cdrom`，数据盘走 `-hda`（IDE 主盘），`-boot order=d` 从光盘启动；
- 数据盘是 MBR + EXT2，由 `mkdisk.py` 产出，与系统自带数据盘**同一实现**。
"""
import argparse
import os
import shlex
import shutil
import subprocess
import sys

QEMU_NAME = "qemu-system-x86_64"


def find_qemu(explicit):
    if explicit:
        if not os.path.isfile(explicit):
            sys.stderr.write("[run] --qemu 指向的文件不存在: " + explicit + "\n")
            return None
        return explicit
    env = os.environ.get("BORUIX_QEMU")
    if env and os.path.isfile(env):
        return env
    found = shutil.which(QEMU_NAME)
    if found:
        return found
    for base in (os.environ.get("ProgramFiles"), os.environ.get("ProgramW6432")):
        if not base:
            continue
        cand = os.path.join(base, "qemu", QEMU_NAME + ".exe")
        if os.path.isfile(cand):
            return cand
    return None


def build_cmd(args, qemu):
    cmd = [qemu, "-cdrom", args.iso]
    if args.disk:
        # IDE 主盘 = 数据盘；ISO 走 -cdrom（次通道），两者不冲突。
        cmd += ["-hda", args.disk]
    cmd += ["-boot", "order=d", "-m", args.mem]
    cmd += ["-smp", str(args.smp)]
    cmd += ["-netdev", "user,id=net0", "-device", "e1000,netdev=net0"]
    if args.serial:
        cmd += ["-serial", "stdio"]
    if args.qemu_extra:
        cmd += shlex.split(args.qemu_extra)
    return cmd


def main(argv):
    ap = argparse.ArgumentParser(description="启动 BORUIX（官方 ISO + 可选数据盘）")
    ap.add_argument("--iso", required=True, help="官方 boruix.iso 路径")
    ap.add_argument("--disk", default=None, help="数据盘镜像（mkdisk.py 产出）；省略 = 纯 LiveCD")
    ap.add_argument("--mem", default="512M", help="内存（默认 512M；宿主内存紧张时吃不下 1G）")
    ap.add_argument("--smp", type=int, default=4, help="vCPU 数（默认 4）")
    ap.add_argument("--no-serial", dest="serial", action="store_false", help="不把串口接到终端")
    ap.add_argument("--qemu", default=None, help="qemu-system-x86_64 路径")
    ap.add_argument("--qemu-extra", default=os.environ.get("BORUIX_QEMU_EXTRA", ""),
                    help="原样追加到 QEMU 命令行（调试用，例如 -qmp ...）")
    ap.set_defaults(serial=True)
    ah = ap.parse_args(argv)

    if not os.path.isfile(ah.iso):
        sys.stderr.write("[run] --iso 不存在: " + ah.iso + "\n")
        return 2
    if ah.disk and not os.path.isfile(ah.disk):
        sys.stderr.write("[run] --disk 不存在: " + ah.disk + "（先用 mkdisk.py 造盘）\n")
        return 2

    qemu = find_qemu(ah.qemu)
    if not qemu:
        sys.stderr.write("[run] 找不到 " + QEMU_NAME + "：用 --qemu <路径> 或设 BORUIX_QEMU\n")
        return 2

    env = dict(os.environ)
    cmd = build_cmd(ah, qemu)
    sys.stdout.write("[run] " + " ".join(cmd) + "\n")
    sys.stdout.flush()
    return subprocess.run(cmd, env=env).returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
