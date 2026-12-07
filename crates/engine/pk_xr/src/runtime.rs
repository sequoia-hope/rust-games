//! The headset's OpenXR runtime, found with no loader library.
//!
//! The Quest publishes its runtime to apps as a system library
//! (`libopenxr_forwardloader.oculus.so`), so no loader is shipped: what a
//! loader would do is [`load`], the negotiation every runtime speaks, and
//! [`proc_addr`], which answers the two functions that are a loader's own.

use std::ffi::{c_char, c_void};
use std::sync::OnceLock;

use openxr as xr;

/// The app's activity, as JNI has it: its VM and its `Activity` object.
#[derive(Clone, Copy, Debug)]
pub struct Activity {
    pub vm: *mut c_void,
    pub activity: *mut c_void,
}

/// Makes instances the Android way, on a runtime that is loaded already.
pub(crate) struct Platform(pub Activity);

// SAFETY: passes the caller's valid info on with the activity chained to it,
// as XR_KHR_android_create_instance asks.
unsafe impl xr::PlatformInfo for Platform {
    unsafe fn create_instance(
        &self,
        entry: &xr::Entry,
        info: xr::sys::InstanceCreateInfo,
    ) -> xr::Result<xr::sys::Instance> {
        // SAFETY: the pointers are the running activity's.
        unsafe {
            xr::AndroidPlatformInfo::new(self.0.vm, self.0.activity).create_instance(entry, info)
        }
    }
}

/// The runtime's `xrGetInstanceProcAddr`.
static RUNTIME: OnceLock<xr::sys::pfn::GetInstanceProcAddr> = OnceLock::new();

/// What apps get from a loader: the runtime's functions, and the two that
/// are the loader's own (there are no API layers).
pub(crate) unsafe extern "system" fn proc_addr(
    instance: xr::sys::Instance,
    name: *const c_char,
    out: *mut Option<xr::sys::pfn::VoidFunction>,
) -> xr::sys::Result {
    unsafe extern "system" fn no_layers(
        _: u32,
        count: *mut u32,
        _: *mut xr::sys::ApiLayerProperties,
    ) -> xr::sys::Result {
        unsafe { *count = 0 };
        xr::sys::Result::SUCCESS
    }
    let Some(runtime) = RUNTIME.get() else {
        return xr::sys::Result::ERROR_RUNTIME_UNAVAILABLE;
    };
    // SAFETY: the caller's arguments are the specification's; the two
    // functions have their names' signatures.
    unsafe {
        let own = match std::ffi::CStr::from_ptr(name).to_bytes() {
            b"xrEnumerateApiLayerProperties" => std::mem::transmute::<
                xr::sys::pfn::EnumerateApiLayerProperties,
                xr::sys::pfn::VoidFunction,
            >(no_layers),
            b"xrGetInstanceProcAddr" => std::mem::transmute::<
                xr::sys::pfn::GetInstanceProcAddr,
                xr::sys::pfn::VoidFunction,
            >(proc_addr),
            _ => return runtime(instance, name, out),
        };
        *out = Some(own);
    }
    xr::sys::Result::SUCCESS
}

/// Finds the system's runtime, for [`proc_addr`].
///
/// # Safety
/// `a` is the running activity.
pub(crate) unsafe fn load(a: Activity) -> Result<(), String> {
    use xr::sys::{self, NegotiateLoaderInfo, NegotiateRuntimeRequest};
    type Negotiate = unsafe extern "system" fn(
        *const NegotiateLoaderInfo,
        *mut NegotiateRuntimeRequest,
    ) -> sys::Result;
    if RUNTIME.get().is_some() {
        return Ok(());
    }
    unsafe {
        let lib = libc::dlopen(
            c"libopenxr_forwardloader.oculus.so".as_ptr(),
            libc::RTLD_NOW | libc::RTLD_LOCAL,
        );
        if lib.is_null() {
            let e = libc::dlerror();
            let why = if e.is_null() {
                "no reason given".into()
            } else {
                std::ffi::CStr::from_ptr(e as *const c_char).to_string_lossy()
            };
            return Err(format!("the headset's OpenXR runtime won't load: {why}"));
        }
        let init = libc::dlsym(lib, c"xrInitializeLoaderKHR".as_ptr());
        if !init.is_null() {
            let init: sys::pfn::InitializeLoaderKHR = std::mem::transmute(init);
            let info = sys::LoaderInitInfoAndroidKHR {
                ty: sys::LoaderInitInfoAndroidKHR::TYPE,
                next: std::ptr::null(),
                application_vm: a.vm,
                application_context: a.activity,
            };
            let r = init(&info as *const _ as *const _);
            if r != sys::Result::SUCCESS {
                return Err(format!("xrInitializeLoaderKHR: {r:?}"));
            }
        }
        let f = libc::dlsym(lib, c"xrNegotiateLoaderRuntimeInterface".as_ptr());
        if f.is_null() {
            return Err("the runtime has no xrNegotiateLoaderRuntimeInterface".into());
        }
        let negotiate: Negotiate = std::mem::transmute(f);
        let info = NegotiateLoaderInfo {
            struct_type: NegotiateLoaderInfo::TYPE,
            struct_version: NegotiateLoaderInfo::VERSION,
            struct_size: size_of::<NegotiateLoaderInfo>(),
            min_interface_version: 1,
            max_interface_version: 1,
            min_api_version: xr::Version::new(1, 0, 0),
            max_api_version: xr::Version::new(1, 0x3ff, 0xfff),
        };
        let mut req = NegotiateRuntimeRequest {
            struct_type: NegotiateRuntimeRequest::TYPE,
            struct_version: NegotiateRuntimeRequest::VERSION,
            struct_size: size_of::<NegotiateRuntimeRequest>(),
            runtime_interface_version: 0,
            runtime_api_version: xr::Version::new(0, 0, 0),
            get_instance_proc_addr: None,
        };
        let r = negotiate(&info, &mut req);
        match req.get_instance_proc_addr {
            Some(f) if r == sys::Result::SUCCESS => {
                RUNTIME.get_or_init(|| f);
                Ok(())
            }
            _ => Err(format!("the runtime would not negotiate: {r:?}")),
        }
    }
}
