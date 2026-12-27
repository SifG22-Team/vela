//! Buscar una versión nueva, comprobarla y ponerla en el sitio de esta.
//!
//! Lo único que sale a internet es pedir dos archivos a GitHub. Lo descarga el `curl` que ya traen Windows,
//! macOS y casi todos los Linux.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, io};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const ORIGEN: &str = "https://github.com/SifG22-Team/vela/releases";
const TOPE: u64 = 60 * 1024 * 1024;

/// Descargada, comprobada y lista para ponerse.
#[derive(Clone, Debug)]
pub struct Lista {
    pub version: String,
    /// El programa o, en el Mac, la app entera.
    archivo: PathBuf,
}

/// En Linux, si se puso con el paquete `.deb`. Entonces la cambia el sistema, que pide la contraseña.
pub fn con_paquete() -> bool {
    cfg!(target_os = "linux") && sitio().is_some_and(|s| s == Path::new("/usr/bin/vela"))
}

/// Cómo se llama en cada lanzamiento la de este ordenador.
fn paquete() -> Option<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") if con_paquete() => Some("vela-linux-x64.deb"),
        ("linux", "aarch64") if con_paquete() => Some("vela-linux-arm64.deb"),
        ("windows", "x86_64") => Some("vela-windows-x64.exe"),
        ("windows", "aarch64") => Some("vela-windows-arm64.exe"),
        ("linux", "x86_64") => Some("vela-linux-x64"),
        ("linux", "aarch64") => Some("vela-linux-arm64"),
        ("macos", _) => Some("vela-macos.zip"),
        _ => None,
    }
}

/// Lo que habría que cambiar: este programa o, en el Mac, la app que lo contiene.
fn sitio() -> Option<PathBuf> {
    let programa = env::current_exe().ok()?.canonicalize().ok()?;
    if cfg!(target_os = "macos") {
        programa.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
    } else {
        Some(programa)
    }
}

/// Si esta copia se puede cambiar a sí misma: no la acaba de compilar alguien y la carpeta deja escribir.
pub fn se_puede() -> bool {
    if con_paquete() {
        let rutas = env::var_os("PATH").unwrap_or_default();
        return paquete().is_some() && env::split_paths(&rutas).any(|r| r.join("pkexec").is_file());
    }
    let Some(sitio) = sitio() else { return false };
    let recien_compilada = sitio.components().any(|c| c.as_os_str() == "target");
    let Some(carpeta) = sitio.parent() else { return false };
    let prueba = carpeta.join(".vela-prueba");
    let deja = fs::write(&prueba, "").is_ok();
    let _ = fs::remove_file(prueba);
    paquete().is_some() && !recien_compilada && deja
}

/// `1.10.0` es más nueva que `1.9.3`. Lo que no sea tres números no es una versión.
fn mas_nueva(una: &str, otra: &str) -> bool {
    match (numeros(una), numeros(otra)) {
        (Some(una), Some(otra)) => una > otra,
        _ => false,
    }
}

fn numeros(version: &str) -> Option<[u32; 3]> {
    let mut partes = version.split('.').map(|p| {
        let limpio = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
        limpio.then(|| p.parse::<u32>().ok()).flatten()
    });
    let tres = [partes.next()??, partes.next()??, partes.next()??];
    partes.next().is_none().then_some(tres)
}

/// Del `version.txt` de un lanzamiento, la versión y la suma SHA-256 de ese paquete.
fn leer_anuncio(texto: &str, paquete: &str) -> Option<(String, String)> {
    let valor = |clave: &str| {
        texto.lines().filter_map(|l| l.split_once('=')).find(|(c, _)| c.trim() == clave).map(|(_, v)| v.trim())
    };
    let version = valor("version").filter(|v| numeros(v).is_some())?;
    let suma = valor(paquete).filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))?;
    Some((version.to_string(), suma.to_lowercase()))
}

fn suma(archivo: &Path) -> io::Result<String> {
    Ok(Sha256::digest(fs::read(archivo)?).iter().map(|b| format!("{b:02x}")).collect())
}

