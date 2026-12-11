//! The headset's OpenXR runtime, found three ways ([`Loader`]).
//!
//! The Quest publishes its runtime to apps as a system library
//! (`libopenxr_forwardloader.oculus.so`), so a Quest needs no loader: what
//! a loader would do is [`load`], the negotiation every runtime speaks, and
//! [`proc_addr`], which answers the two functions that are a loader's own.
//! Elsewhere (Valve's Steam Frame, whose Android apps run in its Lepton
//! container) the runtime is found the standard way, by the Khronos
//! loader for Android, which an APK may carry (`apk.sh --openxr-loader`):
//! it asks the system's runtime broker. Last, the runtime a system
//! manifest names, loaded as the Quest's is.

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

/// A way to the runtime.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loader {
    /// Meta's forward loader, a system library on a Quest.
    #[default]
    Meta,
    /// The Khronos loader for Android, carried in the APK: the standard
    /// way, through the system's runtime broker.
    Khronos,
    /// The runtime an `active_runtime.json` in a system folder names.
    System,
}

impl Loader {
    /// From its name in a test run's settings: `meta`, `khronos`,
    /// `system`.
    pub fn named(name: &str) -> Option<Loader> {
        match name {
            "meta" => Some(Loader::Meta),
            "khronos" => Some(Loader::Khronos),
            "system" => Some(Loader::System),
            _ => None,
        }
    }
}

/// The way tried first, if not Meta's.
static FIRST: OnceLock<Loader> = OnceLock::new();
/// How the runtime was found, once it was.
static FOUND: OnceLock<String> = OnceLock::new();

/// Tries `l` first when the headset starts (before [`crate::headset::Headset::new`]);
/// the others follow if it fails. For a test run: Meta's is first unless
/// this says otherwise.
pub fn prefer_loader(l: Loader) {
    let _ = FIRST.set(l);
}

/// How the runtime was found: the way, and the library.
pub fn runtime_found() -> Option<&'static str> {
    FOUND.get().map(String::as_str)
}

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
/// Where the system's active OpenXR runtime manifest may be on Android
/// (the Khronos loader's own search, system folders only).
const MANIFESTS: [&str; 5] = [
    "/product/etc/openxr/1/active_runtime.json",
    "/odm/etc/openxr/1/active_runtime.json",
    "/oem/etc/openxr/1/active_runtime.json",
    "/vendor/etc/openxr/1/active_runtime.json",
    "/system/etc/openxr/1/active_runtime.json",
];

/// The runtime library the first manifest found names.
fn active_runtime() -> Option<String> {
    MANIFESTS.iter().find_map(|m| {
        let json = std::fs::read_to_string(m).ok()?;
        crate::manifest::library_path(&json, m)
    })
}

/// The reason `dlopen` or `dlsym` last failed.
fn dl_error() -> String {
    // SAFETY: dlerror returns null or a C string of the last failure.
    unsafe {
        let e = libc::dlerror();
        if e.is_null() {
            "no reason given".into()
        } else {
            std::ffi::CStr::from_ptr(e as *const c_char)
                .to_string_lossy()
                .into_owned()
        }
    }
}

