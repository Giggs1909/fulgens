fn main() {
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            println!("cargo:rerun-if-changed=assets/fulgens.ico");
            println!("cargo:rerun-if-changed=Cargo.toml");

            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/fulgens.ico");
            if let Err(err) = res.compile() {
                eprintln!("failed to compile Windows resources: {err}");
                std::process::exit(1);
            }
        }
    }
}
