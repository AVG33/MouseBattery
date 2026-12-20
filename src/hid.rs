use super::*;
use std::collections::BTreeMap;
use windows_sys::Win32::{
    Devices::{
        Bluetooth::*, DeviceAndDriverInstallation::*, HumanInterfaceDevice::*, Properties::*,
    },
    Storage::FileSystem::*,
};
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub name: String,
    pub link: String,
    pub key: String,
    pub status: String,
    pub pct: Option<u8>,
    pub charge: bool,
    pub paths: Vec<String>,
    pub source: String,
    pub maya: String,
    pub logi: Option<(String, u8)>,
}
impl Reading {
    pub fn missing() -> Self {
        Self {
            name: if MOUSE { "Mouse Battery" } else { "DualSense" }.into(),
            status: if MOUSE {
                "Мышь не подключена"
            } else {
                "Не подключён"
            }
            .into(),
            ..Self::default()
        }
    }
    pub fn level(&mut self, l: u8, c: Option<bool>, src: &str) {
        if l > 100 {
            return;
        }
        self.pct = Some(l);
        self.charge = c == Some(true);
        self.source = src.into();
        self.status = if self.charge {
            "Заряжается"
        } else if l == 100 && MOUSE {
            "Полностью заряжена"
        } else if c.is_none() {
            "Статус зарядки неизвестен"
        } else {
            "Не заряжается"
        }
        .into()
    }
    pub fn summary(&self) -> String {
        format!(
            "{}  {}{}{}",
            self.name.chars().take(22).collect::<String>(),
            self.pct.map(|x| format!("{x}%  ")).unwrap_or_default(),
            self.status,
            if self.link.is_empty() {
                String::new()
            } else {
                format!(" · {}", self.link)
            }
        )
    }
}
pub struct Hid {
    pub h: Handle,
    pub cap: HIDP_CAPS,
    d: PHIDP_PREPARSED_DATA,
}
impl Drop for Hid {
    fn drop(&mut self) {
        unsafe {
            HidD_FreePreparsedData(self.d);
        }
    }
}
impl Hid {
    pub fn open(path: &str, access: u32, async_io: bool) -> Option<Self> {
        unsafe {
            let raw = CreateFileW(
                wide(path).as_ptr(),
                access,
                3,
                null(),
                3,
                if async_io { 0x40000000 } else { 0 },
                null_mut(),
            );
            if raw == INVALID_HANDLE_VALUE {
                return None;
            }
            let h = Handle(raw);
            let mut d = zeroed();
            if HidD_GetPreparsedData(raw, &mut d) == 0 {
                return None;
            }
            let mut device = Self {
                h,
                d,
                cap: zeroed(),
            };
            (HidP_GetCaps(d, &mut device.cap) == 0x110000).then_some(device)
        }
    }
    pub fn get(&self, b: &mut [u8]) -> bool {
        unsafe { HidD_GetFeature(self.h.0, b.as_mut_ptr().cast(), b.len() as _) != 0 }
    }
    pub fn set(&self, b: &[u8]) -> bool {
        unsafe { HidD_SetFeature(self.h.0, b.as_ptr().cast(), b.len() as _) != 0 }
    }
    pub fn io(&self, b: &mut [u8], send: bool, ms: u32) -> Option<usize> {
        unsafe {
            let h = self.h.0;
            let event = Handle(CreateEventW(null(), 1, 0, null()));
            if event.0.is_null() {
                return None;
            }
            let mut ov: OVERLAPPED = zeroed();
            ov.hEvent = event.0;
            let ok = if send {
                WriteFile(h, b.as_ptr(), b.len() as _, null_mut(), &mut ov)
            } else {
                ReadFile(h, b.as_mut_ptr(), b.len() as _, null_mut(), &mut ov)
            };
            if ok == 0 {
                if GetLastError() != 997 {
                    return None;
                }
                if WaitForSingleObject(event.0, ms) != 0 {
                    CancelIoEx(h, &ov);
                }
            }
            let mut n = 0;
            (GetOverlappedResult(h, &ov, &mut n, 1) != 0).then_some(n as usize)
        }
    }
    fn standard(&self) -> Option<u8> {
        unsafe {
            let c = &self.cap;
            if c.UsagePage == 1 && c.Usage == 6 {
                return None;
            }
            for (t, mut n, len) in [
                (2, c.NumberFeatureValueCaps, c.FeatureReportByteLength),
                (0, c.NumberInputValueCaps, c.InputReportByteLength),
            ] {
                if n == 0 || n > 512 || len < 2 {
                    continue;
                }
                let mut vals: Vec<HIDP_VALUE_CAPS> = vec![zeroed(); n as usize];
                if HidP_GetValueCaps(t, vals.as_mut_ptr(), &mut n, self.d) != 0x110000 {
                    continue;
                }
                for v in vals.iter().take(n as usize) {
                    let u = v.Anonymous.NotRange.Usage;
                    if !matches!((v.UsagePage, u), (6, 32) | (133, 100))
                        || v.LogicalMin != 0
                        || !(1..=65535).contains(&v.LogicalMax)
                    {
                        continue;
                    }
                    let mut b = vec![0; len as usize];
                    b[0] = v.ReportID;
                    if if t == 2 {
                        self.get(&mut b)
                    } else {
                        HidD_GetInputReport(self.h.0, b.as_mut_ptr().cast(), len as _) != 0
                    } {
                        let mut value = 0;
                        let hi = v.LogicalMax as u32;
                        if HidP_GetUsageValue(
                            t,
                            v.UsagePage,
                            v.LinkCollection,
                            u,
                            &mut value,
                            self.d,
                            b.as_ptr(),
                            len as _,
                        ) == 0x110000
                            && value <= hi
                        {
                            return Some(((100 * value + hi / 2) / hi) as u8);
                        }
                    }
                }
            }
            None
        }
    }
    pub fn vendor(&self) -> bool {
        self.cap.Usage == 0 && self.cap.UsagePage == 65535 && self.cap.FeatureReportByteLength == 65
    }
}
fn list(class: Option<GUID>, filter: &str) -> Vec<String> {
    unsafe {
        let f = wide(filter);
        let fp = if filter.is_empty() {
            null()
        } else {
            f.as_ptr()
        };
        let flags = if fp.is_null() { 256 } else { 768 };
        for _ in 0..3 {
            let mut n = 0;
            let code = if let Some(g) = &class {
                CM_Get_Device_Interface_List_SizeW(&mut n, g, null(), 0)
            } else {
                CM_Get_Device_ID_List_SizeW(&mut n, fp, flags)
            };
            if code != 0 || n > 8000000 {
                break;
            }
            let mut b = vec![0; n as usize];
            let code = if let Some(g) = &class {
                CM_Get_Device_Interface_ListW(g, null(), b.as_mut_ptr(), n, 0)
            } else {
                CM_Get_Device_ID_ListW(fp, b.as_mut_ptr(), n, flags)
            };
            if code == 0 {
                return b
                    .split(|x| *x == 0)
                    .filter(|x| !x.is_empty())
                    .map(string)
                    .collect();
            }
        }
        vec![]
    }
}
fn property(node: u32, key: u128, pid: u32) -> Vec<u8> {
    unsafe {
        let mut b = vec![0; 1024];
        let mut len = 1024;
        if CM_Get_DevNode_PropertyW(
            node,
            &DEVPROPKEY {
                fmtid: GUID::from_u128(key),
                pid,
            },
            &mut 0,
            b.as_mut_ptr(),
            &mut len,
            0,
        ) != 0
        {
            return vec![];
        }
        b.truncate(len as usize);
        b
    }
}
fn group(id: &str) -> Option<(String, u32)> {
    unsafe {
        let mut node = 0;
        let s = if id.starts_with(r"\\?\") {
            id[4..].split("#{").next()?.replace('#', "\\")
        } else {
            id.into()
        };
        if CM_Locate_DevNodeW(&mut node, wide(&s).as_ptr(), 0) != 0 {
            return None;
        }
        let g = property(node, 0x8c7ed2063f8a4827b3abae9e1faefc6c, 2);
        if g.len() != 16 {
            return None;
        }
        let id = format!(
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{}",
            u32::from_le_bytes(g[..4].try_into().ok()?),
            u16::from_le_bytes([g[4], g[5]]),
            u16::from_le_bytes([g[6], g[7]]),
            g[8],
            g[9],
            g[10..]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        if id.starts_with("00000000-0000-0000-") {
            return None;
        }
        Some((id, node))
    }
}
fn decode_pad(b: &[u8], bt: bool) -> Option<Reading> {
    if b.len() < if bt { 78 } else { 64 } || b[0] != if bt { 49 } else { 1 } {
        return None;
    }
    let raw = b[53 + bt as usize];
    let mut r = Reading::missing();
    r.link = if bt { "Bluetooth" } else { "USB" }.into();
    let level = raw & 15;
    match raw >> 4 {
        0 | 1 if level <= 10 => r.level((level * 10 + 5).min(100), Some(raw >> 4 == 1), "HID"),
        2 => {
            r.pct = Some(100);
            r.status = "Полностью заряжен".into()
        }
        10 | 11 => r.status = "Зарядка приостановлена".into(),
        15 => r.status = "Ошибка зарядки".into(),
        _ => r.status = "Нет данных о заряде".into(),
    }
    Some(r)
}
fn pad(paths: Vec<String>) -> Reading {
    let mut r = Reading::missing();
    for p in paths {
        let p = p.to_lowercase();
        if !["vid_054c", "vid&0002054c", "vid&0001054c"]
            .iter()
            .any(|x| p.contains(x))
            || !["pid_0ce6", "pid&0ce6", "pid_0df2", "pid&0df2"]
                .iter()
                .any(|x| p.contains(x))
        {
            continue;
        }
        let Some(h) = Hid::open(&p, 0x80000000, true) else {
            r.status = "Устройство занято".into();
            continue;
        };
        let c = &h.cap;
        if c.UsagePage != 1
            || !matches!(c.Usage, 4 | 5)
            || !matches!(c.InputReportByteLength, 64 | 78)
        {
            continue;
        }
        let bt = c.InputReportByteLength == 78;
        let mut b = vec![0; c.InputReportByteLength as usize];
        let start = Instant::now();
        let mut requested = false;
        while start.elapsed().as_millis() < 650 {
            let Some(n) = h.io(&mut b, false, 650) else {
                break;
            };
            if let Some(result) = decode_pad(&b[..n], bt) {
                return result;
            }
            if bt && b[0] == 1 && !requested {
                requested = true;
                let mut f = vec![0; 41.max(c.FeatureReportByteLength as usize)];
                f[0] = 5;
                if !h.get(&mut f) && f.len() > 41 {
                    f[0] = 5;
                    h.get(&mut f[..41]);
                }
            }
        }
        r.status = "Нет ответа от геймпада".into();
    }
    r
}
fn ble(key: &str) -> Option<u8> {
    unsafe {
        for path in list(
            Some(GUID::from_u128(0x0000180f00001000800000805f9b34fb)),
            "",
        ) {
            if !group(&path).is_some_and(|(k, _)| k == key) {
                continue;
            }
            let raw = CreateFileW(
                wide(&path).as_ptr(),
                0x80000000,
                3,
                null(),
                3,
                0,
                null_mut(),
            );
            if raw == INVALID_HANDLE_VALUE {
                continue;
            }
            let h = Handle(raw);
            let mut chars: [BTH_LE_GATT_CHARACTERISTIC; 32] = zeroed();
            let mut n = 0;
            if BluetoothGATTGetCharacteristics(h.0, null(), 32, chars.as_mut_ptr(), &mut n, 0) != 0
            {
                continue;
            }
            for ch in chars.iter().take(n as usize) {
                let bytes =
                    std::slice::from_raw_parts(ch as *const _ as *const u8, size_of_val(ch));
                if bytes.len() < 30 || bytes[29] == 0 || bytes[8..10] != [25, 42] {
                    continue;
                }
                if bytes[4] == 0
                    && bytes[8..24] != [25, 42, 0, 0, 0, 0, 16, 0, 128, 0, 0, 128, 95, 155, 52, 251]
                {
                    continue;
                }
                let mut b = [0u32; 4];
                let mut len = 0;
                if BluetoothGATTGetCharacteristicValue(
                    h.0,
                    ch,
                    16,
                    b.as_mut_ptr().cast(),
                    &mut len,
                    0,
                ) == 0
                    && len >= 5
                    && b[0] == 1
                    && b[1] <= 100
                {
                    return Some(b[1] as u8);
                }
            }
        }
        None
    }
}
// Aurora 1.0.26, non-Compx models. USB, standard receiver, high-rate receiver.
const AURORA: &[(&str, &str, [&str; 3])] = &[
    ("373e", "Maya X", ["001c", "001d", "001e"]),
    ("37b0", "Tachi", ["0005", "000b", "000c"]),
    ("37b0", "Inca", ["0009", "000f", "0010"]),
    ("37b0", "Maya", ["0011", "0013", "0015"]),
    ("37b0", "Paro", ["0007", "000d", "000e"]),
    ("37b0", "Thorn", ["0017", "0019", "001b"]),
    ("37b0", "Thorn V2", ["0021", "0003", "0023"]),
    ("37b0", "Tachi Lite", ["001c", "", "001e"]),
    ("37b0", "Maya X V2", ["001f", "", "0016"]),
    ("37b0", "Atlantis OG Champion", ["0025", "", "0027"]),
    ("37b0", "Atlantis Mini", ["0028", "002b", "002a"]),
    ("37b0", "Maya M (54H20)", ["002c", "", "002e"]),
    ("37b0", "Thorn V2 (54H20)", ["0030", "", "0032"]),
];
pub fn aurora(path: &str) -> Option<(&'static str, usize)> {
    let (prefix, tail) = path.split_once("&pid_")?;
    let (pid, _) = tail.split_once('&')?;
    if pid.len() != 4 || (prefix.ends_with("vid_373e") && !path.contains("&mi_02")) {
        return None;
    }
    AURORA.iter().find_map(|(vid, name, pids)| {
        if !prefix.ends_with(&format!("vid_{vid}")) {
            return None;
        }
        pids.iter()
            .position(|&id| id == pid)
            .map(|mode| (*name, mode))
    })
}
pub fn original_maya(path: &str) -> bool {
    matches!(aurora(path), Some(("Maya X", _)))
}
pub fn rates(path: &str) -> Vec<u8> {
    match aurora(path) {
        Some((name, 0)) if name.contains("54H20") => vec![8, 4, 2, 1, 32, 64, 128],
        Some((_, 0)) => vec![8, 4, 2, 1],
        Some((_, 1)) => vec![2, 1],
        Some((_, 2)) => vec![2, 1, 32, 64, 128],
        _ => vec![],
    }
}
#[test]
fn aurora_ids() {
    let mut seen = std::collections::HashSet::new();
    for (vid, name, pids) in AURORA {
        for (mode, pid) in pids.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            let path = format!("hid#vid_{vid}&pid_{pid}&mi_02#test");
            assert!(seen.insert(path.clone()));
            assert_eq!(aurora(&path), Some((*name, mode)));
            assert_eq!(
                rates(&path).contains(&128),
                mode == 2 || mode == 0 && name.contains("54H20")
            );
        }
    }
    for path in [
        "vid_3554&pid_f50f&mi_02",
        "vid_37b0&pid_00ff&mi_02",
        "vid_373e&pid_001d&mi_01",
        "vid_37b0&pid_001d&mi_02",
    ] {
        assert!(aurora(path).is_none())
    }
}
fn supported(p: &str) -> bool {
    let Some((vid, pid)) = p.split_once("&pid_") else {
        return false;
    };
    let Some(pid) = pid.get(..4) else {
        return false;
    };
    let ids = if vid.ends_with("vid_373e") {
        "001c 001d 001e 0016 000a 0009 0039 0038 0067 0066"
    } else if vid.ends_with("vid_37b0") {
        "001f 0005 000b 000c 001c 001e 0009 000f 0010 0011 0013 0015 0007 000d 000e 0017 0019 001b 0021 0003 0023 0030 0032 0040 0025 0027 0028 002b 002a 003e 003f 002c 0052 003a 003b 0044 003c 0050 0042 0056 0046 0054"
    } else if vid.ends_with("vid_36a7") {
        "a880"
    } else if vid.ends_with("vid_33e4") {
        "3854"
    } else {
        ""
    };
    ids.split_whitespace().any(|x| x == pid)
}
fn query83(p: &str, r: &mut Reading) -> bool {
    if (!supported(p) && aurora(p).is_none())
        || p.contains("vid_373e&pid_001") && !p.contains("&mi_02")
    {
        return false;
    }
    let Some(h) = Hid::open(p, 0xc0000000, false) else {
        return false;
    };
    if !h.vendor() {
        return false;
    }
    let mut cmd = [0; 65];
    cmd[3] = 2;
    cmd[4] = 2;
    cmd[6] = 131;
    if !h.set(&cmd) {
        return false;
    }
    if let Some((name, mode)) = aurora(p) {
        r.maya = p.into();
        r.name = format!("LAMZU {name}");
        r.link = if mode == 0 { "USB" } else { "2,4 ГГц" }.into();
    } else if p.contains("pid_a880")
        || p.contains("pid_3854")
        || ["receiver", "dongle", "2.4g"]
            .iter()
            .any(|s| r.name.to_lowercase().contains(s))
    {
        r.link = "2,4 ГГц".into()
    }
    r.source = "HID · 0x83".into();
    r.status = "Нет ответа от мыши".into();
    for _ in 0..2 {
        wait(125);
        let mut b = [0; 65];
        if h.get(&mut b)
            && b[1] == 161
            && b[3] == 2
            && b[6] == 131
            && b[7] <= 1
            && (1..=100).contains(&b[8])
        {
            r.level(b[8], Some(b[7] == 1), "HID · 0x83");
            break;
        }
    }
    true
}
pub static BUS: Mutex<()> = Mutex::new(());
pub fn poll() -> Vec<Reading> {
    let _guard = BUS.lock().unwrap();
    let mut guid = unsafe { zeroed() };
    unsafe { HidD_GetHidGuid(&mut guid) }
    let paths = list(Some(guid), "");
    if !MOUSE {
        return vec![pad(paths)];
    }
    let mut groups = BTreeMap::new();
    for id in list(None, "{4D36E96F-E325-11CE-BFC1-08002BE10318}") {
        if let Some((key, _)) = group(&id) {
            let entry = groups.entry(key.clone()).or_insert((
                Reading {
                    key,
                    name: "Мышь".into(),
                    link: "USB".into(),
                    status: "Заряд недоступен".into(),
                    ..Reading::default()
                },
                false,
                false,
            ));
            entry.2 |= id.to_uppercase().contains("&MI_01&COL")
        }
    }
    for id in list(None, "") {
        let up = id.to_uppercase();
        let bt = up.starts_with("BTH");
        let usb = up.starts_with("USB\\");
        if !bt && !usb && !up.starts_with("HID\\") {
            continue;
        }
        let Some((k, node)) = group(&id) else {
            continue;
        };
        let Some((r, connected, _)) = groups.get_mut(&k) else {
            continue;
        };
        if bt {
            r.link = "Bluetooth".into();
            let mut status = 0;
            *connected |= unsafe {
                CM_Get_DevNode_Status(&mut status, &mut 0, node, 0) == 0 && status & 0x2000008 == 8
            }
        }
        if bt && up.contains("\\DEV_") || usb && r.link == "USB" {
            let b = if bt {
                property(node, 0xa45c254edf1c4efd802067d146a850e0, 14)
            } else {
                property(node, 0x540b947e8b4045bca8a26a0b894cbda2, 4)
            };
            let name = string(
                &b.chunks_exact(2)
                    .map(|p| u16::from_le_bytes([p[0], p[1]]))
                    .collect::<Vec<_>>(),
            );
            if !name.is_empty() {
                r.name = name
            }
        }
        if let [l] = property(node, 0x104ea3196ee24701bd478ddbf425bbe5, 2)[..] {
            r.level(l, None, "Windows")
        }
    }
    for path in paths {
        if let Some((k, _)) = group(&path) {
            if let Some((r, _, _)) = groups.get_mut(&k) {
                r.paths.push(path.to_lowercase())
            }
        }
    }
    let mut out = vec![];
    for (mut r, connected, kb) in groups.into_values() {
        if r.link == "Bluetooth" && !connected {
            continue;
        }
        let paths = r.paths.clone();
        for p in &paths {
            if query83(p, &mut r) {
                break;
            }
        }
        if r.source.is_empty() && r.link == "Bluetooth" {
            if let Some(l) = ble(&r.key) {
                r.level(l, None, "Bluetooth LE")
            }
        }
        if r.maya.is_empty() {
            super::logi::identify(&mut r);
            super::pulsar::battery(&mut r)
        }
        if r.source.is_empty() {
            for p in &paths {
                if let Some(l) = Hid::open(p, 0, false).and_then(|h| h.standard()) {
                    r.level(l, None, "HID");
                    break;
                }
            }
        }
        if !r.source.is_empty()
            || paths.iter().any(|p| {
                ["1532", "1038", "046d", "1b1c", "3710"]
                    .iter()
                    .any(|v| p.contains(&format!("vid_{v}&")))
            })
            || !paths.is_empty() && !(kb && paths.iter().any(|p| p.contains("&mi_00")))
        {
            out.push(r)
        }
    }
    out.sort_by_key(|r| (r.pct.is_none(), r.name.clone()));
    out
}
#[test]
fn pad_test() {
    for bt in [true, false] {
        for raw in 0..=255u8 {
            let mut b = vec![0; if bt { 78 } else { 64 }];
            b[0] = if bt { 49 } else { 1 };
            b[53 + bt as usize] = raw;
            let r = decode_pad(&b, bt).unwrap();
            assert_eq!(
                r.pct,
                match raw {
                    0..=10 | 16..=26 => Some(((raw & 15) * 10 + 5).min(100)),
                    32..=47 => Some(100),
                    _ => None,
                }
            );
            assert!(decode_pad(&b[..40], bt).is_none());
        }
    }
}