/// Un programa auxiliar que no abre ninguna consola en pantalla.
fn callado(programa: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut orden = Command::new(programa);
    orden.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        orden.creation_flags(CREATE_NO_WINDOW);
    }
    orden
}

fn bajar(direccion: &str, a: &Path, segundos: u32) -> Result<(), String> {
    // En Windows, el del sistema: nunca otro que se llame igual y ande por la carpeta.
    let curl = match env::var_os("SystemRoot") {
        Some(raiz) if cfg!(windows) => Path::new(&raiz).join("System32").join("curl.exe"),
        _ => PathBuf::from("curl"),
    };
    let protocolos = if direccion.starts_with("https:") { "=https" } else { "=http" };
    let bien = callado(curl)
        .args(["-q", "--proto", protocolos, "--proto-redir", protocolos, "-fsSL"])
        .args(["--max-time", &segundos.to_string(), "--max-filesize", &TOPE.to_string(), "-o"])
        .arg(a)
        .arg(direccion)
        .status()
        .map_err(|e| format!("no encuentro curl: {e}"))?
        .success();
    if bien {
        Ok(())
    } else {
        Err("no se ha podido descargar".into())
    }
}

fn origen() -> String {
    // Para ensayar una actualización entera sin publicar nada. Solo existe al desarrollar.
    #[cfg(debug_assertions)]
    if let Ok(otro) = env::var("VELA_ORIGEN") {
        return otro;
    }
    ORIGEN.to_string()
}

/// Mira si hay una más nueva y, si la hay, la deja descargada y comprobada.
pub fn buscar() -> Result<Option<Lista>, String> {
    let (Some(paquete), Some(carpeta)) = (paquete(), crate::ajustes::carpeta()) else { return Ok(None) };
    let carpeta = carpeta.join("nueva");
    let _ = fs::remove_dir_all(&carpeta);
    let encontrada = buscar_en(paquete, &carpeta);
    if !matches!(encontrada, Ok(Some(_))) {
        let _ = fs::remove_dir_all(&carpeta);
    }
    encontrada
}

fn buscar_en(paquete: &str, carpeta: &Path) -> Result<Option<Lista>, String> {
    fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    let origen = origen();

    let anuncio = carpeta.join("version.txt");
    bajar(&format!("{origen}/latest/download/version.txt"), &anuncio, 30)?;
    let texto = fs::read_to_string(&anuncio).map_err(|e| e.to_string())?;
    let (version, esperada) = leer_anuncio(&texto, paquete).ok_or("el anuncio de la versión no se entiende")?;
    if !mas_nueva(&version, VERSION) {
        return Ok(None);
    }

    let bajado = carpeta.join(paquete);
    bajar(&format!("{origen}/download/v{version}/{paquete}"), &bajado, 600)?;
    if suma(&bajado).map_err(|e| e.to_string())? != esperada {
        return Err("la descarga ha llegado mal".into());
    }
    let (archivo, programa) = preparar(&bajado).map_err(|e| e.to_string())?;
    if !arranca(&programa, &version) {
        return Err(format!("la versión {version} no arranca en este ordenador"));
    }
    Ok(Some(Lista { version, archivo }))
}

/// Lo que hay que poner y el ejecutable que lleva dentro.
#[cfg(not(target_os = "macos"))]
fn preparar(bajado: &Path) -> io::Result<(PathBuf, PathBuf)> {
    if con_paquete() {
        let carpeta = bajado.with_extension("");
        if !callado("dpkg-deb").arg("-x").arg(bajado).arg(&carpeta).status()?.success() {
            return Err(io::Error::other("no se ha podido abrir el paquete"));
        }
        return Ok((bajado.to_path_buf(), carpeta.join("usr/bin/vela")));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(bajado, fs::Permissions::from_mode(0o755))?;
    }
    Ok((bajado.to_path_buf(), bajado.to_path_buf()))
}

