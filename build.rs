//! Pone el icono y la versión en el ejecutable de Windows.
fn main() {
    println!("cargo:rerun-if-changed=recursos/vela.rc");
    println!("cargo:rerun-if-changed=recursos/marca/vela.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let puesto = embed_resource::compile_for("recursos/vela.rc", ["vela"], embed_resource::NONE);
        // Sin el compilador de recursos de Windows la app funciona igual, solo que sin icono en el archivo.
        if let Err(error) = puesto.manifest_optional() {
            println!("cargo:warning=vela.exe se queda sin icono: {error}");
        }
    }
}
