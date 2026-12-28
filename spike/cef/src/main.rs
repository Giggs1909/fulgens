fn main() {
    eprintln!(
        "fulgens_cef is a CEF cdylib; run it from the bundle produced by bundle-cef-app \
         (the renamed CEF bootstrap.exe loads fulgens_cef.dll)."
    );
    std::process::exit(1);
}
