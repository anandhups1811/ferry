use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

fn run(c: &mut Command) {
    let status = c.status().unwrap_or_else(|e| panic!("{c:?}: {e}"));
    assert!(status.success(), "{c:?} failed");
}

fn prefix(var: &str, formula: &str) -> PathBuf {
    println!("cargo:rerun-if-env-changed={var}");
    if let Some(p) = env::var_os(var) {
        return p.into();
    }
    let output = Command::new("brew")
        .args(["--prefix", formula])
        .output()
        .expect("Install libmtp and libusb using Homebrew or set MTP_PREFIX and USB_PREFIX");
    PathBuf::from(String::from_utf8_lossy(&output.stdout).trim())
}

fn relocate(src: &Path, dest: &Path, file: &str) {
    let lib = dest.join(file);
    let original = src.join("lib").join(file);
    println!("cargo:rerun-if-changed={}", original.display());
    if lib.exists() {
        fs::remove_file(&lib).unwrap();
    }
    fs::copy(&original, &lib).unwrap_or_else(|e| panic!("{}: {e}", original.display()));
    fs::set_permissions(&lib, fs::Permissions::from_mode(0o755)).unwrap();
    let deps = Command::new("otool").arg("-L").arg(&lib).output().unwrap();
    let mut tool = Command::new("install_name_tool");
    tool.args(["-id", &format!("@rpath/{file}")]);
    for line in String::from_utf8_lossy(&deps.stdout).lines().skip(2) {
        let dep = line.trim().split(" (compatibility").next().unwrap();
        if dep.ends_with("/libusb-1.0.0.dylib") {
            tool.args(["-change", dep, "@loader_path/libusb-1.0.0.dylib"]);
        }
    }
    run(tool.arg(&lib));
    run(Command::new("codesign").args(["-f", "-s", "-"]).arg(&lib));
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let libs = out
        .ancestors()
        .find(|p| p.ends_with("build"))
        .unwrap()
        .parent()
        .unwrap()
        .join("Frameworks");
    fs::create_dir_all(&libs).unwrap();
    let mtp = prefix("MTP_PREFIX", "libmtp");
    let usb = prefix("USB_PREFIX", "libusb");
    relocate(&usb, &libs, "libusb-1.0.0.dylib");
    relocate(&mtp, &libs, "libmtp.9.dylib");
    let mut ar = Command::new("ar");
    ar.arg("rcs").arg(out.join("libnative.a"));
    for src in ["native/mtp.c", "native/app.m"] {
        println!("cargo:rerun-if-changed={src}");
        let obj = out.join(src.split('/').next_back().unwrap().to_owned() + ".o");
        let mut cc = Command::new("clang");
        cc.args([
            "-Wall",
            "-Wextra",
            "-Werror",
            "-O2",
            "-fmodules",
            "-mmacosx-version-min=14.0",
            "-I",
        ])
        .arg(mtp.join("include"));
        if src.ends_with(".m") {
            cc.arg("-fobjc-arc");
        }
        run(cc.args(["-c", src, "-o"]).arg(&obj));
        ar.arg(obj);
    }
    run(&mut ar);
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", libs.display());
    println!("cargo:rustc-link-lib=static=native");
    println!("cargo:rustc-link-lib=dylib=mtp.9");
    for framework in ["Cocoa", "WebKit", "Quartz", "IOKit"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    for rel in ["Frameworks", "../Frameworks"] {
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/{rel}");
    }
}
