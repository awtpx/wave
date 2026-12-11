fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/wave_logo.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/wave_logo.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Could not embed Windows icon resource: {e}");
        }
    }
}
