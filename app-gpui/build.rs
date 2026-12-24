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
}
