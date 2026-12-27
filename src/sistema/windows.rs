use crate::motor::{Energia, Modo};
use std::{io, mem, ptr};
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Power::{
    CallNtPowerInformation, GetPwrCapabilities, GetSystemPowerStatus, PowerClearRequest, PowerCreateRequest,
    PowerRequestDisplayRequired, PowerRequestExecutionRequired, PowerRequestSystemRequired, PowerSetRequest,
    SystemExecutionState, POWER_REQUEST_TYPE, SYSTEM_POWER_CAPABILITIES, SYSTEM_POWER_STATUS,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
};

/// Peticiones de energía. Windows las suelta solas si el programa se cierra o se cae.
pub struct Despertador {
    peticion: HANDLE,
    puesto: Option<Modo>,
}

// El identificador no está atado al hilo que lo creó.
unsafe impl Send for Despertador {}

fn tipos(modo: Modo) -> [POWER_REQUEST_TYPE; 2] {
    match modo {
        Modo::Pantalla => [PowerRequestSystemRequired, PowerRequestDisplayRequired],
        // «Execution» hace falta con la suspensión moderna, donde apagar la pantalla ya es dormir.
        Modo::Oled => [PowerRequestSystemRequired, PowerRequestExecutionRequired],
    }
}

impl Despertador {
    /// `motivo` es lo que se lee en `powercfg /requests`.
    pub fn nuevo(motivo: &str) -> io::Result<Self> {
        let mut texto: Vec<u16> = motivo.encode_utf16().chain([0]).collect();
        let contexto = REASON_CONTEXT {
            Version: 0, // POWER_REQUEST_CONTEXT_VERSION
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 { SimpleReasonString: texto.as_mut_ptr() },
        };
        let peticion = unsafe { PowerCreateRequest(&contexto) };
        if peticion == INVALID_HANDLE_VALUE || peticion.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { peticion, puesto: None })
    }

    /// Deja pedido justo esto. Repetirlo no hace nada.
    pub fn poner(&mut self, modo: Option<Modo>) -> io::Result<()> {
        if self.puesto == modo {
            return Ok(());
        }
        if let Some(antes) = self.puesto.take() {
            for tipo in tipos(antes) {
                unsafe { PowerClearRequest(self.peticion, tipo) };
            }
        }
        if let Some(modo) = modo {
            for (i, tipo) in tipos(modo).into_iter().enumerate() {
                if unsafe { PowerSetRequest(self.peticion, tipo) } == 0 {
                    let error = io::Error::last_os_error();
                    for puesto in tipos(modo).into_iter().take(i) {
                        unsafe { PowerClearRequest(self.peticion, puesto) };
                    }
                    return Err(error);
                }
            }
        }
        self.puesto = modo;
        Ok(())
    }
}

impl Drop for Despertador {
    fn drop(&mut self) {
        let _ = self.poner(None);
        unsafe { CloseHandle(self.peticion) };
    }
}

pub fn ahora_del_dia() -> u64 {
    let hora = unsafe {
        let mut hora = mem::zeroed();
        GetLocalTime(&mut hora);
        hora
    };
    hora.wHour as u64 * 3600 + hora.wMinute as u64 * 60 + hora.wSecond as u64
}

pub fn energia() -> Energia {
    let mut estado: SYSTEM_POWER_STATUS = unsafe { mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut estado) } == 0 {
        return Energia::default();
    }
    // 128: no hay batería. 255: no se sabe.
    let hay = estado.BatteryFlag != 255 && estado.BatteryFlag & 128 == 0;
    Energia {
        bateria: (hay && estado.BatteryLifePercent <= 100).then_some(estado.BatteryLifePercent),
        enchufado: estado.ACLineStatus == 1,
    }
}

/// Suspensión moderna (S0): con batería, Windows anula las peticiones de sistema y de ejecución
/// a los cinco minutos de vencer el tiempo de suspensión.
/// <https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-powersetrequest>
pub fn corta_con_bateria() -> bool {
    let mut datos: SYSTEM_POWER_CAPABILITIES = unsafe { mem::zeroed() };
    (unsafe { GetPwrCapabilities(&mut datos) }) && datos.AoAc
}

pub fn programas() -> Vec<String> {
    let mut nombres: Vec<String> = procesos().into_iter().map(|(_, nombre)| nombre).collect();
    nombres.sort();
    nombres.dedup();
    nombres
}

/// Los que tienen alguna ventana con título.
pub fn programas_a_la_vista() -> Vec<String> {
    unsafe extern "system" fn apuntar(ventana: HWND, lista: LPARAM) -> BOOL {
        if IsWindowVisible(ventana) != 0 && GetWindowTextLengthW(ventana) > 0 {
            let mut proceso = 0;
            GetWindowThreadProcessId(ventana, &mut proceso);
            (*(lista as *mut Vec<u32>)).push(proceso);
        }
        1
    }
    let mut con_ventana: Vec<u32> = Vec::new();
    unsafe { EnumWindows(Some(apuntar), &raw mut con_ventana as LPARAM) };
    con_ventana.retain(|p| *p != std::process::id());
    // Son del propio Windows y están siempre.
    const FIJOS: [&str; 6] =
        ["explorer", "textinputhost", "applicationframehost", "shellexperiencehost", "systemsettings", "clicktodo"];
    procesos()
        .into_iter()
        .filter(|(id, nombre)| con_ventana.contains(id) && !FIJOS.contains(&nombre.as_str()))
        .map(|(_, nombre)| nombre)
        .collect()
}

fn procesos() -> Vec<(u32, String)> {
    let mut nombres = Vec::new();
    unsafe {
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if foto == INVALID_HANDLE_VALUE {
            return nombres;
        }
        let mut entrada: PROCESSENTRY32W = mem::zeroed();
        entrada.dwSize = mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut hay = Process32FirstW(foto, &mut entrada);
        while hay != 0 {
            let largo = entrada.szExeFile.iter().position(|&c| c == 0).unwrap_or(entrada.szExeFile.len());
            let nombre = String::from_utf16_lossy(&entrada.szExeFile[..largo]).to_lowercase();
            nombres.push((entrada.th32ProcessID, nombre.strip_suffix(".exe").unwrap_or(&nombre).to_string()));
            hay = Process32NextW(foto, &mut entrada);
        }
        CloseHandle(foto);
    }
    nombres
}

/// Lo que Windows dice tener pedido ahora mismo, sumando todos los programas.
fn pedido_en_total() -> Option<u32> {
    let mut estado = 0u32;
    let codigo = unsafe { CallNtPowerInformation(SystemExecutionState, ptr::null(), 0, (&raw mut estado).cast(), 4) };
    (codigo == 0).then_some(estado)
}

pub fn diagnostico() -> Vec<(&'static str, String)> {
    let si = |v: bool| if v { "sí" } else { "no" };
    let pedido = match pedido_en_total() {
        Some(e) => format!("sistema {}, pantalla {}", si(e & 1 != 0), si(e & 2 != 0)),
        None => "no se sabe".into(),
    };
    vec![
        ("Suspensión", if corta_con_bateria() { "moderna (S0)" } else { "clásica (S3)" }.into()),
        ("Pedido a Windows", pedido),
    ]
}
