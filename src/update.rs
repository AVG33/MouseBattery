use super::*;
use windows_sys::Win32::{
    Networking::WinHttp::*, Security::Cryptography::*, Storage::FileSystem::*, System::Com::*,
};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
#[used]
#[cfg(feature = "mouse")]
static MARK: &str = concat!(
    "BatteryNative/MouseBattery/",
    env!("CARGO_PKG_VERSION"),
    "/win64"
);
#[used]
#[cfg(not(feature = "mouse"))]
static MARK: &str = concat!(
    "BatteryNative/DualSenseBattery/",
    env!("CARGO_PKG_VERSION"),
    "/win64"
);
pub fn sha(bytes: &[u8]) -> Res<[u8; 32]> {
    unsafe {
        let mut h = null_mut();
        let mut result = [0; 32];
        ensure(
            BCryptOpenAlgorithmProvider(&mut h, BCRYPT_SHA256_ALGORITHM, null(), 0) == 0,
            "SHA-256",
        )?;
        let code = BCryptHash(
            h,
            null(),
            0,
            bytes.as_ptr(),
            bytes.len() as _,
            result.as_mut_ptr(),
            32,
        );
        BCryptCloseAlgorithmProvider(h, 0);
        ensure(code == 0, "SHA-256")?;
        Ok(result)
    }
}
struct Http(*mut c_void);
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn request(host: &str, path: &str, limit: usize, redirects: u8) -> Res<Vec<u8>> {
    unsafe {
        let err = "GitHub недоступен. Проверьте подключение.";
        let s = Http(WinHttpOpen(wide(MARK).as_ptr(), 4, null(), null(), 0));
        ensure(!s.0.is_null(), err)?;
        WinHttpSetTimeouts(s.0, 10000, 12000, 15000, 15000);
        let c = Http(WinHttpConnect(s.0, wide(host).as_ptr(), 443, 0));
        ensure(!c.0.is_null(), err)?;
        let r = Http(WinHttpOpenRequest(
            c.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ));
        ensure(!r.0.is_null(), err)?;
        let no = 0u32;
        ensure(
            WinHttpSetOption(r.0, 88, (&no as *const u32).cast(), 4) != 0
                && WinHttpSendRequest(r.0, null(), 0, null(), 0, 0, 0) != 0
                && WinHttpReceiveResponse(r.0, null_mut()) != 0,
            err,
        )?;
        let mut code = 0u32;
        ensure(
            WinHttpQueryHeaders(
                r.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut code as *mut u32).cast(),
                &mut 4,
                null_mut(),
            ) != 0,
            err,
        )?;
        if (300..400).contains(&code) && redirects > 0 {
            let mut loc = [0u16; 8192];
            ensure(
                WinHttpQueryHeaders(
                    r.0,
                    33,
                    null(),
                    loc.as_mut_ptr().cast(),
                    &mut 16384,
                    null_mut(),
                ) != 0,
                err,
            )?;
            let url = string(&loc);
            let (domain, tail) = url
                .strip_prefix("https://")
                .and_then(|u| u.split_once('/'))
                .ok_or(err)?;
            ensure(
                matches!(
                    domain,
                    "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
                ),
                "Недопустимый адрес",
            )?;
            return request(domain, &format!("/{tail}"), limit, redirects - 1);
        }
        ensure(code == 200, err)?;
        let mut out = vec![];
        let mut buf = [0u8; 16384];
        loop {
            let mut n = 0;
            ensure(
                WinHttpReadData(r.0, buf.as_mut_ptr().cast(), 16384, &mut n) != 0,
                err,
            )?;
            if n == 0 {
                break;
            }
            ensure(out.len() + n as usize <= limit, "Размер ответа")?;
            out.extend(&buf[..n as usize]);
        }
        Ok(out)
    }
}
#[derive(Clone, Debug)]
pub struct Asset {
    pub version: String,
    path: String,
    size: usize,
    digest: String,
}
fn version(s: &str) -> Option<[u16; 3]> {
    let parts = s
        .split('.')
        .map(|x| x.parse::<u16>().ok())
        .collect::<Option<Vec<_>>>()?;
    parts.try_into().ok()
}
fn parse(b: &[u8]) -> Res<Option<Asset>> {
    let e = "Не удалось проверить релиз";
    let r: serde_json::Value = serde_json::from_slice(b).map_err(|_| e)?;
    ensure(r["draft"] == false && r["prerelease"] == false, e)?;
    let v = r["tag_name"]
        .as_str()
        .and_then(|v| v.strip_prefix('v'))
        .ok_or(e)?;
    if version(v).ok_or(e)? <= version(VERSION).unwrap() {
        return Ok(None);
    }
    let path = format!("/AVG33/{PRODUCT}/releases/download/v{v}/{PRODUCT}-x64.exe");
    for a in r["assets"].as_array().ok_or(e)? {
        if a["name"] != format!("{PRODUCT}-x64.exe")
            || a["state"] != "uploaded"
            || a["browser_download_url"] != format!("https://github.com{path}")
        {
            continue;
        }
        let size = a["size"].as_u64().ok_or(e)? as usize;
        let digest = a["digest"]
            .as_str()
            .and_then(|s| s.strip_prefix("sha256:"))
            .ok_or(e)?;
        ensure(
            (1024..=16777216).contains(&size)
                && digest.len() == 64
                && digest.bytes().all(|c| c.is_ascii_hexdigit()),
            e,
        )?;
        return Ok(Some(Asset {
            path,
            version: v.into(),
            size,
            digest: digest.into(),
        }));
    }
    Err(e.into())
}
pub fn latest() -> Res<Option<Asset>> {
    let f = || {
        request(
            "api.github.com",
            &format!("/repos/AVG33/{PRODUCT}/releases/latest"),
            524288,
            0,
        )
    };
    parse(&f().or_else(|_| {
        wait(1100);
        f()
    })?)
}
fn event(id: &str, kind: &str, create: bool) -> Res<Handle> {
    let name = wide(&format!(r"Local\{PRODUCT}.Update.{id}.{kind}"));
    let h = unsafe {
        if create {
            CreateEventW(null(), 0, 0, name.as_ptr())
        } else {
            OpenEventW(0x100002, 0, name.as_ptr())
        }
    };
    ensure(!h.is_null(), "Нет подтверждения запуска")?;
    Ok(Handle(h))
}
pub fn accept(id: &str) -> bool {
    if id.len() != 32 || !id.bytes().all(|v| v.is_ascii_hexdigit()) {
        return false;
    }
    let (Ok(ready), Ok(go)) = (event(id, "ready", false), event(id, "go", false)) else {
        return false;
    };
    unsafe {
        SetEvent(ready.0);
        if WaitForSingleObject(go.0, 20000) != 0 {
            return false;
        }
    }
    let backup = format!("{}.prev-{id}", system::exe());
    thread::spawn(move || {
        for _ in 0..30 {
            wait(500);
            if fs::remove_file(&backup).is_ok() {
                break;
            }
        }
    });
    true
}
fn verify(a: &Asset, b: &[u8]) -> Res<()> {
    let marker = format!("BatteryNative/{PRODUCT}/{}/win64", a.version);
    ensure(
        b.len() == a.size
            && sha(b)?
                .iter()
                .map(|x| format!("{x:02x}"))
                .collect::<String>()
                == a.digest
            && b.starts_with(b"MZ")
            && b.windows(marker.len()).any(|s| s == marker.as_bytes()),
        "Неверная версия или контрольная сумма EXE",
    )
}
pub fn download(a: &Asset) -> Res<Vec<u8>> {
    let bytes = request("github.com", &a.path, a.size, 3)?;
    verify(a, &bytes)?;
    Ok(bytes)
}
pub fn apply(a: &Asset, bytes: &[u8]) -> Res<()> {
    use std::{io::Write, os::windows::fs::OpenOptionsExt};
    verify(a, bytes)?;
    let mut guid = unsafe { zeroed() };
    ensure(unsafe { CoCreateGuid(&mut guid) } == 0, "GUID")?;
    let id = format!("{:032x}", unsafe {
        std::mem::transmute::<GUID, u128>(guid)
    });
    let exe = system::exe();
    let tmp = format!("{exe}.new-{id}");
    let backup = format!("{exe}.prev-{id}");
    let ready = event(&id, "ready", true)?;
    let go = event(&id, "go", true)?;
    let io = |e: std::io::Error| e.to_string();
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(io)?;
    let res = (|| {
        file.write_all(bytes).map_err(io)?;
        file.sync_all().map_err(io)?;
        drop(file);
        verify(a, &fs::read(&tmp).map_err(io)?)?;
        ensure(
            unsafe {
                ReplaceFileW(
                    wide(&exe).as_ptr(),
                    wide(&tmp).as_ptr(),
                    wide(&backup).as_ptr(),
                    0,
                    null(),
                    null(),
                )
            } != 0,
            "Не удалось заменить программу",
        )?;
        let start = (|| {
            let _guard = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&exe)
                .map_err(io)?;
            verify(a, &fs::read(&exe).map_err(io)?)?;
            let mut child = Command::new(&exe)
                .args(["--tray", "--handoff", &id])
                .spawn()
                .map_err(io)?;
            for _ in 0..150 {
                if child.try_wait().map_err(io)?.is_some() {
                    break;
                }
                if unsafe { WaitForSingleObject(ready.0, 100) } == 0
                    && unsafe { SetEvent(go.0) } != 0
                {
                    return Ok(());
                }
            }
            Err("Новая версия не запустилась".to_string())
        })();
        if start.is_err() {
            fs::rename(&exe, &tmp).map_err(io)?;
            if let Err(e) = fs::rename(&backup, &exe) {
                let _ = fs::rename(&tmp, &exe);
                return Err(e.to_string());
            }
        }
        start
    })();
    let _ = fs::remove_file(tmp);
    res
}
#[test]
fn releases() {
    assert_eq!(version("1.2.3-beta"), None);
    assert!(version("2.10.0") > version("2.9.9"));
    assert!(parse(b"{}").is_err());
    assert!(
        parse(br#"{"draft":false,"prerelease":false,"tag_name":"v1.5.0"}"#)
            .unwrap()
            .is_none()
    );
    assert_eq!(sha(b"abc").unwrap()[0], 186)
}
#[test]
fn validate_binary() {
    let mut b = format!("MZ{MARK}").into_bytes();
    let a = Asset {
        path: String::new(),
        version: VERSION.into(),
        size: b.len(),
        digest: sha(&b)
            .unwrap()
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect(),
    };
    assert!(verify(&a, &b).is_ok());
    b[0] = 0;
    assert!(verify(&a, &b).is_err());
}
#[test]
fn native_only() {
    let mut release =
        serde_json::json!({"tag_name":"v3.0.0","draft":false,"prerelease":false,"assets":[]});
    for suffix in ["", "-x64"] {
        let name = format!("{PRODUCT}{suffix}.exe");
        release["assets"].as_array_mut().unwrap().push(serde_json::json!({
            "name":name, "state":"uploaded","size":4096,
            "browser_download_url":format!("https://github.com/AVG33/{PRODUCT}/releases/download/v3.0.0/{name}"),
            "digest":format!("sha256:{}","a".repeat(64))
        }));
        let result = parse(release.to_string().as_bytes());
        if suffix.is_empty() {
            assert!(result.is_err())
        } else {
            assert!(result.unwrap().unwrap().path.ends_with("-x64.exe"))
        }
    }
    release["prerelease"] = true.into();
    assert!(parse(release.to_string().as_bytes()).is_err());
}
