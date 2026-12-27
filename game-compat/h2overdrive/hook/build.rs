fn main() {
    if std::env::var("TARGET").as_deref() == Ok("i686-pc-windows-msvc") {
        let definition =
            std::path::Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("h2overdrive.def");
        std::fs::write(&definition, "LIBRARY cbw32\nEXPORTS\n cbGetErrMsg=_cbGetErrMsg@8\n cbAOut=_cbAOut@16\n cbDeclareRevision=_cbDeclareRevision@4\n").unwrap();
        for arg in [
            "/NODEFAULTLIB",
            "/ENTRY:_DllMainCRTStartup@12",
            "/SAFESEH:NO",
            "/OPT:REF",
        ] {
            println!("cargo:rustc-cdylib-link-arg={arg}");
        }
        println!("cargo:rustc-cdylib-link-arg=/DEF:{}", definition.display());
    }
}
