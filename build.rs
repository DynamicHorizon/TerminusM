use std::{env, io};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "TerminusM")
            .set("FileDescription", "TerminusM")
            .set("CompanyName", "TerminusM")
            .set("InternalName", "TerminusM")
            .set("OriginalFilename", "terminus-m.exe");
        res.compile()?;
    }
    Ok(())
}
