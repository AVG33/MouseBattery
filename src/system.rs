use super::*;
use windows_sys::Win32::System::Com::*;
pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const WINDOWS: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub fn key() -> String {
    format!(r"Software\{PRODUCT}")
}
pub fn get(path: &str, name: &str, default: u32) -> u32 {
    unsafe {
        let mut n = 0u32;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut n as *mut u32).cast(),
            &mut 4,
        ) == 0
        {
            n
        } else {
            default
        }
    }
}
pub fn value(name: &str, default: u32) -> u32 {
    get(&key(), name, default)
}
pub fn read(path: &str, name: &str) -> String {
    unsafe {
        let mut b = [0u16; 2048];
        if RegGetValueW(
            HKEY_CURRENT_USER,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            null_mut(),
            b.as_mut_ptr().cast(),
            &mut 4096,
        ) == 0
        {
            string(&b)
        } else {
            String::new()
        }
    }
}
pub fn write(path: &str, name: &str, v: &str) -> bool {
    unsafe {
        let b = wide(v);
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            b.as_ptr().cast(),
            (b.len() * 2) as _,
        ) == 0
    }
}
pub fn number(path: &str, name: &str, v: u32) -> bool {
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            REG_DWORD,
            (&v as *const u32).cast(),
            4,
        ) == 0
    }
}
pub fn store(n: &str, v: u32) -> bool {
    number(&key(), n, v)
}
pub fn dark(theme: u32) -> bool {
    theme == 2 || theme == 0 && get(WINDOWS, "AppsUseLightTheme", 1) == 0
}
pub fn light() -> bool {
    get(WINDOWS, "SystemUsesLightTheme", 0) != 0
}
pub fn exe() -> String {
    env::current_exe().unwrap().to_string_lossy().to_string()
}
pub fn startup(enable: bool, min: bool) -> bool {
    if enable {
        write(
            RUN,
            PRODUCT,
            &format!("\"{}\" --{}", exe(), if min { "tray" } else { "show" }),
        )
    } else {
        unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                wide(RUN).as_ptr(),
                wide(PRODUCT).as_ptr(),
            ) == 0
        }
    }
}
pub fn fill(buf: &mut [u16], s: &str) {
    let n = buf.len() - 1;
    for (a, b) in buf[..n].iter_mut().zip(s.encode_utf16()) {
        *a = b
    }
}
pub fn tray(h: HWND, pin: bool, icon: HICON, tip: &str, info: &str, remove: bool) -> bool {
    unsafe {
        let mut d: NOTIFYICONDATAW = zeroed();
        d.cbSize = size_of::<NOTIFYICONDATAW>() as _;
        d.hWnd = h;
        d.uID = 1;
        d.uCallbackMessage = WM_APP + 257;
        d.uFlags = NIF_TIP | NIF_MESSAGE | NIF_ICON;
        d.hIcon = icon;
        if !pin && build() < 22621 {
            d.uID = 2;
            d.uFlags |= NIF_GUID;
            let hash =
                update::sha(format!("{PRODUCT} overflow {}", exe().to_uppercase()).as_bytes())
                    .unwrap_or_default();
            d.guidItem = std::ptr::read_unaligned(hash.as_ptr().cast())
        }
        fill(&mut d.szTip, tip);
        if !info.is_empty() {
            fill(&mut d.szInfo, info);
            fill(&mut d.szInfoTitle, TITLE);
            d.uFlags |= NIF_INFO;
            d.dwInfoFlags = NIIF_INFO;
        }
        if remove {
            return Shell_NotifyIconW(NIM_DELETE, &d) != 0;
        }
        Shell_NotifyIconW(NIM_MODIFY, &d) != 0 || Shell_NotifyIconW(NIM_ADD, &d) != 0
    }
}
fn build() -> u32 {
    static B: OnceLock<u32> = OnceLock::new();
    *B.get_or_init(|| unsafe {
        let mut b = [0u16; 32];
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").as_ptr(),
            wide("CurrentBuildNumber").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            b.as_mut_ptr().cast(),
            &mut 64,
        );
        string(&b).parse().unwrap_or_default()
    })
}
fn modern(pin: bool) -> bool {
    unsafe {
        let base = r"Control Panel\NotifyIconSettings";
        let mut root = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(base).as_ptr(),
            0,
            KEY_READ,
            &mut root,
        ) != 0
        {
            return false;
        }
        let mut ok = false;
        for i in 0..10000 {
            let mut b = [0; 512];
            if RegEnumKeyExW(
                root,
                i,
                b.as_mut_ptr(),
                &mut 512,
                null(),
                null_mut(),
                null_mut(),
                null_mut(),
            ) != 0
            {
                break;
            }
            let k = format!("{base}\\{}", string(&b));
            let mut p = read(&k, "ExecutablePath");
            if p.starts_with('{') {
                if let Some((id, suffix)) = p.split_once('}') {
                    let mut guid = zeroed();
                    let mut path = null_mut();
                    if CLSIDFromString(wide(&format!("{id}}}")).as_ptr(), &mut guid) == 0
                        && SHGetKnownFolderPath(&guid, 0, null_mut(), &mut path) == 0
                    {
                        let mut n = 0;
                        while *path.add(n) != 0 {
                            n += 1
                        }
                        let folder = string(std::slice::from_raw_parts(path, n));
                        CoTaskMemFree(path.cast());
                        p = format!("{folder}{suffix}");
                    }
                }
            }
            if p.trim_matches('"')
                .trim_start_matches(r"\\?\")
                .to_lowercase()
                == exe().to_lowercase()
            {
                ok |= get(&k, "IsPromoted", 2) == pin as u32 || number(&k, "IsPromoted", pin as u32)
            }
        }
        RegCloseKey(root);
        ok
    }
}
#[repr(C)]
struct Observer {
    v: *const VTable,
    shell: *mut *const Tray,
    window: HWND,
    pref: u32,
    ok: bool,
    refs: std::sync::atomic::AtomicU32,
}
#[repr(C)]
struct VTable {
    query: unsafe extern "system" fn(*mut Observer, *const GUID, *mut *mut Observer) -> i32,
    add: unsafe extern "system" fn(*mut Observer) -> u32,
    release: unsafe extern "system" fn(*mut Observer) -> u32,
    notify: unsafe extern "system" fn(*mut Observer, u32, *mut Item) -> i32,
}
#[repr(C)]
struct Item {
    app: *mut u16,
    tip: *mut u16,
    icon: HICON,
    hwnd: HWND,
    pref: u32,
    id: u32,
}
type Obj = *mut *const Tray;
#[repr(C)]
struct Tray {
    query: usize,
    add: usize,
    release: unsafe extern "system" fn(Obj) -> u32,
    register: unsafe extern "system" fn(Obj, *mut Observer, *mut u32) -> i32,
    unregister: unsafe extern "system" fn(Obj, u32) -> i32,
    set: unsafe extern "system" fn(Obj, *mut Item) -> i32,
}
unsafe extern "system" fn query(p: *mut Observer, id: *const GUID, out: *mut *mut Observer) -> i32 {
    let iid = std::ptr::read_unaligned(id.cast::<u128>());
    if [
        0xD782CCBAAFB043F194DBFDA3779EACCB,
        0x0000000000000000c000000000000046,
    ]
    .iter()
    .any(|&v| std::mem::transmute::<GUID, u128>(GUID::from_u128(v)) == iid)
    {
        *out = p;
        add(p);
        0
    } else {
        *out = null_mut();
        0x80004002u32 as i32
    }
}
unsafe extern "system" fn add(p: *mut Observer) -> u32 {
    (*p).refs.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
}
unsafe extern "system" fn release(p: *mut Observer) -> u32 {
    let n = (*p).refs.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) - 1;
    if n == 0 {
        drop(Box::from_raw(p))
    }
    n
}
unsafe extern "system" fn notify(p: *mut Observer, _: u32, i: *mut Item) -> i32 {
    if !i.is_null() && (*i).hwnd == (*p).window {
        let old = (*i).pref;
        let t = (*p).shell;
        if old == (*p).pref {
            (*p).ok = true
        } else if !t.is_null() {
            (*p).shell = null_mut();
            (*i).pref = (*p).pref;
            (*p).ok = ((**t).set)(t, i) >= 0;
            (*i).pref = old
        }
    }
    0
}
static VT: VTable = VTable {
    query,
    add,
    release,
    notify,
};
pub fn pin(h: HWND, on: bool) -> bool {
    unsafe {
        if build() >= 22000 {
            let done = modern(on);
            if done || build() >= 22621 {
                return done;
            }
        }
        let mut t: Obj = null_mut();
        if CoCreateInstance(
            &GUID::from_u128(0x25DEAD041EAC49119E3AAD0A4AB560FD),
            null_mut(),
            CLSCTX_ALL,
            &GUID::from_u128(0xD133CE13353748BA93A7AFCD5D2053B4),
            (&mut t as *mut Obj).cast(),
        ) < 0
        {
            return false;
        }
        let p = Box::into_raw(Box::new(Observer {
            v: &VT,
            shell: t,
            window: h,
            pref: if on { 2 } else { 0 },
            ok: false,
            refs: 1.into(),
        }));
        let mut cookie = 0;
        if ((**t).register)(t, p, &mut cookie) >= 0 {
            (*p).shell = null_mut();
            ((**t).unregister)(t, cookie);
        }
        let ok = (*p).ok;
        release(p);
        ((**t).release)(t);
        ok
    }
}
pub fn question(h: HWND, s: &str) -> bool {
    unsafe {
        MessageBoxW(
            h,
            wide(s).as_ptr(),
            wide(TITLE).as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
        ) == IDYES
    }
}
pub fn info(h: HWND, s: &str) {
    unsafe {
        MessageBoxW(
            h,
            wide(s).as_ptr(),
            wide(TITLE).as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
