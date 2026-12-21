//! Compiles the C++ kernels of the encoder with Clang.

use std::env;

fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-env-changed=DOCS_RS");
    // Rust loops stand in for the kernels, Miri runs the portable code, and docs.rs only documents.
    let without_kernels = env::var_os("CARGO_CFG_ZSTD_HIGHWAY_RUST_KERNELS").is_some()
        || env::var_os("CARGO_CFG_MIRI").is_some()
        || env::var_os("DOCS_RS").is_some();
    if without_kernels {
        return;
    }
    let mut build = cc::Build::new();
    build.cpp(true).std("c++20").opt_level(3).warnings(false);
    // The kernels use Clang's vector extensions, as Bun builds them. A Clang in `CXX` stays.
    let detected = build.get_compiler();
    if detected.is_like_msvc() {
        if !detected.is_like_clang_cl() {
            build.compiler("clang-cl");
        }
        build.define("_HAS_EXCEPTIONS", "0").flag("/GR-");
        // A new Visual Studio's STL asks for a newer Clang than the LLVM installed beside it.
        build.define("_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH", None);
    } else {
        if !detected.is_like_clang() {
            build.compiler("clang++");
        }
        // The kernels need no C++ runtime library, so they also link where only a C toolchain is
        // (musl). A new reference to it fails the link here, not in the crate's users.
        build
            .flag("-fno-exceptions")
            .flag("-fno-rtti")
            .cpp_link_stdlib(None);
    }
    build.include("native").define("HWY_STATIC_DEFINE", "1");
    for file in ["abort", "targets"] {
        build.file(format!("native/hwy/{file}.cc"));
    }
    for name in ["zstd", "zstd_ladder", "zstd_stages"] {
        build.file(format!("native/highway_{name}.cpp"));
    }
    build.compile("zstd_highway_kernels");
}