#[cfg(target_os = "macos")]
fn preparar(bajado: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let carpeta = bajado.with_extension("");
    // `ditto` respeta la firma y los permisos de las apps.
    if !callado("/usr/bin/ditto").arg("-xk").arg(bajado).arg(&carpeta).status()?.success() {
        return Err(io::Error::other("no se ha podido descomprimir"));
    }
    let app = carpeta.join("Vela.app");
    let programa = app.join("Contents/MacOS/vela");
    Ok((app, programa))
}

/// Antes de quitar la que funciona, que la nueva demuestre que arranca y que es la que dice ser.
fn arranca(programa: &Path, version: &str) -> bool {
    let Ok(mut hijo) = callado(programa).arg("--version").stdout(Stdio::piped()).spawn() else { return false };
    let limite = Instant::now() + Duration::from_secs(20);
    loop {
        match hijo.try_wait() {
            Ok(Some(estado)) => {
                let salida = hijo.stdout.take().and_then(|s| io::read_to_string(s).ok()).unwrap_or_default();
                return estado.success() && salida.trim() == presentacion(version);
            }
            Ok(None) if Instant::now() < limite => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                return false;
            }
        }
    }
}

/// Lo que contesta `--version`.
pub fn presentacion(version: &str) -> String {
    format!("{} {version}", crate::NOMBRE)
}

/// La pone en el sitio de esta. Si algo falla, se queda la que había.
pub fn poner(lista: &Lista) -> io::Result<()> {
    if con_paquete() {
        // Aquí sale la ventana del sistema que pide la contraseña.
        if !callado("pkexec").args(["/usr/bin/dpkg", "-i"]).arg(&lista.archivo).status()?.success() {
            return Err(io::Error::other("no se ha instalado"));
        }
    } else {
        let sitio = sitio().ok_or_else(|| io::Error::other("no sé dónde está el programa"))?;
        cambiar(&lista.archivo, &sitio)?;
    }
    if let Some(carpeta) = crate::ajustes::carpeta() {
        let _ = fs::remove_dir_all(carpeta.join("nueva"));
    }
    Ok(())
}

fn al_lado(sitio: &Path, que: &str) -> PathBuf {
    let mut nombre = sitio.file_stem().unwrap_or_default().to_os_string();
    nombre.push(que);
    if let Some(extension) = sitio.extension() {
        nombre.push(".");
        nombre.push(extension);
    }
    sitio.with_file_name(nombre)
}

fn borrar(que: &Path) -> io::Result<()> {
    if que.is_dir() {
        fs::remove_dir_all(que)
    } else {
        fs::remove_file(que)
    }
}

fn copiar(de: &Path, a: &Path) -> io::Result<()> {
    if de.is_dir() {
        let bien = callado("/usr/bin/ditto").arg(de).arg(a).status()?.success();
        return if bien { Ok(()) } else { Err(io::Error::other("no se ha podido copiar")) };
    }
    fs::copy(de, a).map(|_| ())
}

/// Copia la nueva al lado y luego cambia los nombres: nunca hay un programa a medio escribir.
/// Windows no deja borrar un programa abierto, pero sí cambiarle el nombre.
fn cambiar(nueva: &Path, sitio: &Path) -> io::Result<()> {
    let (cerca, vieja) = (al_lado(sitio, "-nueva"), al_lado(sitio, "-anterior"));
    let _ = borrar(&cerca);
    let _ = borrar(&vieja);
    copiar(nueva, &cerca)?;
    if let Err(error) = fs::rename(sitio, &vieja) {
        let _ = borrar(&cerca);
        return Err(error);
    }
    if let Err(error) = fs::rename(&cerca, sitio) {
        fs::rename(&vieja, sitio)?;
        let _ = borrar(&cerca);
        return Err(error);
    }
    let _ = borrar(&vieja);
    Ok(())
}

/// Quita la anterior, que en Windows no se podía borrar mientras estaba abierta.
pub fn limpiar() {
    if let Some(vieja) = sitio().map(|s| al_lado(&s, "-anterior")).filter(|v| v.exists()) {
        let _ = borrar(&vieja);
    }
}

