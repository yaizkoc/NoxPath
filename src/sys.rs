//! Windows API sarmalayıcıları (yönetici yetkisi gerektirmeyen çağrılar).
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows_sys::Win32::UI::Shell::ShellExecuteW;

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(Some(0)).collect()
}

#[derive(Clone)]
pub struct Drive {
    pub root: PathBuf,
    pub kind: &'static str,
    pub label: String,
    pub total: u64,
    pub free: u64,
}

pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u32)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| {
            let root = PathBuf::from(format!("{}:\\", (b'A' + i as u8) as char));
            let w = wide(root.as_os_str());
            let t = unsafe { GetDriveTypeW(w.as_ptr()) };
            let kind = match t {
                2 => "Çıkarılabilir",
                3 => "Yerel disk",
                4 => "Ağ sürücüsü",
                5 => "Optik sürücü",
                6 => "RAM disk",
                _ => "Sürücü",
            };
            let label = if t == 3 || t == 2 { crate::winapi::volume_label(&root) } else { String::new() };
            let (mut total, mut free) = (0u64, 0u64);
            // Ağ/optik sürücüler UI'yı bekletebilir; yalnızca yerel ve çıkarılabilir disklerde sor.
            if t == 3 || t == 2 {
                let (mut avail, mut tot, mut fr) = (0u64, 0u64, 0u64);
                if unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut tot, &mut fr) } != 0 {
                    total = tot;
                    free = fr;
                }
            }
            Drive { root, kind, label, total, free }
        })
        .collect()
}

/// Test modunda açılan son yol (gerçek uygulama başlatılmaz).
pub static LAST_OPEN: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Dosyayı varsayılan uygulamayla açar. Kabuk komutu kullanılmaz (dosya adı enjeksiyonu yok);
/// çağrı arka plan iş parçacığında yapılır, böylece yavaş işleyiciler arayüzü kilitlemez.
pub fn open(path: &Path) {
    #[cfg(feature = "testkit")]
    if std::env::var_os("FE_TEST_SCRIPT").is_some() {
        *LAST_OPEN.lock().unwrap() = Some(path.to_path_buf());
        return;
    }
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
        let verb = wide("open".as_ref());
        let p = wide(path.as_os_str());
        unsafe {
            ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), p.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
        }
    });
}

/// FILETIME -> "gg.aa.yyyy ss:dd" (yerel saat).
pub fn fmt_time(ft: u64) -> String {
    if ft == 0 {
        return String::new();
    }
    let f = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let mut utc: SYSTEMTIME = unsafe { std::mem::zeroed() };
    let mut loc: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe {
        if FileTimeToSystemTime(&f, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut loc) == 0 {
            return String::new();
        }
    }
    format!("{:02}.{:02}.{} {:02}:{:02}", loc.wDay, loc.wMonth, loc.wYear, loc.wHour, loc.wMinute)
}

/// (çalışma kümesi, tepe çalışma kümesi) MB.
pub fn mem_mb() -> (f64, f64) {
    let mut c: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (c.WorkingSetSize as f64 / 1048576.0, c.PeakWorkingSetSize as f64 / 1048576.0)
}
