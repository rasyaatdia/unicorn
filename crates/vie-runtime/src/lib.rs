//! Dukungan runtime native minimal; tidak mengeksekusi source atau bytecode.
use std::alloc::{Layout, alloc, dealloc};
use std::ffi::c_char;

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
    // Layout telah divalidasi dan size bukan nol.
    unsafe { alloc(layout) }
}

/// Melepas blok yang sebelumnya dikembalikan `vie_runtime_alloc`.
///
/// # Safety
/// `ptr`, `size`, dan `alignment` harus tepat sesuai hasil alokasi yang sama;
/// pointer hanya boleh dilepas sekali.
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

/// ABI pesan statis yang dapat dilewatkan oleh runtime/compiler.
#[repr(C)]
pub struct VieRuntimeMessage {
    pub data: *const c_char,
    pub length: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