/// Si se puso con el instalador de Windows, que «Aplicaciones instaladas» diga la versión que hay de verdad.
#[cfg(windows)]
pub fn anotar_version() {
    use std::ptr;
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };
    // La clave es la de `recursos/vela.iss`.
    const RUTA: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{51CA9B85-0098-497A-88B7-10E3D8C71273}_is1";
    let ancho = |texto: &str| -> Vec<u16> { texto.encode_utf16().chain([0]).collect() };
    let ruta = ancho(RUTA);
    let leer = |nombre: &str| {
        let (nombre, mut texto) = (ancho(nombre), [0u16; 1024]);
        let mut medida = std::mem::size_of_val(&texto) as u32;
        let codigo = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                ruta.as_ptr(),
                nombre.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                texto.as_mut_ptr().cast(),
                &mut medida,
            )
        };
        let letras = texto.iter().position(|&l| l == 0)?;
        (codigo == 0).then(|| String::from_utf16_lossy(&texto[..letras]))
    };
    let (Some(carpeta), Some(apuntada), Ok(programa)) =
        (leer("InstallLocation"), leer("DisplayVersion"), env::current_exe())
    else {
        return;
    };
    // Solo la instalada: una copia suelta no cambia lo que dice de otra.
    let es_esta = programa.to_string_lossy().to_lowercase().starts_with(&carpeta.to_lowercase());
    if carpeta.is_empty() || !es_esta || apuntada == VERSION {
        return;
    }
    let (nombre, valor) = (ancho("DisplayVersion"), ancho(VERSION));
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            ruta.as_ptr(),
            nombre.as_ptr(),
            REG_SZ,
            valor.as_ptr().cast(),
            (valor.len() * 2) as u32,
        );
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn versiones() {
        assert!(mas_nueva("0.10.0", "0.9.9"));
        assert!(mas_nueva("1.0.0", "0.99.99"));
        for (una, otra) in [("0.1.0", "0.1.0"), ("0.1.0", "0.2.0"), ("1.0", "0.1.0"), ("1.0.0-beta", "0.1.0"), ("", "")]
        {
            assert!(!mas_nueva(una, otra), "{una} no es más nueva que {otra}");
        }
        assert!(numeros("+1.0.0").is_none() && numeros("1.0.0.0").is_none());
    }

    #[test]
    fn anuncios() {
        let suma = "A".repeat(64);
        let texto = format!("version = 1.2.3\nvela-linux-x64 = {suma}\nvela-macos.zip = corta\n");
        assert_eq!(leer_anuncio(&texto, "vela-linux-x64"), Some(("1.2.3".into(), "a".repeat(64))));
        assert_eq!(leer_anuncio(&texto, "vela-macos.zip"), None);
        assert_eq!(leer_anuncio(&texto, "otro"), None);
        assert_eq!(leer_anuncio(&texto.replace("1.2.3", "../../x"), "vela-linux-x64"), None);
        assert_eq!(leer_anuncio("<html>error</html>", "vela-linux-x64"), None);
    }

    #[test]
    fn cambia_una_por_otra_o_deja_la_que_habia() {
        let carpeta = env::temp_dir().join(format!("vela-cambio-{}", std::process::id()));
        fs::create_dir_all(&carpeta).unwrap();
        let (sitio, nueva) = (carpeta.join("vela.exe"), carpeta.join("bajada"));
        fs::write(&sitio, "vieja").unwrap();
        assert!(cambiar(&nueva, &sitio).is_err());
        assert_eq!(fs::read_to_string(&sitio).unwrap(), "vieja");
        fs::write(&nueva, "nueva").unwrap();
        cambiar(&nueva, &sitio).unwrap();
        assert_eq!(fs::read_to_string(&sitio).unwrap(), "nueva");
        assert!(!al_lado(&sitio, "-anterior").exists() && !al_lado(&sitio, "-nueva").exists());
        fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn la_suma_es_la_de_verdad() {
        let archivo = env::temp_dir().join(format!("vela-suma-{}", std::process::id()));
        fs::write(&archivo, "abc").unwrap();
        // El ejemplo de la propia norma.
        assert_eq!(suma(&archivo).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        fs::remove_file(&archivo).unwrap();
    }
}
