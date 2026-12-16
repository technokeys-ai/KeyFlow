use std::fs::File;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    let payload_path = if let Ok(custom) = std::env::var("KEYFLOW_PAYLOAD") {
        let p = PathBuf::from(custom);
        println!("cargo:rerun-if-changed={}", p.display());
        p
    } else {
        let release_dir = manifest_dir.join("../release");
        let exe_src = release_dir.join("KeyFlow.exe");
        let ext_src = release_dir.join("browser-extension");
        let built_payload = out_dir.join("payload.tar.zst");

        println!("cargo:rerun-if-changed={}", exe_src.display());
        println!("cargo:rerun-if-changed={}", ext_src.display());

        let out_file = File::create(&built_payload).expect("create payload.tar.zst");
        let encoder = zstd::stream::write::Encoder::new(out_file, 15)
            .expect("create zstd encoder")
            .auto_finish();
        let mut tar_builder = tar::Builder::new(encoder);
        tar_builder
            .append_path_with_name(&exe_src, "KeyFlow.exe")
            .expect("append KeyFlow.exe to payload");
        if ext_src.exists() {
            tar_builder
                .append_dir_all("browser-extension", &ext_src)
                .expect("append browser-extension to payload");
        }
        tar_builder.finish().expect("finish tar payload");
        drop(tar_builder);

        built_payload
    };

    println!("cargo:rerun-if-env-changed=KEYFLOW_PAYLOAD");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=ui/index.html");
    println!(
        "cargo:rustc-env=KEYFLOW_PAYLOAD_RESOLVED={}",
        payload_path.display()
    );

    let windows = tauri_build::WindowsAttributes::new()
        .window_icon_path("icons/icon.ico")
        .app_manifest(include_str!("app.manifest"));
    let attrs = tauri_build::Attributes::new().windows_attributes(windows);
    tauri_build::try_build(attrs).expect("failed to run tauri-build for KeyFlow installer");
}
