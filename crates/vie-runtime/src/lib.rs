//! ABI runtime Unicorn: memory, owned UTF-8 buffers, streams, files, and environment.
//! Source-language bindings are layered separately so each handle has an explicit free operation.
use std::alloc::{Layout, alloc, dealloc};
use std::ffi::c_char;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::path::Path;

pub const VIE_OK: i32 = 0;
pub const VIE_EOF: i32 = 1;
pub const VIE_NOT_FOUND: i32 = 2;
pub const VIE_IO_ERROR: i32 = -1;
pub const VIE_INVALID_UTF8: i32 = -2;
pub const VIE_INVALID_ARGUMENT: i32 = -3;
pub const VIE_ALLOCATION_ERROR: i32 = -4;

/// Hasil string yang memiliki buffer sendiri.
/// `data[0..length]` berisi UTF-8; `capacity` hanya dipakai oleh operasi free.
/// Salinan struct ini tidak memiliki ownership kedua: free tepat satu kali.
#[repr(C)]
#[derive(Debug)]
pub struct VieRuntimeString {
    pub data: *mut u8,
    pub length: usize,
    pub capacity: usize,
    pub status: i32,
}
impl VieRuntimeString {
    fn empty(status: i32) -> Self {
        Self {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
            status,
        }
    }
}

/// Menghentikan proses setelah kegagalan fatal dari jalur native Unicorn.
#[unsafe(no_mangle)]
pub extern "C" fn vie_runtime_abort() -> ! {
    std::process::abort()
}

/// Mengalokasikan blok native dengan layout yang diminta. Null berarti gagal.
#[unsafe(no_mangle)]
pub extern "C" fn vie_runtime_alloc(size: usize, alignment: usize) -> *mut u8 {
    let Ok(layout) = Layout::from_size_align(size, alignment) else {
        return std::ptr::null_mut();
    };
    if size == 0 {
        return std::ptr::null_mut();
    }
    // SAFETY: layout telah divalidasi dan size bukan nol.
    unsafe { alloc(layout) }
}

/// Melepas blok yang sebelumnya dikembalikan `vie_runtime_alloc`.
///
/// # Safety
/// Pointer dan layout harus cocok dengan satu alokasi aktif dan belum pernah dilepas.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vie_runtime_dealloc(ptr: *mut u8, size: usize, alignment: usize) {
    if ptr.is_null() || size == 0 {
        return;
    }
    let Ok(layout) = Layout::from_size_align(size, alignment) else {
        return;
    };
    // SAFETY: caller menjamin pointer/layout berasal dari allocator ini.
    unsafe { dealloc(ptr, layout) }
}

fn owned_utf8(bytes: Vec<u8>) -> VieRuntimeString {
    if std::str::from_utf8(&bytes).is_err() {
        return VieRuntimeString::empty(VIE_INVALID_UTF8);
    }
    let mut bytes = std::mem::ManuallyDrop::new(bytes);
    VieRuntimeString {
        data: bytes.as_mut_ptr(),
        length: bytes.len(),
        capacity: bytes.capacity(),
        status: VIE_OK,
    }
}

/// Membaca satu baris UTF-8 dari stdin. Menghapus LF dan CRLF terminator.
/// `status` membedakan baris kosong sukses dari EOF dan I/O error.
#[unsafe(no_mangle)]
pub extern "C" fn vie_runtime_read_line() -> VieRuntimeString {
    let stdin = io::stdin();
    let mut bytes = Vec::new();
    match stdin.lock().read_until(b'\n', &mut bytes) {
        Ok(0) => VieRuntimeString::empty(VIE_EOF),
        Ok(_) => {
            if bytes.last() == Some(&b'\n') {
                bytes.pop();
            }
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
            owned_utf8(bytes)
        }
        Err(_) => VieRuntimeString::empty(VIE_IO_ERROR),
    }
}

/// Membaca file UTF-8 seluruhnya dan mengembalikan buffer yang harus di-free.
/// Path sendiri harus berupa UTF-8.
///
/// # Safety
/// `path` menunjuk `path_length` byte yang valid selama pemanggilan.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vie_runtime_file_read(
    path: *const u8,
    path_length: usize,
) -> VieRuntimeString {
    // SAFETY: caller menyediakan rentang yang valid; null/length diperiksa lebih dulu.
    let Some(path) = (unsafe { input_slice(path, path_length) }) else {
        return VieRuntimeString::empty(VIE_INVALID_ARGUMENT);
    };
    let Ok(path) = std::str::from_utf8(path) else {
        return VieRuntimeString::empty(VIE_INVALID_UTF8);
    };
    match fs::read(Path::new(path)) {
        Ok(bytes) => owned_utf8(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            VieRuntimeString::empty(VIE_NOT_FOUND)
        }
        Err(_) => VieRuntimeString::empty(VIE_IO_ERROR),
    }
}

