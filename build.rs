mod icon {
    include!("examples/icon.rs");
}
fn main() {
    icon::main();
    println!("cargo:rerun-if-changed=examples/icon.rs");
    println!("cargo:rerun-if-changed=spectrum.ico");
    println!("cargo:rerun-if-changed=spectrum.rc");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("icon.o");
    assert!(std::process::Command::new("windres")
        .args([
            "--preprocessor=more.com",
            "-i",
            "spectrum.rc",
            "-O",
            "coff",
            "-o"
        ])
        .arg(&out)
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg-bin=spectrum={}", out.display());
}
