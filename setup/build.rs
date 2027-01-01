//! Packs the app into the installer, and gives it the app's icon, version and manifest.
use std::path::PathBuf;

#[allow(dead_code)]
#[path = "../src/mark.rs"]
mod mark;

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let here = std::env::current_dir().unwrap();
    let app = here.join("..\\target\\release\\Dictagram.exe");
    let cli = here.join("..\\target\\release\\dictagram-cli.exe");
    let cargo = here.join("..\\Cargo.toml");
    for file in [&app, &cli, &cargo, &here.join("..\\src\\mark.rs")] {
        println!("cargo:rerun-if-changed={}", file.display());
    }
    // one version number for both: the app's
    let text = std::fs::read_to_string(&cargo).unwrap();
    let version = text.lines().find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"')).expect("the app's version");
    println!("cargo:rustc-env=APP_VERSION={version}");
    let bytes = std::fs::read(&app).expect("build the app first: cargo build --release");
    std::fs::write(out.join("app.z"), miniz_oxide::deflate::compress_to_vec(&bytes, 9)).unwrap();
    let bytes = std::fs::read(&cli).expect("build the command line first: cargo build --release");
    std::fs::write(out.join("cli.z"), miniz_oxide::deflate::compress_to_vec(&bytes, 9)).unwrap();
    let icon = out.join("setup.ico");
    std::fs::write(&icon, mark::ico(&[16, 20, 24, 32, 40, 48, 64, 128, 256])).unwrap();
    let level = if std::env::var_os("CARGO_FEATURE_UITEST").is_some() { "asInvoker" } else { "requireAdministrator" };
    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="{level}" uiAccess="false"/></requestedPrivileges></security></trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness></windowsSettings></application>
</assembly>"#
    );
    std::fs::write(out.join("setup.manifest"), manifest).unwrap();
    let quoted = |p: &std::path::Path| p.display().to_string().replace('\\', "\\\\");
    std::fs::write(out.join("setup.rc"), format!("1 ICON \"{}\"\n1 24 \"{}\"\n", quoted(&icon), quoted(&out.join("setup.manifest")))).unwrap();
    embed_resource::compile(out.join("setup.rc"), embed_resource::NONE).manifest_required().unwrap();
}
