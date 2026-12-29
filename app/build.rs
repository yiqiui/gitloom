fn main() {
    // Only embed Windows resources when the *target* is Windows, so cross-compiling
    // from Windows to macOS/Linux does not invoke rc.exe for a non-Windows target.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("FileDescription", "GitLoom — Git client");
    res.set("ProductName", "GitLoom");
    res.set("LegalCopyright", "Apache-2.0");
    let _ = res.compile();

    // GPUI keeps surprisingly large render frames on the stack in debug builds.
    // The Windows linker reserves 1 MiB for the main thread, and the commit page
    // overflowed it; match the 8 MiB that macOS and Linux give the main thread.
    println!("cargo:rustc-link-arg=/STACK:8388608");
}
