//! Versiones nuevas: `latest.json` de GitHub, firma minisign y el instalador de Windows.
//! Todo bloquea, así que se llama desde otro hilo.

use super::http::{self, Failure};
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

const URL: &str = match option_env!("LUMEPLAYER_TEST_UPDATE_URL") {
    Some(url) => url,
    None => "https://github.com/DennisRom001/LumePlayer/releases/latest/download/latest.json",
};
/// Cambiarla dejaría sin actualizaciones a las copias ya instaladas.
const PUBKEY: &str = match option_env!("LUMEPLAYER_TEST_UPDATE_PUBKEY") {
    Some(key) => key,
    None => "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IENDMkU1MDg0Mjk2RTU3NzIKUldSeVYyNHBoRkF1ekgvZEs2UVNpdVplQmNaUi9hR1VvdEkyRy9Kd3NkczdwVzZhbUMvWmVMZWIK",
};
const RELEASES: &str = "https://github.com/DennisRom001/LumePlayer/releases/latest";
pub const VERSION: &str = match option_env!("LUMEPLAYER_TEST_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

const NSIS: &str = "windows-x86_64-nsis";
const MSI: &str = "windows-x86_64-msi";
const MANIFEST_LIMIT: usize = 1 << 20;
const INSTALLER_LIMIT: usize = 512 << 20;

#[derive(Deserialize)]
struct Manifest {
    version: String,
    platforms: HashMap<String, Package>,
}

#[derive(Debug, Clone, Deserialize)]
struct Package {
    url: String,
    signature: String,
}

#[derive(Debug, Clone)]
pub struct Update {
    pub version: String,
    package: Package,
    msi: bool,
}

/// La clave de esta copia en `latest.json`. `None` si no la puso un instalador: un
/// ejecutable suelto lo reemplaza el usuario.
fn target() -> Option<&'static str> {
    let exe = std::env::current_exe().ok()?;
    target_of(
        &exe,
        std::env::var_os("ProgramFiles").as_deref().map(Path::new),
    )
}

fn target_of(exe: &Path, programs: Option<&Path>) -> Option<&'static str> {
    if exe.with_file_name("uninstall.exe").exists() {
        return Some(NSIS);
    }
    // El MSI instala para todo el equipo.
    programs.is_some_and(|p| exe.starts_with(p)).then_some(MSI)
}

/// Si no, solo se puede avisar y abrir la página de descarga.
pub fn installs_itself() -> bool {
    target().is_some()
}

pub fn open_releases() -> io::Result<()> {
    Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", RELEASES])
        .spawn()
        .map(drop)
}

fn describe(failure: Failure) -> String {
    match failure {
        Failure::Network => "No se pudo conectar con GitHub".into(),
        Failure::Status(404) => "GitHub no devolvió una versión publicada".into(),
        Failure::Status(code) => format!("GitHub respondió con un error ({code})"),
        Failure::TooBig | Failure::Url => "La versión publicada no es válida".into(),
    }
}

pub fn check() -> Result<Option<Update>, String> {
    // El instalador que trajo esta versión ya no hace falta.
    let _ = fs::remove_dir_all(downloads());
    let found = find(URL, VERSION, target().unwrap_or(NSIS))?;
    match &found {
        Some(update) if !secure(URL, &update.package.url) => {
            Err("La descarga no usa una conexión segura".into())
        }
        _ => Ok(found),
    }
}

/// La consulta va por HTTPS y el archivo que indique también debe hacerlo.
fn secure(manifest: &str, download: &str) -> bool {
    !manifest.starts_with("https:") || download.starts_with("https:")
}

fn find(url: &str, current: &str, target: &str) -> Result<Option<Update>, String> {
    let bytes = http::get(url, MANIFEST_LIMIT, |_, _| {}).map_err(describe)?;
    let invalid = || describe(Failure::Url);
    let mut manifest: Manifest = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if number(&manifest.version).ok_or_else(invalid)? <= number(current).ok_or_else(invalid)? {
        return Ok(None);
    }
    let package = manifest
        .platforms
        .remove(target)
        .ok_or("La versión publicada no incluye este sistema")?;
    Ok(Some(Update {
        version: manifest.version,
        package,
        msi: target == MSI,
    }))
}