fn open(name: &str) -> Result<*mut c_void, String> {
    let c = std::ffi::CString::new(name).map_err(|_| format!("{name} is not a C string"))?;
    // SAFETY: a library name; the handle is kept for the process's life.
    let lib = unsafe { libc::dlopen(c.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if lib.is_null() {
        Err(format!("{name} won't load: {}", dl_error()))
    } else {
        Ok(lib)
    }
}

/// Tells a loader (or a runtime that wants it) the app's VM and activity.
///
/// # Safety
/// `init` is `xrInitializeLoaderKHR`; `a` the running activity.
unsafe fn initialize(init: xr::sys::pfn::InitializeLoaderKHR, a: Activity) -> Result<(), String> {
    use xr::sys;
    let info = sys::LoaderInitInfoAndroidKHR {
        ty: sys::LoaderInitInfoAndroidKHR::TYPE,
        next: std::ptr::null(),
        application_vm: a.vm,
        application_context: a.activity,
    };
    let r = unsafe { init(&info as *const _ as *const _) };
    if r == sys::Result::SUCCESS {
        Ok(())
    } else {
        Err(format!("xrInitializeLoaderKHR: {r:?}"))
    }
}

/// A runtime library, negotiated with as a loader does.
///
/// # Safety
/// `lib` is an OpenXR runtime's handle; `a` the running activity.
unsafe fn negotiate(
    lib: *mut c_void,
    a: Activity,
) -> Result<xr::sys::pfn::GetInstanceProcAddr, String> {
    use xr::sys::{self, NegotiateLoaderInfo, NegotiateRuntimeRequest};
    type Negotiate = unsafe extern "system" fn(
        *const NegotiateLoaderInfo,
        *mut NegotiateRuntimeRequest,
    ) -> sys::Result;
    unsafe {
        let init = libc::dlsym(lib, c"xrInitializeLoaderKHR".as_ptr());
        if !init.is_null() {
            initialize(
                std::mem::transmute::<*mut c_void, sys::pfn::InitializeLoaderKHR>(init),
                a,
            )?;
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
            Some(f) if r == sys::Result::SUCCESS => Ok(f),
            _ => Err(format!("the runtime would not negotiate: {r:?}")),
        }
    }
}

/// The Khronos loader the APK carries: its own `xrGetInstanceProcAddr`,
/// once told the activity.
///
/// # Safety
/// `a` is the running activity.
unsafe fn khronos(a: Activity) -> Result<xr::sys::pfn::GetInstanceProcAddr, String> {
    use xr::sys::{self, Handle as _};
    let lib = open("libopenxr_loader.so")?;
    unsafe {
        let f = libc::dlsym(lib, c"xrGetInstanceProcAddr".as_ptr());
        if f.is_null() {
            return Err("libopenxr_loader.so has no xrGetInstanceProcAddr".into());
        }
        let gipa: sys::pfn::GetInstanceProcAddr = std::mem::transmute(f);
        let mut init = None;
        let r = gipa(
            sys::Instance::NULL,
            c"xrInitializeLoaderKHR".as_ptr(),
            &mut init,
        );
        match init {
            Some(init) if r == sys::Result::SUCCESS => {
                initialize(
                    std::mem::transmute::<sys::pfn::VoidFunction, sys::pfn::InitializeLoaderKHR>(
                        init,
                    ),
                    a,
                )?;
            }
            _ => {
                return Err(format!(
                    "the Khronos loader has no xrInitializeLoaderKHR: {r:?}"
                ));
            }
        }
        Ok(gipa)
    }
}

/// Finds the runtime, each way in turn from the one preferred
/// ([`prefer_loader`]), for [`proc_addr`].
///
/// # Safety
/// `a` is the running activity.
pub(crate) unsafe fn load(a: Activity) -> Result<(), String> {
    if RUNTIME.get().is_some() {
        return Ok(());
    }
    let first = FIRST.get().copied().unwrap_or_default();
    let mut order = vec![first];
    for l in [Loader::Meta, Loader::Khronos, Loader::System] {
        if l != first {
            order.push(l);
        }
    }
    let mut why = Vec::new();
    for l in order {
        let got = unsafe {
            match l {
                Loader::Meta => open("libopenxr_forwardloader.oculus.so")
                    .and_then(|lib| negotiate(lib, a))
                    .map(|f| (f, "libopenxr_forwardloader.oculus.so".to_string())),
                Loader::Khronos => khronos(a).map(|f| (f, "libopenxr_loader.so".to_string())),
                Loader::System => match active_runtime() {
                    None => Err("no active_runtime.json names a runtime".into()),
                    Some(path) => open(&path)
                        .and_then(|lib| negotiate(lib, a))
                        .map(|f| (f, path)),
                },
            }
        };
        match got {
            Ok((f, lib)) => {
                RUNTIME.get_or_init(|| f);
                let how = format!("{l:?}: {lib}");
                crate::android::log(c"pk_xr", &format!("OpenXR runtime by {how}"));
                let _ = FOUND.set(how);
                return Ok(());
            }
            Err(e) => why.push(format!("{l:?}: {e}")),
        }
    }
    Err(format!("no OpenXR runtime found ({})", why.join("; ")))
}
