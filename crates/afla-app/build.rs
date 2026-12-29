// Embeds the app icon and version information into the Windows executable.
// GPUI loads the window icon from resource id 1.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    // The program's own DLL imports are looked for only in System32, never
    // next to the exe (afla_system::protected::harden_dll_search).
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        // The file's own checksum in its header, as Windows' programs have.
        println!("cargo:rustc-link-arg-bins=/RELEASE");
    }

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon_with_id("../../assets/icon.ico", "1");
    resource.set("ProductName", "AFLA TWEAKS");
    resource.set("FileDescription", "AFLA TWEAKS");
    resource.set("CompanyName", "AFLA TWEAKS");
    resource.set("InternalName", "afla-tweaks");
    resource.set("OriginalFilename", "afla-tweaks.exe");
    resource.set(
        "LegalCopyright",
        "Copyright (C) 2026 AFLA DER. GPL-3.0-or-later.",
    );
    resource
        .compile()
        .expect("failed to embed the Windows icon and version information");
}
