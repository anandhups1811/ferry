//! Safe, single-threaded facade over the MTP transport. No device pointers
//! cross the worker thread boundary. Callbacks borrow their arguments only
//! for the synchronous duration of each libmtp call.
use serde::Serialize;
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    fs::File,
    os::fd::AsRawFd,
    ptr::NonNull,
    sync::Once,
};

pub type Result<T> = std::result::Result<T, String>;
pub const ROOT: u32 = u32::MAX;
#[derive(Clone, Debug, Serialize)]
pub struct Volume {
    pub id: u32,
    pub name: String,
    pub capacity: u64,
    pub free: u64,
    pub readonly: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub size: u64,
    pub modified: i64,
    pub folder: bool,
}
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub struct Place {
    pub volume: u32,
    pub parent: u32,
}
impl Place {
    pub fn child(self, id: u32) -> Self {
        Self { parent: id, ..self }
    }
}
pub type Progress<'a> = dyn FnMut(u64, u64) -> bool + 'a;
pub trait Phone {
    fn name(&self) -> &str;
    fn volumes(&mut self) -> Result<Vec<Volume>>;
    fn list(&mut self, place: Place) -> Result<Vec<Item>>;
    fn mkdir(&mut self, place: Place, name: &str) -> Result<u32>;
    fn receive(&mut self, id: u32, file: &File, progress: &mut Progress) -> Result<()>;
    fn send(
        &mut self,
        place: Place,
        name: &str,
        file: &File,
        progress: &mut Progress,
    ) -> Result<()>;
}

type Ptr = *mut c_void;
type Callback = extern "C" fn(u64, u64, *const c_void) -> c_int;
unsafe extern "C" {
    fn LIBMTP_Init();
    fn LIBMTP_Release_Device(device: Ptr);
    fn LIBMTP_Get_Friendlyname(device: Ptr) -> *mut c_char;
    fn LIBMTP_Get_Modelname(device: Ptr) -> *mut c_char;
    fn LIBMTP_FreeMemory(ptr: Ptr);
    fn LIBMTP_Clear_Errorstack(device: Ptr);
    fn LIBMTP_Create_Folder(device: Ptr, name: *mut c_char, parent: u32, storage: u32) -> u32;
    fn LIBMTP_Get_File_To_File_Descriptor(
        device: Ptr,
        id: u32,
        fd: c_int,
        cb: Callback,
        ctx: *const c_void,
    ) -> c_int;
    fn mtp_open(status: *mut c_int) -> Ptr;
    fn mtp_error(device: Ptr) -> *const c_char;
    fn mtp_volumes(
        device: Ptr,
        cb: extern "C" fn(Ptr, u32, *const c_char, u64, u64, c_int),
        ctx: Ptr,
    ) -> c_int;
    fn mtp_list(
        device: Ptr,
        volume: u32,
        parent: u32,
        cb: extern "C" fn(Ptr, u32, *const c_char, u64, i64, c_int),
        ctx: Ptr,
    ) -> c_int;
    fn mtp_put(
        device: Ptr,
        volume: u32,
        parent: u32,
        name: *const c_char,
        fd: c_int,
        size: u64,
        mtime: i64,
        cb: Callback,
        ctx: *const c_void,
    ) -> c_int;
}

unsafe fn string(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}
extern "C" fn volume_cb(
    ctx: Ptr,
    id: u32,
    name: *const c_char,
    capacity: u64,
    free: u64,
    readonly: c_int,
) {
    let out = unsafe { &mut *ctx.cast::<Vec<Volume>>() };
    let name = unsafe { string(name) };
    let unknown = capacity == u64::MAX || free == u64::MAX;
    out.push(Volume {
        id,
        name: if name.trim().is_empty() {
            format!("Storage {}", out.len() + 1)
        } else {
            name
        },
        capacity: if unknown { 0 } else { capacity },
        free: if unknown { 0 } else { free },
        readonly: readonly != 0,
    });
}
extern "C" fn entry_cb(
    ctx: Ptr,
    id: u32,
    name: *const c_char,
    size: u64,
    modified: i64,
    folder: c_int,
) {
    let out = unsafe { &mut *ctx.cast::<Vec<Item>>() };
    out.push(Item {
        id,
        name: unsafe { string(name) },
        size,
        modified,
        folder: folder != 0,
    });
}
extern "C" fn progress_cb(sent: u64, total: u64, ctx: *const c_void) -> c_int {
    let progress = unsafe { &mut *ctx.cast_mut().cast::<&mut Progress>() };
    i32::from(!progress(sent, total))
}

