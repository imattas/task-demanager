#[cfg(windows)]
fn main() {
    let mut res = winres::WindowsResource::new();
    res.set_manifest_file("app.manifest");
    if let Err(e) = res.compile() {
        eprintln!("warning: failed to embed manifest: {e}");
    }
}

#[cfg(not(windows))]
fn main() {}
