//! Descargas con el HTTP de Windows: sin otra pila de red dentro del ejecutable.

use std::ffi::c_void;
use windows::{
    core::{w, Error, HSTRING, PCWSTR},
    Win32::Networking::WinHttp::*,
};

#[derive(Debug)]
pub enum Failure {
    Network,
    Status(u32),
    TooBig,
    Url,
}

impl From<Error> for Failure {
    fn from(_: Error) -> Self {
        Self::Network
    }
}

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, Failure> {
        if raw.is_null() {
            return Err(Error::from_thread().into());
        }
        Ok(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: es el único dueño del handle.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

/// `progress` recibe los bytes recibidos y el total, si el servidor lo dice.
pub fn get(
    url: &str,
    limit: usize,
    progress: impl Fn(usize, Option<usize>),
) -> Result<Vec<u8>, Failure> {
    let (scheme, rest) = url.split_once("://").ok_or(Failure::Url)?;
    let (host, path) = rest.split_once('/').ok_or(Failure::Url)?;
    let secure = scheme == "https";
    let (host, port) = match host.split_once(':') {
        Some((host, port)) => (host, port.parse().map_err(|_| Failure::Url)?),
        None => (host, if secure { 443 } else { 80 }),
    };
    let (host, path) = (HSTRING::from(host), HSTRING::from(format!("/{path}")));
    let flags = if secure {
        WINHTTP_FLAG_SECURE
    } else {
        WINHTTP_OPEN_REQUEST_FLAGS(0)
    };

    // SAFETY: cada handle se comprueba y vive hasta el final; los búferes son locales.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("LumePlayer"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 20_000)?;
        let connection = Handle::new(WinHttpConnect(session.0, &host, port, 0))?;
        // Sigue las redirecciones, pero nunca de HTTPS a HTTP: es el valor inicial de WinHTTP.
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let status = number(&request, WINHTTP_QUERY_STATUS_CODE)?;
        if status != 200 {
            return Err(Failure::Status(status));
        }
        let total = number(&request, WINHTTP_QUERY_CONTENT_LENGTH)
            .ok()
            .map(|total| total as usize);
        if total.is_some_and(|total| total > limit) {
            return Err(Failure::TooBig);
        }
        let mut body = Vec::with_capacity(total.unwrap_or(0));
        let mut buffer = [0u8; 32 * 1024];
        loop {
            let mut read = 0;
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            )?;
            if read == 0 {
                return Ok(body);
            }
            if body.len() + read as usize > limit {
                return Err(Failure::TooBig);
            }
            body.extend_from_slice(&buffer[..read as usize]);
            progress(body.len(), total);
        }
    }
}

fn number(request: &Handle, header: u32) -> Result<u32, Failure> {
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: con FLAG_NUMBER, WinHTTP escribe un entero de 4 bytes.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            header | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut value as *mut u32).cast()),
            &mut size,
            std::ptr::null_mut(),
        )?;
    }
    Ok(value)
}
