fn main() {
    const ICON_PATH: &str = "../../assets/icon.ico";
    println!("cargo:rerun-if-changed={ICON_PATH}");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon(ICON_PATH)
            // GPUI supplies the asInvoker and PerMonitorV2 application manifest.
            .compile()
            .expect("compile Windows application icon and version resource");
    }
}