/// Menulis byte UTF-8 ke file. `append != 0` mempertahankan isi lama.
///
/// # Safety
/// Path/data menunjuk rentang valid sepanjang pemanggilan; null hanya sah bila panjang nol.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vie_runtime_file_write(
    path: *const u8,
    path_length: usize,
    data: *const u8,
    data_length: usize,
    append: u8,
) -> i32 {
    // SAFETY: caller menyediakan rentang yang valid; helper menolak null untuk panjang nonzero.
    let (Some(path), Some(data)) = (unsafe { input_slice(path, path_length) }, unsafe {
        input_slice(data, data_length)
    }) else {
        return VIE_INVALID_ARGUMENT;
    };
    let Ok(path) = std::str::from_utf8(path) else {
        return VIE_INVALID_UTF8;
    };
    if std::str::from_utf8(data).is_err() {
        return VIE_INVALID_UTF8;
    }
    let mut options = OpenOptions::new();
    options
        .create(true)
        .write(true)
        .append(append != 0)
        .truncate(append == 0);
    match options
        .open(Path::new(path))
        .and_then(|mut file| file.write_all(data))
    {
        Ok(()) => VIE_OK,
        Err(_) => VIE_IO_ERROR,
    }
}

/// Menulis string UTF-8 ke stdout.
/// # Safety
/// `data` menunjuk `length` byte valid; null hanya sah bila length nol.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vie_runtime_stdout(data: *const u8, length: usize) -> i32 {
    // SAFETY: rentang divalidasi oleh caller dan null ditangani helper.
    let Some(data) = (unsafe { input_slice(data, length) }) else {
        return VIE_INVALID_ARGUMENT;
    };
    if std::str::from_utf8(data).is_err() {
        return VIE_INVALID_UTF8;
    }
    let mut stream = io::stdout().lock();
    match stream.write_all(data).and_then(|()| stream.flush()) {
        Ok(()) => VIE_OK,
        Err(_) => VIE_IO_ERROR,
    }
}

/// Menulis string UTF-8 ke stderr.
/// # Safety
/// `data` menunjuk `length` byte valid; null hanya sah bila length nol.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vie_runtime_stderr(data: *const u8, length: usize) -> i32 {
    // SAFETY: rentang divalidasi oleh caller dan null ditangani helper.
    let Some(data) = (unsafe { input_slice(data, length) }) else {
        return VIE_INVALID_ARGUMENT;
    };
    if std::str::from_utf8(data).is_err() {
        return VIE_INVALID_UTF8;
    }
    let mut stream = io::stderr().lock();
    match stream.write_all(data).and_then(|()| stream.flush()) {
        Ok(()) => VIE_OK,
        Err(_) => VIE_IO_ERROR,
    }
}

/// Membaca environment variable menjadi string owned. Missing key punya status tersendiri.
/// # Safety
/// `key` menunjuk `length` byte valid selama pemanggilan.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vie_runtime_env_get(key: *const u8, length: usize) -> VieRuntimeString {
    // SAFETY: rentang divalidasi caller dan null/length ditangani helper.
    let Some(key) = (unsafe { input_slice(key, length) }) else {
        return VieRuntimeString::empty(VIE_INVALID_ARGUMENT);
    };
    let Ok(key) = std::str::from_utf8(key) else {
        return VieRuntimeString::empty(VIE_INVALID_UTF8);
    };
    match std::env::var(key) {
        Ok(value) => owned_utf8(value.into_bytes()),
        Err(std::env::VarError::NotPresent) => VieRuntimeString::empty(VIE_NOT_FOUND),
        Err(std::env::VarError::NotUnicode(_)) => VieRuntimeString::empty(VIE_INVALID_UTF8),
    }
}

/// Memeriksa apakah path UTF-8 menunjuk entri filesystem yang ada.
/// # Safety
/// `path` menunjuk `length` byte valid selama pemanggilan.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vie_runtime_path_exists(path: *const u8, length: usize) -> i32 {
    // SAFETY: rentang divalidasi caller dan null/length ditangani helper.
    let Some(path) = (unsafe { input_slice(path, length) }) else {
        return 0;
    };
    let Ok(path) = std::str::from_utf8(path) else {
        return 0;
    };
    i32::from(Path::new(path).exists())
}

/// Melepas tepat satu buffer hasil `vie_runtime_read_line`, `file_read`, atau `env_get`.
/// Fungsi mengosongkan handle agar free kedua pada handle yang sama tidak melepas buffer lagi.
///
/// # Safety
/// `value` menunjuk struct mutable yang dikembalikan runtime, belum di-free dan tidak disalin.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vie_runtime_string_free(value: *mut VieRuntimeString) {
    if value.is_null() {
        return;
    }
    // SAFETY: contract meminta pointer ke struct output yang valid.
    let value = unsafe { &mut *value };
    if !value.data.is_null() && value.capacity > 0 {
        // SAFETY: pointer dan capacity berasal dari Vec yang dilepas di owned_utf8.
        unsafe {
            drop(Vec::from_raw_parts(
                value.data,
                value.length,
                value.capacity,
            ));
        }
    }
    *value = VieRuntimeString::empty(VIE_OK);
}

