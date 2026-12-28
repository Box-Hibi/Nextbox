fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/nextbox.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/nextbox.ico")
            .set("ProductName", "Nextbox")
            .set("FileDescription", "Nextbox para Windows")
            .compile()
            .expect("No se pudo incorporar el icono");
    }
}
