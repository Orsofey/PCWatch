//! Быстрый read-only обмер каталога для PCWatch.
//!
//! Замена `PCWatch.Core.FileOps.Measure`: тот же контракт (сумма размеров и
//! количество файлов, опционально — только файлы старше `min_age`), но без
//! аллокации `FileInfo` на каждый файл и с параллельным обходом подкаталогов.
//!
//! Почему это быстрее:
//!  * `DirEntry::metadata()` на Windows отдаёт размер и время из уже
//!    прочитанной записи каталога (`FindNextFileW`), без отдельного syscall;
//!  * нет `string[]` на каждый каталог и нет объектов на каждый файл;
//!  * подкаталоги обходятся параллельно через rayon.
//!
//! C-ABI специально простой: строка — UTF-8 байты + длина, без NUL.

use rayon::prelude::*;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

static CANCELLED: AtomicI32 = AtomicI32::new(0);
static SCAN_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default, Clone, Copy)]
struct Acc {
    bytes: u64,
    files: u64,
}

impl Acc {
    fn merge(self, other: Acc) -> Acc {
        Acc {
            bytes: self.bytes + other.bytes,
            files: self.files + other.files,
        }
    }
}

fn is_reparse(attributes: u32) -> bool {
    attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn fresh_enough(modified: Option<SystemTime>, cutoff: Option<SystemTime>) -> bool {
    match cutoff {
        None => true,
        Some(limit) => modified.map(|m| m <= limit).unwrap_or(false),
    }
}

/// Обходит каталог и возвращает суммарный размер и количество файлов.
/// Ошибки доступа к отдельным записям игнорируются, как и в оригинале.
fn walk(dir: &Path, cutoff: Option<SystemTime>) -> Acc {
    if CANCELLED.load(Ordering::Relaxed) != 0 {
        return Acc::default();
    }
    let mut acc = Acc::default();
    let mut subdirs: Vec<PathBuf> = Vec::new();

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return acc,
    };

    for entry in entries.flatten() {
        if CANCELLED.load(Ordering::Relaxed) != 0 {
            return acc;
        }
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            let skip = entry
                .metadata()
                .map(|meta| is_reparse(meta.file_attributes()))
                .unwrap_or(true);
            if !skip {
                subdirs.push(entry.path());
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if is_reparse(meta.file_attributes()) {
            continue;
        }
        if fresh_enough(meta.modified().ok(), cutoff) {
            acc.bytes += meta.len();
            acc.files += 1;
        }
    }

    if !subdirs.is_empty() {
        let nested = subdirs
            .par_iter()
            .map(|child| walk(child, cutoff))
            .reduce(Acc::default, Acc::merge);
        acc = acc.merge(nested);
    }

    acc
}

fn measure(root: &Path, cutoff: Option<SystemTime>) -> Option<Acc> {
    let meta = fs::symlink_metadata(root).ok()?;
    if is_reparse(meta.file_attributes()) {
        return Some(Acc::default());
    }
    if meta.is_file() {
        if fresh_enough(meta.modified().ok(), cutoff) {
            return Some(Acc {
                bytes: meta.len(),
                files: 1,
            });
        }
        return Some(Acc::default());
    }
    if !meta.is_dir() {
        return None;
    }
    Some(walk(root, cutoff))
}

/// Замеряет каталог или файл.
///
/// # Safety
/// `path` должен указывать на `len` валидных байт UTF-8, `out_bytes` и
/// `out_files` — на записываемые `u64`. Callback, если передан, должен быть
/// потокобезопасным и оставаться действительным до возврата функции.
#[no_mangle]
pub unsafe extern "C" fn scan_measure(
    path: *const u8,
    len: usize,
    min_age_ticks: i64,
    out_bytes: *mut u64,
    out_files: *mut u64,
    cancel_callback: Option<extern "C" fn() -> i32>,
) -> i32 {
    if path.is_null() || out_bytes.is_null() || out_files.is_null() {
        return -1;
    }
    let raw = std::slice::from_raw_parts(path, len);
    let text = match std::str::from_utf8(raw) {
        Ok(text) => text,
        Err(_) => return -1,
    };
    let _guard = match SCAN_LOCK.lock() {
        Ok(guard) => guard,
        Err(_) => return -4,
    };
    let cutoff = if min_age_ticks <= 0 {
        None
    } else {
        Some(SystemTime::now() - Duration::from_secs_f64(min_age_ticks as f64 / 10_000_000.0))
    };
    CANCELLED.store(0, Ordering::Relaxed);
    let cancel_thread = match cancel_callback {
        None => None,
        Some(callback) => {
            let callback_ptr = callback as usize;
            Some(std::thread::spawn(move || {
                let callback: extern "C" fn() -> i32 = unsafe { std::mem::transmute(callback_ptr) };
                while CANCELLED.load(Ordering::Relaxed) == 0 {
                    if callback() != 0 {
                        let _ = CANCELLED.compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            }))
        }
    };
    let result = measure(Path::new(text), cutoff);
    CANCELLED.store(2, Ordering::Relaxed);
    if let Some(thread) = cancel_thread {
        let _ = thread.join();
    }
    if CANCELLED.load(Ordering::Relaxed) == 1 {
        return -3;
    }
    match result {
        Some(acc) => {
            *out_bytes = acc.bytes;
            *out_files = acc.files;
            0
        }
        None => -2,
    }
}

/// Версия протокола — чтобы C#/Python могли проверить, что загрузилась нужная сборка.
#[no_mangle]
pub extern "C" fn scan_abi_version() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_current_dir() {
        let acc = measure(Path::new("."), None).expect("cwd");
        assert!(acc.files >= 1);
        assert!(acc.bytes >= 1);
    }
}
