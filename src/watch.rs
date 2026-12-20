//! Klasör değişikliği izleme (FindFirstChangeNotificationW). Salt okunur; yönetici yetkisi gerekmez.
use eframe::egui::Context;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Threading::WaitForMultipleObjects;

const FILTER: u32 = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES;

pub struct Watcher {
    set: Sender<Vec<PathBuf>>,
    pub changed: Receiver<PathBuf>,
    current: Vec<PathBuf>,
}

impl Watcher {
    pub fn new(ctx: &Context) -> Self {
        let (set, set_rx) = channel::<Vec<PathBuf>>();
        let (tx, changed) = channel();
        let cx = ctx.clone();
        std::thread::spawn(move || run(set_rx, tx, cx));
        Watcher { set, changed, current: vec![] }
    }

    /// İzlenecek klasörleri günceller (en çok 8). Değişmediyse bir şey yapmaz.
    pub fn watch(&mut self, mut dirs: Vec<PathBuf>) {
        dirs.sort();
        dirs.dedup();
        dirs.truncate(8);
        if dirs != self.current {
            self.current = dirs.clone();
            let _ = self.set.send(dirs);
        }
    }
}

fn run(set_rx: Receiver<Vec<PathBuf>>, tx: Sender<PathBuf>, cx: Context) {
    let mut dirs: Vec<PathBuf> = vec![];
    let mut handles: Vec<HANDLE> = vec![];
    let close = |h: &mut Vec<HANDLE>| {
        for x in h.drain(..) {
            unsafe { FindCloseChangeNotification(x) };
        }
    };
    loop {
        match set_rx.try_recv() {
            Ok(mut v) => {
                while let Ok(n) = set_rx.try_recv() {
                    v = n;
                }
                close(&mut handles);
                dirs.clear();
                for d in v {
                    let w: Vec<u16> = d.as_os_str().encode_wide().chain(Some(0)).collect();
                    let h = unsafe { FindFirstChangeNotificationW(w.as_ptr(), 0, FILTER) };
                    if h != INVALID_HANDLE_VALUE && !h.is_null() {
                        handles.push(h);
                        dirs.push(d);
                    }
                }
            }
            Err(TryRecvError::Disconnected) => break,
            Err(TryRecvError::Empty) => {}
        }
        if handles.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        }
        let r = unsafe { WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, 250) };
        let i = r.wrapping_sub(WAIT_OBJECT_0) as usize;
        if i < handles.len() {
            unsafe { FindNextChangeNotification(handles[i]) };
            if tx.send(dirs[i].clone()).is_err() {
                break;
            }
            cx.request_repaint();
        }
    }
    close(&mut handles);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_file_creation_in_temp_dir() {
        let d = std::env::temp_dir().join(format!("fe_watch_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut w = Watcher::new(&Context::default());
        w.watch(vec![d.clone()]);
        std::thread::sleep(std::time::Duration::from_millis(600));
        std::fs::write(d.join("yeni.txt"), b"x").unwrap();
        let got = w.changed.recv_timeout(std::time::Duration::from_secs(5)).expect("değişiklik bildirimi gelmedi");
        assert_eq!(got, d);
        std::fs::remove_dir_all(d).unwrap();
    }
}
