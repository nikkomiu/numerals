//! On Windows, put the icon and version information into numerals.exe, so Explorer, the
//! taskbar and the file's Properties show them.

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/icons/numerals.ico");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            // An absolute path with forward slashes: rc.exe does not resolve a relative one the way
            // the build script's working directory would suggest.
            let icon =
                std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default())
                    .join("../../packaging/icons/numerals.ico");
            let icon = std::path::PathBuf::from(icon.to_string_lossy().replace('\\', "/"));
            let mut res = winresource::WindowsResource::new();
            res.set_icon(icon.to_str().expect("icon path is UTF-8"))
                .set("ProductName", "Numerals")
                .set("FileDescription", "Numerals")
                .set("CompanyName", "Numerals contributors")
                .set("OriginalFilename", "numerals.exe")
                .set("InternalName", "numerals")
                .set(
                    "LegalCopyright",
                    "Copyright (C) the Numerals contributors. GPL-3.0-or-later.",
                );
            if let Err(e) = res.compile() {
                println!("cargo:warning=could not embed the Windows resources: {e}");
            }
        }
    }
}
