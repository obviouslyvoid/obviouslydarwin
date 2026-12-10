// SPDX-License-Identifier: MIT
//! One UI's `CustomFrequencyManagerService` (CFMS) while One UI's framework is down.
//!
//! Only One UI's `system_server` registers CFMS (`android.os.ICustomFrequencyManager`), and Samsung's SurfaceFlinger
//! asks for it (its GPIS client, for CPU and GPU frequency boosts). With `system_server` stopped each lookup waits
//! libbinder's full 5 s before it gives up ("Service CustomFrequencyManagerService didn't start. Returning NULL"), and
//! SurfaceFlinger does that again and again: the S25 FE's helper then waited up to 5 s for every buffer it posted
//! (docs/devices/s25-fe.md). The boosts are optional, so this registers a stand-in that answers every call at once with
//! "no exception, 0" (the answer OneOS's `OneOSCfmsStub` gives its Android guests' cameraserver), and no boost is ever
//! taken. Only when the name is not registered: while One UI runs, or on a phone without CFMS, nothing changes.
//!
//! The binder lives as long as this process: the return to One UI ends the helper before One UI's zygote starts, and
//! servicemanager drops a dead process's services, so the real `system_server` registers its own CFMS again.
//! libbinder_ndk is reached by dlopen and dlsym, so the library's NEEDED list (runtime/package/elf-check.sh) is as it
//! was.
use std::ffi::{c_char, c_void, CStr};

const NAME: &CStr = c"CustomFrequencyManagerService";
const DESCRIPTOR: &CStr = c"android.os.ICustomFrequencyManager";

type OnCreate = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
type OnDestroy = unsafe extern "C" fn(*mut c_void);
type OnTransact = unsafe extern "C" fn(*mut c_void, u32, *const c_void, *mut c_void) -> i32;

unsafe extern "C" fn on_create(args: *mut c_void) -> *mut c_void {
    args
}
unsafe extern "C" fn on_destroy(_user_data: *mut c_void) {}

/// AParcel_writeInt32, set once by `register` before the binder exists.
static WRITE_INT32: std::sync::OnceLock<unsafe extern "C" fn(*mut c_void, i32) -> i32> = std::sync::OnceLock::new();

unsafe extern "C" fn on_transact(_binder: *mut c_void, _code: u32, _in: *const c_void, out: *mut c_void) -> i32 {
    // "No exception" and an int 0: what an AIDL void, boolean or int method returns when it did nothing.
    if let (Some(write), false) = (WRITE_INT32.get(), out.is_null()) {
        // SAFETY: out is the reply parcel libbinder_ndk passed to this call; write is AParcel_writeInt32.
        unsafe {
            write(out, 0);
            write(out, 0);
        }
    }
    0 // STATUS_OK
}

/// Registers the stand-in when CFMS is not registered. Returns the line the helper logs.
pub fn register() -> String {
    // SAFETY: dlopen and dlsym of C strings; libbinder_ndk is a platform library every Android 10+ has.
    let lib = unsafe { libc::dlopen(c"libbinder_ndk.so".as_ptr(), libc::RTLD_NOW) };
    if lib.is_null() {
        return "CFMS stand-in: skipped (no libbinder_ndk)".into();
    }
    // SAFETY: dlsym of a C string in a library dlopen returned.
    let sym = |name: &CStr| unsafe { libc::dlsym(lib, name.as_ptr()) };
    let (check, add, dec, define, new, write, start) = (
        sym(c"AServiceManager_checkService"),
        sym(c"AServiceManager_addService"),
        sym(c"AIBinder_decStrong"),
        sym(c"AIBinder_Class_define"),
        sym(c"AIBinder_new"),
        sym(c"AParcel_writeInt32"),
        sym(c"ABinderProcess_startThreadPool"),
    );
    if [check, add, dec, define, new, write, start].iter().any(|p| p.is_null()) {
        return "CFMS stand-in: skipped (libbinder_ndk lacks a service symbol)".into();
    }
    // Optional (Android 13): without the token check, a client that writes no or another interface token is answered
    // too, as OneOSCfmsStub answers CFMS calls without enforcing the interface.
    let no_header = sym(c"AIBinder_Class_disableInterfaceTokenHeader");
    // SAFETY: the platform functions of libbinder_ndk, by their C signatures (binder_ibinder.h, binder_manager.h,
    // binder_parcel.h, binder_process.h).
    unsafe {
        let check: unsafe extern "C" fn(*const c_char) -> *mut c_void = std::mem::transmute(check);
        let add: unsafe extern "C" fn(*mut c_void, *const c_char) -> i32 = std::mem::transmute(add);
        let dec: unsafe extern "C" fn(*mut c_void) = std::mem::transmute(dec);
        let define: unsafe extern "C" fn(*const c_char, OnCreate, OnDestroy, OnTransact) -> *mut c_void =
            std::mem::transmute(define);
        let new: unsafe extern "C" fn(*const c_void, *mut c_void) -> *mut c_void = std::mem::transmute(new);
        let start: unsafe extern "C" fn() = std::mem::transmute(start);
        let _ =
            WRITE_INT32.set(std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, i32) -> i32>(write));

        let existing = check(NAME.as_ptr());
        if !existing.is_null() {
            dec(existing);
            return "CFMS stand-in: not needed (CustomFrequencyManagerService is registered)".into();
        }
        let class = define(DESCRIPTOR.as_ptr(), on_create, on_destroy, on_transact);
        if class.is_null() {
            return "CFMS stand-in: not registered (no binder class)".into();
        }
        if !no_header.is_null() {
            let disable: unsafe extern "C" fn(*mut c_void) = std::mem::transmute(no_header);
            disable(class);
        }
        let binder = new(class, std::ptr::null_mut());
        if binder.is_null() {
            return "CFMS stand-in: not registered (no binder)".into();
        }
        // app_process has started its binder threads already; a second start is a no-op in libbinder.
        start();
        let rc = add(binder, NAME.as_ptr());
        if rc != 0 {
            dec(binder);
            return format!("CFMS stand-in: addService failed ({rc}); SurfaceFlinger keeps waiting 5 s per lookup");
        }
        // The one strong reference is kept for the process's life: servicemanager holds the stand-in until it exits.
        "CFMS stand-in: registered (CustomFrequencyManagerService answers at once while One UI's framework is down)"
            .into()
    }
}
