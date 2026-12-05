#!/usr/bin/env python3
"""
Self-contained Android Bionic ELF linker wrapper using Android SDK build-tools lld.exe.
Links `plugin-geiger-native` (#![no_std] + alloc + BionicAlloc) for arm64-v8a and armeabi-v7a
with 16KB page alignment (-z max-page-size=16384), --no-undefined, and
DT_SONAME = libplugin.geiger_native.so (matching Solar2D Android `require("plugin.geiger_native")`).
"""
import os
import pathlib
import subprocess
import sys


def find_build_tools_dir(workspace_root: pathlib.Path) -> pathlib.Path:
    candidates = []
    local_bt = workspace_root / "android-mod-manager" / ".android-sdk" / "build-tools"
    if local_bt.is_dir():
        candidates.extend(sorted(local_bt.iterdir(), reverse=True))
    for env_var in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        val = os.environ.get(env_var)
        if val:
            bt = pathlib.Path(val) / "build-tools"
            if bt.is_dir():
                candidates.extend(sorted(bt.iterdir(), reverse=True))
    for bt_ver in candidates:
        lld = bt_ver / "lld-bin" / ("lld.exe" if os.name == "nt" else "lld")
        rs_lib = bt_ver / "renderscript" / "lib" / "intermediates" / "arm64-v8a" / "libc.so"
        if lld.is_file() and rs_lib.is_file():
            return bt_ver
    raise FileNotFoundError("Android SDK build-tools with lld and renderscript Bionic sysroot not found")


def main() -> int:
    arch = sys.argv[1]
    args = sys.argv[2:]

    crate_dir = pathlib.Path(__file__).resolve().parent
    workspace_root = crate_dir.parent
    bt_dir = find_build_tools_dir(workspace_root)

    lld = str(bt_dir / "lld-bin" / ("lld.exe" if os.name == "nt" else "lld"))
    abi_dir = "arm64-v8a" if arch == "aarch64" else "armeabi-v7a"
    rust_target = "aarch64-linux-android" if arch == "aarch64" else "armv7-linux-androideabi"
    emul = "aarch64linux" if arch == "aarch64" else "armelf_linux_eabi"
    lib_dir = bt_dir / "renderscript" / "lib" / "intermediates" / abi_dir
    stub_dir = crate_dir / "target" / "android_bionic_stubs" / abi_dir
    stub_dir.mkdir(parents=True, exist_ok=True)

    dl_so = stub_dir / "libdl.so"
    if not dl_so.is_file():
        stub_rs = stub_dir / "dl_stub.rs"
        stub_rs.write_text(
            "#![no_std]\n"
            '#[no_mangle] pub extern "C" fn dlopen() {}\n'
            '#[no_mangle] pub extern "C" fn dlsym() {}\n'
            '#[no_mangle] pub extern "C" fn dlerror() {}\n'
            '#[no_mangle] pub extern "C" fn dlclose() {}\n'
            '#[no_mangle] pub extern "C" fn __android_log_write() {}\n'
            "#[panic_handler] fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }\n",
            encoding="utf-8",
        )
        dl_obj = stub_dir / "dl_stub.o"
        subprocess.run(
            [
                "rustc",
                "--edition=2021",
                "--crate-type=cdylib",
                "--emit=obj",
                "-C",
                "panic=abort",
                "--target",
                rust_target,
                str(stub_rs),
                "-o",
                str(dl_obj),
            ],
            check=True,
        )
        subprocess.run(
            [lld, "-flavor", "gnu", "-m", emul, "-shared", "-soname=libdl.so", str(dl_obj), "-o", str(dl_so)],
            check=True,
        )
        subprocess.run(
            [
                lld,
                "-flavor",
                "gnu",
                "-m",
                emul,
                "-shared",
                "-soname=liblog.so",
                str(dl_obj),
                "-o",
                str(stub_dir / "liblog.so"),
            ],
            check=True,
        )

    compiler_rt = lib_dir / "libcompiler_rt.a"
    for name in ("libgcc.a", "libunwind.a"):
        p = stub_dir / name
        if not p.is_file():
            t_esc = str(compiler_rt).replace("\\", "/")
            p.write_text(f'INPUT("{t_esc}")\n', encoding="utf-8")

    out = [
        lld,
        "-flavor",
        "gnu",
        "-m",
        emul,
        "-shared",
        "-soname=libplugin.geiger_native.so",
        "--no-undefined",
        "-z",
        "max-page-size=16384",
        "-L",
        str(stub_dir),
        "-L",
        str(lib_dir),
    ]
    for a in args:
        if a.startswith("-Wl,"):
            for part in a[4:].split(","):
                if part and part != "--as-needed":
                    out.append(part)
        elif a in ("-shared", "-nodefaultlibs", "-nostartfiles", "-fPIC", "-pie"):
            continue
        elif a.startswith("-m") or a.startswith("-target") or a.startswith("-march"):
            continue
        else:
            out.append(a)

    out.append(str(compiler_rt))
    return subprocess.run(out).returncode


if __name__ == "__main__":
    sys.exit(main())