pub struct Android {
    handle: NonNull<c_void>,
    name: String,
}
impl Android {
    pub fn open() -> Result<Option<Self>> {
        static INIT: Once = Once::new();
        INIT.call_once(|| unsafe { LIBMTP_Init() });
        let mut status = 0;
        let Some(handle) = NonNull::new(unsafe { mtp_open(&mut status) }) else {
            return match status {
                0=>Ok(None),
                2=>Err("More than one MTP device is connected. Leave only the phone you want to use plugged in.".into()),
                1=>Err("Couldn’t open the phone. Unlock it, allow file access and quit any other Android transfer apps.".into()),
                _=>Err("USB scan failed. Reconnect the cable and allow the accessory on your Mac.".into()),
            };
        };
        let mut phone = Self {
            handle,
            name: String::new(),
        };
        unsafe {
            for read in [LIBMTP_Get_Friendlyname, LIBMTP_Get_Modelname] {
                let p = read(phone.ptr());
                if !p.is_null() {
                    phone.name = string(p).trim().to_owned();
                    LIBMTP_FreeMemory(p.cast());
                    if !phone.name.is_empty() {
                        break;
                    }
                }
            }
        }
        if phone.name.is_empty() {
            phone.name = "Android phone".into()
        }
        Ok(Some(phone))
    }
    fn ptr(&self) -> Ptr {
        self.handle.as_ptr()
    }
    fn error(&self, hint: &str) -> String {
        let detail = unsafe { string(mtp_error(self.ptr())) };
        if detail.is_empty() {
            hint.into()
        } else {
            format!("{hint} {}", detail.trim())
        }
    }
}
impl Drop for Android {
    fn drop(&mut self) {
        unsafe { LIBMTP_Release_Device(self.ptr()) }
    }
}
impl Phone for Android {
    fn name(&self) -> &str {
        &self.name
    }
    fn volumes(&mut self) -> Result<Vec<Volume>> {
        let mut out = Vec::new();
        let rc = unsafe { mtp_volumes(self.ptr(), volume_cb, (&raw mut out).cast()) };
        if rc != 0 || out.is_empty() {
            Err(
                "Storage is unavailable. Reconnect the phone, unlock it and allow File Transfer."
                    .into(),
            )
        } else {
            Ok(out)
        }
    }
    fn list(&mut self, place: Place) -> Result<Vec<Item>> {
        let mut out = Vec::new();
        let rc = unsafe {
            mtp_list(
                self.ptr(),
                place.volume,
                place.parent,
                entry_cb,
                (&raw mut out).cast(),
            )
        };
        if rc != 0 {
            Err(self.error(
                "Couldn’t read this folder completely. Check access on the phone and refresh.",
            ))
        } else {
            Ok(out)
        }
    }
    fn mkdir(&mut self, place: Place, name: &str) -> Result<u32> {
        let mut buf = CString::new(name)
            .map_err(|_| "Invalid folder name")?
            .into_bytes_with_nul();
        let id = unsafe {
            LIBMTP_Clear_Errorstack(self.ptr());
            LIBMTP_Create_Folder(
                self.ptr(),
                buf.as_mut_ptr().cast(),
                place.parent,
                place.volume,
            )
        };
        if id == 0 || id == ROOT {
            Err(self.error("Couldn’t create the folder. Check the name and write access."))
        } else {
            Ok(id)
        }
    }
    fn receive(&mut self, id: u32, file: &File, mut progress: &mut Progress) -> Result<()> {
        let rc = unsafe {
            LIBMTP_Clear_Errorstack(self.ptr());
            LIBMTP_Get_File_To_File_Descriptor(
                self.ptr(),
                id,
                file.as_raw_fd(),
                progress_cb,
                (&raw mut progress).cast(),
            )
        };
        if rc != 0 {
            Err(self.error("Couldn’t copy the file to your Mac."))
        } else {
            Ok(())
        }
    }
    fn send(
        &mut self,
        place: Place,
        name: &str,
        file: &File,
        mut progress: &mut Progress,
    ) -> Result<()> {
        let info = file.metadata().map_err(|e| e.to_string())?;
        let mtime = info
            .modified()
            .ok()
            .and_then(|v| v.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |v| v.as_secs() as i64);
        let name = CString::new(name).map_err(|_| "Invalid filename")?;
        let rc = unsafe {
            mtp_put(
                self.ptr(),
                place.volume,
                place.parent,
                name.as_ptr(),
                file.as_raw_fd(),
                info.len(),
                mtime,
                progress_cb,
                (&raw mut progress).cast(),
            )
        };
        if rc != 0 {
            Err(self.error("Couldn’t send the file. Check available space and write access."))
        } else {
            Ok(())
        }
    }
}
