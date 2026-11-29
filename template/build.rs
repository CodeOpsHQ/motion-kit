// SPDX-License-Identifier: MIT
//! Builds the bundled x264 encoder (feature `builtin-x264`, on by default) from the vendored
//! source in vendor/, plus a small C shim (src/x264_shim.c) that the Rust code calls.
//!
//! Needs a C compiler, make, a POSIX shell and tar (with bzip2). On x86/x86_64, `nasm` makes x264
//! several times faster and is used when found; on ARM the assembly needs no extra tool. Build without it: `cargo build --no-default-features`.
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(x264)");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/x264_shim.c");
    println!("cargo:rerun-if-changed=vendor/x264-stable.tar.bz2");
    println!("cargo:rerun-if-env-changed=PATH");
    println!("cargo:rerun-if-changed=src/cxx_rt.c");
    compress_fonts();
    let target = env::var("TARGET").unwrap();
    // OpenH264 is C++. When the build opts out of libstdc++ by setting CXXSTDLIB_<target> to ""
    // (build-static.sh for musl, which has no libstdc++; the Windows CI job, so the .exe needs no
    // MinGW DLLs), provide the few C++ runtime functions OpenH264 uses (src/cxx_rt.c).
    let stdlib_var = format!("CXXSTDLIB_{}", target.replace('-', "_"));
    println!("cargo:rerun-if-env-changed={stdlib_var}");
    let no_cxx_stdlib = env::var(&stdlib_var).is_ok_and(|v| v.is_empty());
    if no_cxx_stdlib && env::var_os("CARGO_FEATURE_BUILTIN_OPENH264").is_some() {
        // whole-archive: the linker sees this library before OpenH264, which needs its symbols
        cc::Build::new().file("src/cxx_rt.c").cargo_metadata(false).compile("cxxrt");
        println!("cargo:rustc-link-search=native={}", env::var("OUT_DIR").unwrap());
        println!("cargo:rustc-link-lib=static:+whole-archive=cxxrt");
    }
    if env::var_os("CARGO_FEATURE_BUILTIN_X264").is_none() {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let prefix = out.join("x264");
    let lib = prefix.join("lib").join("libx264.a");
    // x264's x86 assembly needs nasm; on ARM (and others) it is assembled by the C compiler
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let needs_nasm = arch == "x86_64" || arch == "x86";
    let use_asm = !needs_nasm || Command::new("nasm").arg("-v").output().is_ok_and(|o| o.status.success());
    let stamp = out.join(format!("x264-built-{}", if use_asm { "asm" } else { "noasm" }));
    if !(lib.exists() && stamp.exists()) {
        build_x264(&out, &prefix, use_asm);
        std::fs::write(&stamp, "").unwrap();
    }
    cc::Build::new().file("src/x264_shim.c").include(prefix.join("include")).warnings(false).compile("x264shim");
    println!("cargo:rustc-link-search=native={}", prefix.join("lib").display());
    println!("cargo:rustc-link-lib=static=x264");
    // musl's libc.a (linked by Rust itself) already contains pthread and libm; asking for them
    // again makes the linker pick up the host's glibc libm.a ("undefined reference to errno").
    let musl = target.contains("musl");
    if !target.contains("msvc") && !musl {
        // x264 uses POSIX threads; on MinGW link winpthreads statically (no libwinpthread-1.dll)
        println!("cargo:rustc-link-lib={}pthread", if target.contains("windows") { "static=" } else { "" });
    }
    if !target.contains("windows") && !musl {
        println!("cargo:rustc-link-lib=m");
    }
    if target.contains("linux") && !target.contains("musl") {
        println!("cargo:rustc-link-lib=dl");
    }
    println!("cargo:rustc-cfg=x264");
}

fn run(cmd: &mut Command, what: &str) {
    let status = cmd.status().unwrap_or_else(|e| panic!("{what}: could not start ({e}). The bundled x264 needs a C compiler, make, sh and tar; or build with --no-default-features"));
    if !status.success() {
        panic!("{what} failed ({status}). Build without the bundled encoder: cargo build --no-default-features");
    }
}

fn build_x264(out: &Path, prefix: &Path, use_asm: bool) {
    let src_root = out.join("x264-src");
    let _ = std::fs::remove_dir_all(&src_root);
    std::fs::create_dir_all(&src_root).unwrap();
    let tarball = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("vendor/x264-stable.tar.bz2");
    run(Command::new("tar").arg("xjf").arg(&tarball).arg("-C").arg(&src_root), "extracting vendor/x264-stable.tar.bz2");
    let src = src_root.join("x264-stable");

    // use the same C compiler cargo would (matters when cross-compiling, e.g. to musl)
    let cc = cc::Build::new().get_compiler();
    let mut conf = Command::new("sh");
    conf.current_dir(&src)
        .arg("./configure")
        .arg(format!("--prefix={}", prefix.display()))
        .args(["--enable-static", "--enable-pic", "--disable-cli", "--disable-opencl", "--bit-depth=8", "--chroma-format=420"])
        .args(["--disable-avs", "--disable-swscale", "--disable-lavf", "--disable-ffms", "--disable-gpac", "--disable-lsmash"])
        .env("CC", cc.path());
    let host = env::var("HOST").unwrap();
    let target = env::var("TARGET").unwrap();
    if host != target {
        conf.arg(format!("--host={}", target.replace("-unknown", "")));
    }
    if !use_asm {
        println!("cargo:warning=nasm not found: building x264 without assembly (encoding will be several times slower). Install nasm and rebuild for full speed.");
        conf.arg("--disable-asm");
    }
    run(&mut conf, "configuring x264");
    let jobs = env::var("NUM_JOBS").unwrap_or_else(|_| "4".into());
    run(Command::new("make").current_dir(&src).arg(format!("-j{jobs}")), "building x264");
    run(Command::new("make").current_dir(&src).arg("install-lib-static"), "installing x264");
}

/// Store the big fallback TTFs deflate-compressed in OUT_DIR (src/fonts.rs inflates them back,
/// byte for byte): about half the size in the binary, no change in output.
fn compress_fonts() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    for f in ["InterVariable-4.1.ttf", "LiberationSans-Regular.ttf", "LiberationSans-Bold.ttf"] {
        let src = Path::new("fonts").join(f);
        println!("cargo:rerun-if-changed={}", src.display());
        let data = std::fs::read(&src).unwrap_or_else(|e| panic!("reading {}: {e}", src.display()));
        std::fs::write(out.join(format!("{f}.z")), miniz_oxide::deflate::compress_to_vec(&data, 10)).unwrap();
    }
}
