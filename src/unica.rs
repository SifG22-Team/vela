//! Una sola app abierta. Si se abre otra vez, la segunda avisa a la primera para que enseñe el panel.

use std::fs::{self, File, TryLockError};

pub enum Turno {
    /// Es la primera. Mientras viva el archivo, ninguna otra lo será.
    Primera(Option<File>),
    /// Ya había una, y se le ha avisado.
    Otra,
}

/// `abrir` se llama desde otro hilo cada vez que alguien intenta abrir otra.
pub fn pedir_turno(abrir: impl Fn() + Send + 'static) -> Turno {
    // Sin carpeta donde apuntarlo, mejor abrir que no hacer nada.
    let Some(carpeta) = crate::ajustes::carpeta() else { return Turno::Primera(None) };
    let _ = fs::create_dir_all(&carpeta);
    let Ok(archivo) = File::create(carpeta.join("abierta")) else { return Turno::Primera(None) };
    match archivo.try_lock() {
        Err(TryLockError::WouldBlock) => {
            propio::avisar();
            Turno::Otra
        }
        Ok(()) | Err(TryLockError::Error(_)) => {
            propio::escuchar(abrir);
            Turno::Primera(Some(archivo))
        }
    }
}

#[cfg(windows)]
mod propio {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

    /// «Local»: cada persona conectada al ordenador tiene la suya.
    fn nombre() -> Vec<u16> {
        format!("Local\\{}-abrir", crate::NOMBRE).encode_utf16().chain([0]).collect()
    }

    pub fn escuchar(abrir: impl Fn() + Send + 'static) {
        std::thread::spawn(move || unsafe {
            let suceso = CreateEventW(std::ptr::null(), 0, 0, nombre().as_ptr());
            if suceso.is_null() {
                return;
            }
            while WaitForSingleObject(suceso, INFINITE) == WAIT_OBJECT_0 {
                abrir();
            }
            CloseHandle(suceso);
        });
    }

    pub fn avisar() {
        unsafe {
            let suceso = OpenEventW(EVENT_MODIFY_STATE, 0, nombre().as_ptr());
            if !suceso.is_null() {
                // Sin esto, Windows no deja que la otra se ponga delante.
                AllowSetForegroundWindow(ASFW_ANY);
                SetEvent(suceso);
                CloseHandle(suceso);
            }
        }
    }
}

#[cfg(unix)]
mod propio {
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;

    fn ruta() -> Option<PathBuf> {
        crate::ajustes::carpeta().map(|c| c.join("abrir.sock"))
    }

    pub fn escuchar(abrir: impl Fn() + Send + 'static) {
        let Some(ruta) = ruta() else { return };
        // Puede quedar de una vez que se cerró a lo bruto. Aquí ya se sabe que no hay otra.
        let _ = std::fs::remove_file(&ruta);
        let Ok(puerta) = UnixListener::bind(ruta) else { return };
        std::thread::spawn(move || {
            for _ in puerta.incoming().flatten() {
                abrir();
            }
        });
    }

    pub fn avisar() {
        if let Some(ruta) = ruta() {
            let _ = UnixStream::connect(ruta);
        }
    }
}
