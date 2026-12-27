//! Lo común a Linux y macOS.

pub fn ahora_del_dia() -> u64 {
    unsafe {
        let ahora = libc::time(std::ptr::null_mut());
        let mut hora: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&ahora, &mut hora).is_null() {
            return 0;
        }
        hora.tm_hour as u64 * 3600 + hora.tm_min as u64 * 60 + hora.tm_sec as u64
    }
}
