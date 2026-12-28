fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.png");

    #[cfg(target_os = "windows")]
    {
        let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
        let res_path = format!("{}/app_icon.o", out_dir);
        let status = std::process::Command::new("windres")
            .args([
                "-I",
                "assets",
                "assets/app.rc",
                "-O",
                "coff",
                "-o",
                &res_path,
            ])
            .status();

        if let Ok(s) = status {
            if s.success() {
                println!("cargo:rustc-link-arg={}", res_path);
            }
        }
    }
}