fn number(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let number = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(number)
}

/// Descarga y comprueba la firma. `progress` recibe el porcentaje cuando cambia.
pub fn download(update: &Update, progress: impl Fn(u8)) -> Result<Vec<u8>, String> {
    download_with(update, PUBKEY, progress)
}

fn download_with(update: &Update, key: &str, progress: impl Fn(u8)) -> Result<Vec<u8>, String> {
    let shown = std::cell::Cell::new(0);
    let bytes = http::get(&update.package.url, INSTALLER_LIMIT, |received, total| {
        let percent = match total {
            Some(total) if total > 0 => (received as u64 * 100 / total as u64).min(100) as u8,
            _ => 0,
        };
        if percent != shown.replace(percent) {
            progress(percent);
        }
    })
    .map_err(describe)?;
    if !signed(&bytes, &update.package.signature, key) {
        return Err("La firma no es válida; no se instaló nada".into());
    }
    Ok(bytes)
}

fn signed(bytes: &[u8], signature: &str, key: &str) -> bool {
    let check = || {
        let key = PublicKey::decode(&unwrap_base64(key)?).ok()?;
        let signature = Signature::decode(&unwrap_base64(signature)?).ok()?;
        key.verify(bytes, &signature, true).ok()
    };
    check().is_some()
}

/// cargo-packager guarda las llaves y firmas de minisign envueltas en base64.
fn unwrap_base64(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut count) = (0u32, 0);
    for c in text.trim().trim_end_matches('=').bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    String::from_utf8(bytes).ok()
}

/// Solo lanza el instalador, que espera a que la app se cierre: si el sistema no lo deja
/// arrancar, la app sigue abierta y puede explicarlo.
pub fn install(update: &Update, bytes: Vec<u8>) -> Result<(), String> {
    launch(&bytes, update.msi).map_err(|error| blocked(&error))
}

fn blocked(error: &io::Error) -> String {
    match error.raw_os_error() {
        // ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION
        Some(4551) => "Windows bloqueó el instalador (Control inteligente de aplicaciones). \
             No se cambió nada: sigues en esta versión"
            .into(),
        _ => format!("No se pudo abrir el instalador ({error})"),
    }
}

fn downloads() -> PathBuf {
    std::env::temp_dir().join("lume-player-update")
}

