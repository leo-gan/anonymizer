//! Page-aligned locked secret buffers (`mmap` + `mlock` + `MADV_DONTDUMP` + `zeroize`).

use zeroize::Zeroize;

#[cfg(unix)]
pub struct LockedBuf {
    ptr: *mut u8,
    mapped_len: usize,
    len: usize,
    mlocked: bool,
    dump_excluded: bool,
}

#[cfg(unix)]
unsafe impl Send for LockedBuf {}
#[cfg(unix)]
unsafe impl Sync for LockedBuf {}

#[cfg(unix)]
impl LockedBuf {
    pub fn new(len: usize) -> Self {
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        let page_size = if page > 0 { page as usize } else { 4096 };
        let mapped_len = if len == 0 {
            page_size
        } else {
            len.div_ceil(page_size) * page_size
        };

        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                mapped_len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        assert!(
            ptr != libc::MAP_FAILED && !ptr.is_null(),
            "mmap failed for LockedBuf"
        );

        let mlocked = unsafe { libc::mlock(ptr, mapped_len) == 0 };

        #[cfg(target_os = "linux")]
        let dump_excluded = unsafe { libc::madvise(ptr, mapped_len, libc::MADV_DONTDUMP) == 0 };

        #[cfg(not(target_os = "linux"))]
        let dump_excluded = false;

        Self {
            ptr: ptr.cast::<u8>(),
            mapped_len,
            len,
            mlocked,
            dump_excluded,
        }
    }

    pub fn from_slice(data: &[u8]) -> Self {
        let mut buf = Self::new(data.len());
        buf.as_mut_slice().copy_from_slice(data);
        buf
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn mlocked(&self) -> bool {
        self.mlocked
    }

    pub fn dump_excluded(&self) -> bool {
        self.dump_excluded
    }

    pub fn as_slice(&self) -> &[u8] {
        if self.len == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
        }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        if self.len == 0 {
            &mut []
        } else {
            unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
        }
    }

    pub fn wipe(&mut self) {
        if !self.ptr.is_null() && self.mapped_len > 0 {
            let full = unsafe { std::slice::from_raw_parts_mut(self.ptr, self.mapped_len) };
            full.zeroize();
        }
    }
}

#[cfg(unix)]
impl Drop for LockedBuf {
    fn drop(&mut self) {
        self.wipe();
        if !self.ptr.is_null() && self.mapped_len > 0 {
            if self.mlocked {
                unsafe {
                    let _ = libc::munlock(self.ptr.cast::<libc::c_void>(), self.mapped_len);
                }
                self.mlocked = false;
            }
            unsafe {
                let _ = libc::munmap(self.ptr.cast::<libc::c_void>(), self.mapped_len);
            }
            self.ptr = std::ptr::null_mut();
        }
    }
}

#[cfg(not(unix))]
pub struct LockedBuf {
    inner: Vec<u8>,
}

#[cfg(not(unix))]
impl LockedBuf {
    pub fn new(len: usize) -> Self {
        Self {
            inner: vec![0u8; len],
        }
    }

    pub fn from_slice(data: &[u8]) -> Self {
        Self {
            inner: data.to_vec(),
        }
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn mlocked(&self) -> bool {
        false
    }

    pub fn dump_excluded(&self) -> bool {
        false
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.inner
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.inner
    }

    pub fn wipe(&mut self) {
        self.inner.zeroize();
    }
}

#[cfg(not(unix))]
impl Drop for LockedBuf {
    fn drop(&mut self) {
        self.wipe();
    }
}
