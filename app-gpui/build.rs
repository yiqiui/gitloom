fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("FileDescription", "GitLoom — Git client");
        res.set("ProductName", "GitLoom");
        res.set("LegalCopyright", "Apache-2.0");
        let _ = res.compile();
    }
}
