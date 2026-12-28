//! La parte de la API C de libmpv 2.x que usa la app, cargada al arrancar.

use std::{
    ffi::{c_char, c_int, c_ulong, c_void},
    path::Path,
};

#[repr(C)]
pub struct Handle {
    _private: [u8; 0],
}

#[repr(C)]
pub struct RenderContext {
    _private: [u8; 0],
}

pub const FORMAT_STRING: c_int = 1;
pub const FORMAT_FLAG: c_int = 3;
pub const FORMAT_DOUBLE: c_int = 5;

pub const EVENT_NONE: c_int = 0;
pub const EVENT_SHUTDOWN: c_int = 1;
pub const EVENT_END_FILE: c_int = 7;
pub const EVENT_FILE_LOADED: c_int = 8;
pub const EVENT_PROPERTY_CHANGE: c_int = 22;
pub const END_FILE_REASON_ERROR: c_int = 4;

#[repr(C)]
pub struct RawEvent {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct EventProperty {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}

/// Solo el principio de la estructura; lo demás no se usa.
#[repr(C)]
pub struct EventEndFile {
    pub reason: c_int,
    pub error: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RenderParam {
    pub kind: c_int,
    pub data: *mut c_void,
}

impl RenderParam {
    pub const END: Self = Self {
        kind: 0,
        data: std::ptr::null_mut(),
    };

    pub fn new<T>(kind: c_int, data: &mut T) -> Self {
        Self {
            kind,
            data: (data as *mut T).cast(),
        }
    }
}

pub const PARAM_API_TYPE: c_int = 1;
pub const PARAM_NEXT_FRAME_INFO: c_int = 11;
pub const PARAM_SKIP_RENDERING: c_int = 13;
pub const PARAM_D3D11_INIT_PARAMS: c_int = 21;
pub const PARAM_D3D11_FBO: c_int = 22;

pub const UPDATE_FRAME: u64 = 1;
pub const FRAME_INFO_PRESENT: u64 = 1;
pub const FRAME_INFO_REDRAW: u64 = 2;

#[repr(C)]
#[derive(Default)]
pub struct RenderFrameInfo {
    pub flags: u64,
    pub target_time: i64,
}

pub type UpdateFn = extern "C" fn(*mut c_void);

/// SAFETY: la librería ejecuta código al cargarse; `path` tiene que ser de confianza.
#[cfg(windows)]
unsafe fn open(path: &Path) -> Result<libloading::Library, libloading::Error> {
    use libloading::os::windows::{
        Library, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
    Library::load_with_flags(path, flags).map(Into::into)
}

/// SAFETY: la librería ejecuta código al cargarse; `path` tiene que ser de confianza.
#[cfg(not(windows))]
unsafe fn open(path: &Path) -> Result<libloading::Library, libloading::Error> {
    libloading::Library::new(path)
}

macro_rules! api {
    ($($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        #[derive(Clone, Copy)]
        pub struct Api { $(pub $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)* }

        impl Api {
            /// Carga la librería y la deja en memoria hasta cerrar la app.
            pub fn load(path: &Path) -> Result<&'static Api, String> {
                if !path.is_absolute() {
                    return Err(format!("ruta no absoluta: {}", path.display()));
                }
                // SAFETY: es la libmpv que acompaña a la app, por ruta absoluta.
                let library = unsafe { open(path) }
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                let library = Box::leak(Box::new(library));
                let api = Api {
                    $($name: {
                        // SAFETY: las firmas se copiaron de client.h y render.h.
                        let symbol = unsafe { library.get(concat!("mpv_", stringify!($name), "\0").as_bytes()) };
                        *symbol.map_err(|e| e.to_string())?
                    },)*
                };
                // SAFETY: no recibe argumentos.
                let version = unsafe { (api.client_api_version)() } as u32;
                if version >> 16 != 2 {
                    return Err(format!("API de libmpv no compatible: {}.{}", version >> 16, version & 0xffff));
                }
                Ok(Box::leak(Box::new(api)))
            }
        }
    };
}

api! {
    client_api_version: fn() -> c_ulong;
    error_string: fn(c_int) -> *const c_char;
    create: fn() -> *mut Handle;
    initialize: fn(*mut Handle) -> c_int;
    terminate_destroy: fn(*mut Handle);
    set_option_string: fn(*mut Handle, *const c_char, *const c_char) -> c_int;
    set_property_string: fn(*mut Handle, *const c_char, *const c_char) -> c_int;
    command: fn(*mut Handle, *const *const c_char) -> c_int;
    observe_property: fn(*mut Handle, u64, *const c_char, c_int) -> c_int;
    wait_event: fn(*mut Handle, f64) -> *mut RawEvent;
    wakeup: fn(*mut Handle);
    render_context_create: fn(*mut *mut RenderContext, *mut Handle, *mut RenderParam) -> c_int;
    render_context_get_info: fn(*mut RenderContext, RenderParam) -> c_int;
    render_context_set_update_callback: fn(*mut RenderContext, Option<UpdateFn>, *mut c_void);
    render_context_update: fn(*mut RenderContext) -> u64;
    render_context_render: fn(*mut RenderContext, *mut RenderParam) -> c_int;
    render_context_report_swap: fn(*mut RenderContext);
    render_context_free: fn(*mut RenderContext);
}
