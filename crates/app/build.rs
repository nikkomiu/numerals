//! On Windows, put the icon and version information into numerals.exe, so Explorer, the
//! taskbar and the file's Properties show them.

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/icons/numerals.ico");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../../packaging/icons/numerals.ico")
                .set("ProductName", "Numerals")
                .set("FileDescription", "Numerals")
                .set("CompanyName", "Numerals contributors")
                .set("OriginalFilename", "numerals.exe")
                .set("InternalName", "numerals")
                .set(
                    "LegalCopyright",
                    "Copyright © the Numerals contributors. GPL-3.0-or-later.",
                );
            if let Err(e) = res.compile() {
                println!("cargo:warning=could not embed the Windows resources: {e}");
            }
        }
    }
}
