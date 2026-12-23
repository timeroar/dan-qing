use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    if target_os == "windows" {
        println!("cargo:rerun-if-changed=danqing.rc");
        println!("cargo:rerun-if-changed=assets/logo/danqing-final.ico");
        embed_resource::compile("danqing.rc", embed_resource::NONE)
            .manifest_required()
            .expect("failed to embed the DanQing application icon");
    }

    // Some Debian desktop images ship the X11 runtime but omit the development
    // link name. Give the local linker the SONAME without modifying the system.
    if target_os == "linux" && env::var("HOST") == env::var("TARGET") {
        let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
        let lib = PathBuf::from(format!("/usr/lib/{arch}-linux-gnu"));
        if !lib.join("libxkbcommon-x11.so").exists() && lib.join("libxkbcommon-x11.so.0").is_file()
        {
            let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
            fs::write(
                out.join("libxkbcommon-x11.so"),
                "INPUT ( libxkbcommon-x11.so.0 )\n",
            )
            .unwrap();
            println!("cargo:rustc-link-search=native={}", out.display());
        }
    }
}
