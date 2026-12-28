#[cfg(windows)]
fn main() {
    println!("cargo:rerun-if-changed=../../assets/fulgens.ico");
    winresource::WindowsResource::new()
        .set_icon_with_id("../../assets/fulgens.ico", "101")
        .compile()
        .unwrap();
}

#[cfg(not(windows))]
fn main() {}
