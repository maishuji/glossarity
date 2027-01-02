//! Gives the programs their icon and their name in Windows.

fn main() -> std::io::Result<()> {
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("glossarity.ico")
        .set("ProductName", "Glossarity")
        .set("FileDescription", "Glossarity")
        .compile()?;
    Ok(())
}