fn launch(bytes: &[u8], msi: bool) -> io::Result<()> {
    let dir = downloads();
    match fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => fs::create_dir(&dir)?,
    }
    let file = dir.join(if msi { "setup.msi" } else { "setup.exe" });
    fs::write(&file, bytes)?;
    let mut command = if msi {
        let mut command = Command::new("msiexec.exe");
        command
            .arg("/i")
            .arg(&file)
            .args(["/passive", "/promptrestart", "AUTOLAUNCHAPP=True"]);
        command
    } else {
        let mut command = Command::new(&file);
        // Con barra de progreso, reabre la app y respeta los accesos directos borrados.
        command.args(["/P", "/R", "/UPDATE"]);
        command
    };
    let started = command.spawn().map(drop);
    if started.is_err() {
        let _ = fs::remove_dir_all(&dir);
    }
    started
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    /// Par de prueba, sin relación con la llave de las versiones publicadas.
    const KEY: &str = include_str!("../../tests/update/test.pub");
    const SIGNATURE: &str = include_str!("../../tests/update/installer.bin.sig");
    const INSTALLER: &[u8] = include_bytes!("../../tests/update/installer.bin");

    /// Servidor mínimo que responde siempre con estos archivos.
    fn serve(files: Vec<(&'static str, Vec<u8>)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let root = base.clone();
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buffer = [0; 4096];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let line = String::from_utf8_lossy(&buffer[..read]).into_owned();
                let path = line.split(' ').nth(1).unwrap_or("");
                let found = files.iter().find(|(name, _)| *name == path);
                let (code, body) = match found {
                    Some((_, body)) => ("200 OK", body.clone()),
                    None => ("404 Not Found", Vec::new()),
                };
                let body = match String::from_utf8(body) {
                    Ok(text) => text.replace("{base}", &root).into_bytes(),
                    Err(e) => e.into_bytes(),
                };
                let head = format!(
                    "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        base
    }

    fn manifest(signature: &str) -> Vec<u8> {
        serde_json::json!({
            "version": "0.3.0",
            "pub_date": "2026-12-24T02:37:33.036Z",
            "platforms": {
                "windows-x86_64-nsis": {
                    "signature": signature.trim(), "url": "{base}/x.exe", "format": "nsis"
                }
            }
        })
        .to_string()
        .into_bytes()
    }

    fn look(base: &str, version: &str, target: &str) -> Result<Option<Update>, String> {
        find(&format!("{base}/latest.json"), version, target)
    }

    #[test]
    fn finds_downloads_and_verifies() {
        let base = serve(vec![
            ("/latest.json", manifest(SIGNATURE)),
            ("/x.exe", INSTALLER.to_vec()),
        ]);
        assert!(look(&base, "0.3.0", NSIS).unwrap().is_none());
        assert!(
            look(&base, "0.4.0", NSIS).unwrap().is_none(),
            "no retrocede"
        );
        let update = look(&base, "0.2.0", NSIS).unwrap().unwrap();
        let last = std::cell::Cell::new(0);
        assert_eq!(
            download_with(&update, KEY, |p| last.set(p)).unwrap(),
            INSTALLER
        );
        assert_eq!(last.get(), 100);
        let error = look(&base, "0.2.0", "darwin-aarch64-app").unwrap_err();
        assert!(error.starts_with("La versión publicada no incluye"));
    }

    #[test]
    fn tampered_or_missing_files_are_refused() {
        let mut changed = INSTALLER.to_vec();
        changed[0] ^= 1;
        let base = serve(vec![
            ("/latest.json", manifest(SIGNATURE)),
            ("/x.exe", changed),
        ]);
        let update = look(&base, "0.2.0", NSIS).unwrap().unwrap();
        let error = download_with(&update, KEY, |_| {}).unwrap_err();
        assert!(error.starts_with("La firma no es válida"), "{error}");

        let error = look(&serve(Vec::new()), "0.2.0", "x").unwrap_err();
        assert!(error.starts_with("GitHub no devolvió"), "{error}");
        // Un puerto cerrado.
        let error = look("http://127.0.0.1:9", "0.2.0", "x").unwrap_err();
        assert!(error.starts_with("No se pudo conectar"), "{error}");
    }

    #[test]
    fn a_foreign_key_is_refused() {
        assert!(signed(INSTALLER, SIGNATURE, KEY));
        assert!(!signed(INSTALLER, SIGNATURE, PUBKEY));
        assert!(!signed(INSTALLER, "roto", KEY));
        assert!(!signed(INSTALLER, "", KEY));
    }

    #[test]
    fn compares_versions() {
        assert!(number("0.10.0") > number("0.9.9"));
        assert_eq!(number("1.2.3"), Some([1, 2, 3]));
        assert_eq!(number("v1.2.3"), None);
        assert_eq!(number("1.2"), None);
        assert_eq!(number("1.2.3.4"), None);
    }

    #[test]
    fn downloads_only_over_https() {
        assert!(secure("https://a/latest.json", "https://b/x.exe"));
        assert!(!secure("https://a/latest.json", "http://b/x.exe"));
    }

    #[test]
    fn an_installer_that_cannot_start_is_an_error() {
        // Los bytes no son un programa: Windows se niega y no queda nada en el disco.
        let error = launch(INSTALLER, false).unwrap_err();
        assert!(blocked(&error).starts_with("No se pudo abrir el instalador"));
        assert!(!downloads().exists());
        let policy = io::Error::from_raw_os_error(4551);
        assert!(blocked(&policy).starts_with("Windows bloqueó el instalador"));
    }

    #[test]
    fn knows_which_installer_put_it_here() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("lume-player.exe");
        assert_eq!(target_of(&exe, None), None);
        assert_eq!(target_of(&exe, Some(dir.path())), Some(MSI));
        fs::write(dir.path().join("uninstall.exe"), "").unwrap();
        assert_eq!(target_of(&exe, None), Some(NSIS));
    }
}