/// Mengembalikan slice input C ABI, termasuk slice kosong yang memakai pointer null.
unsafe fn input_slice<'a>(ptr: *const u8, length: usize) -> Option<&'a [u8]> {
    if ptr.is_null() {
        return (length == 0).then_some(&[]);
    }
    // SAFETY: caller menjamin pointer valid sepanjang length byte.
    Some(unsafe { std::slice::from_raw_parts(ptr, length) })
}

/// ABI pesan statis untuk runtime/compiler.
#[repr(C)]
pub struct VieRuntimeMessage {
    pub data: *const c_char,
    pub length: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "vie-runtime-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn native_memory_can_be_allocated_and_released() {
        let p = vie_runtime_alloc(16, 8);
        assert!(!p.is_null());
        // SAFETY: pointer menunjuk 16 byte yang baru dialokasikan.
        unsafe { p.write_bytes(0x5a, 16) };
        // SAFETY: ukuran/alignment cocok dengan alokasi di atas.
        unsafe { vie_runtime_dealloc(p, 16, 8) };
    }

    #[test]
    fn invalid_alignment_fails_without_panic() {
        assert!(vie_runtime_alloc(8, 3).is_null());
    }

    #[test]
    fn owned_string_file_read_write_and_free_have_explicit_lifecycle() {
        let path = temp("io");
        let path_bytes = path.to_str().unwrap().as_bytes();
        let data = "Unicorn 世界\n".as_bytes();
        // SAFETY: path/data slices are valid for this call.
        assert_eq!(
            unsafe {
                vie_runtime_file_write(
                    path_bytes.as_ptr(),
                    path_bytes.len(),
                    data.as_ptr(),
                    data.len(),
                    0,
                )
            },
            VIE_OK
        );
        // SAFETY: path slice is valid for this call.
        let mut result = unsafe { vie_runtime_file_read(path_bytes.as_ptr(), path_bytes.len()) };
        assert_eq!(result.status, VIE_OK);
        // SAFETY: runtime returned length bytes owned by result.
        assert_eq!(
            unsafe { std::slice::from_raw_parts(result.data, result.length) },
            data
        );
        // SAFETY: result is the unique returned owner and is freed exactly once.
        unsafe { vie_runtime_string_free(&mut result) };
        assert!(result.data.is_null());
        assert_eq!(result.status, VIE_OK);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn environment_and_path_apis_have_owned_results_and_explicit_statuses() {
        let key = format!("VIE_RUNTIME_TEST_{}", std::process::id());
        // SAFETY: the unique test key avoids changing another test's environment state.
        unsafe { std::env::set_var(&key, "nilai-環境") };
        let mut value = unsafe { vie_runtime_env_get(key.as_ptr(), key.len()) };
        assert_eq!(value.status, VIE_OK);
        // SAFETY: value owns the returned allocation until this free.
        assert_eq!(
            unsafe { std::slice::from_raw_parts(value.data, value.length) },
            "nilai-環境".as_bytes()
        );
        unsafe { vie_runtime_string_free(&mut value) };
        // SAFETY: removal only affects the unique key owned by this test.
        unsafe { std::env::remove_var(&key) };
        let missing = unsafe { vie_runtime_env_get(key.as_ptr(), key.len()) };
        assert_eq!(missing.status, VIE_NOT_FOUND);

        let path = temp("exists");
        fs::write(&path, b"x").unwrap();
        let bytes = path.to_str().unwrap().as_bytes();
        assert_eq!(
            unsafe { vie_runtime_path_exists(bytes.as_ptr(), bytes.len()) },
            1
        );
        let absent = temp("absent");
        let bytes = absent.to_str().unwrap().as_bytes();
        assert_eq!(
            unsafe { vie_runtime_path_exists(bytes.as_ptr(), bytes.len()) },
            0
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn invalid_utf8_and_missing_file_have_distinct_statuses() {
        let bad = [0xff];
        // SAFETY: byte arrays are valid slices for these calls.
        let utf8 = owned_utf8(bad.to_vec());
        assert_eq!(utf8.status, VIE_INVALID_UTF8);
        let path = temp("missing");
        let path = path.to_str().unwrap().as_bytes();
        let read = unsafe { vie_runtime_file_read(path.as_ptr(), path.len()) };
        assert_eq!(read.status, VIE_NOT_FOUND);
    }
}
