//! Writes the icon files into assets/Icon: cargo run --release --example icon
#[allow(dead_code)]
#[path = "../src/mark.rs"]
mod mark;

fn main() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/Icon");
    std::fs::create_dir_all(&out).unwrap();
    for (name, size) in [("Main.png", 1024), ("Dictagram-512.png", 512), ("Dictagram-256.png", 256)] {
        mark::draw(size).save_png(out.join(name)).unwrap();
    }
    #[cfg(windows)]
    std::fs::write(out.join("Dictagram.ico"), include_bytes!(concat!(env!("OUT_DIR"), "/app.ico"))).unwrap();
}
