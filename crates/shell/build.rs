//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/myBar.ico")
        .set_manifest_file("res/myBar.manifest")
        .set("ProductName", "myBar")
        .set("FileDescription", "myBar")
        .set("CompanyName", "myBar")
        .set("OriginalFilename", "myBar.exe")
        .set("InternalName", "myBar")
        .set("LegalCopyright", "myBar, based on Smooth by the Smooth contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
