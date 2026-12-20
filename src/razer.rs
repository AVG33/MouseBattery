use super::*;
// Razer USB feature report, including Windows' leading zero report ID.
// Command reference: openrazer/driver/{razermouse_driver,razerchromacommon}.c
#[derive(Clone, Copy, Debug, PartialEq)]
struct Model {
    tx: u8,
    high: bool,
    max: u16,
}
fn model(path: &str) -> Option<Model> {
    let (_, rest) = path.split_once("vid_1532&pid_")?;
    let (id, _) = rest.split_once('&')?;
    let (tx, high, max) = match id {
        "006e" | "0071" | "0098" => (255, false, 6400),
        "0078" | "0083" => (255, false, 16000),
        "007a" | "007b" => (255, false, 20000),
        "008a" => (255, false, 8500),
        "005c" | "0064" => (63, false, 16000),
        "008c" => (63, false, 8500),
        "007c" | "007d" | "0084" => (63, false, 20000),
        "0085" | "0086" | "0088" => (31, false, 20000),
        "0099" => (31, false, 26000),
        "009c" => (31, false, 14000),
        "00a5" | "00a6" | "00aa" | "00ab" | "00b6" | "00b7" | "00b8" | "00c0" => (31, false, 30000),
        "00c4" | "00c5" => (31, false, 26000),
        "00b2" | "00c1" => (31, true, 30000),
        _ => return None,
    };
    Some(Model { tx, high, max })
}
fn checksum(b: &[u8; 91]) -> u8 {
    b[3..89].iter().fold(0, |x, b| x ^ b)
}
fn packet(tx: u8, class: u8, cmd: u8, args: &[u8]) -> [u8; 91] {
    let mut b = [0; 91];
    b[2] = tx;
    b[6..9].copy_from_slice(&[args.len() as u8, class, cmd]);
    b[9..9 + args.len()].copy_from_slice(args);
    b[89] = checksum(&b);
    b
}
fn valid(a: &[u8; 91], q: &[u8; 91]) -> bool {
    a[0] == 0
        && a[1] == 2
        && a[2] == q[2]
        && a[3..6] == [0; 3]
        && a[6] <= 80
        && a[7..9] == q[7..9]
        && a[89] == checksum(a)
}
struct Device(Hid, Model, String);
impl Device {
    fn ask(&self, class: u8, cmd: u8, args: &[u8]) -> Res<[u8; 91]> {
        let q = packet(self.1.tx, class, cmd, args);
        ensure(self.0.set(&q), "Razer отклонила команду")?;
        for _ in 0..4 {
            wait(35);
            let mut a = [0; 91];
            if self.0.get(&mut a) && valid(&a, &q) {
                return Ok(a);
            }
        }
        Err("Нет подтверждения Razer. Закройте Synapse и перечитайте настройки.".into())
    }
    fn read(&self) -> Option<Profile> {
        let mut d = logi::Data {
            path: self.2.clone(),
            step: 100,
            values: vec![100, self.1.max],
            ..Default::default()
        };
        let mut p = Profile::default();
        if let Ok(a) = self.ask(4, 0x85, &[0; 7]) {
            let x = u16::from_be_bytes([a[10], a[11]]);
            let y = u16::from_be_bytes([a[12], a[13]]);
            if a[6] >= 5 && (100..=self.1.max).contains(&x) && x == y {
                p.dpi.push([x, y])
            }
        }
        if self.1.high {
            if let Ok(a) = self.ask(0, 0xc0, &[0]) {
                if let Some(rate) = decode(a[10]) {
                    p.rate = rate;
                    d.high = true;
                    d.mask = 0x8b;
                }
            }
        } else if let Ok(a) = self.ask(0, 0x85, &[0]) {
            if a[6] >= 1 && matches!(a[9], 1 | 2 | 8) {
                p.rate = a[9];
                d.mask = 0x83
            }
        }
        if p.rate == 0 && p.dpi.is_empty() {
            return None;
        }
        p.g = Some(d);
        Some(p)
    }
}
fn decode(code: u8) -> Option<u8> {
    Some(match code {
        1 => 128,
        2 => 64,
        4 => 32,
        8 => 1,
        16 => 2,
        32 => 4,
        64 => 8,
        _ => return None,
    })
}
fn open(path: &str) -> Option<Device> {
    let m = model(path)?;
    let h = Hid::open(path, 0xc0000000, false)?;
    (h.cap.FeatureReportByteLength == 91 && h.cap.UsagePage >= 0xff00)
        .then(|| Device(h, m, path.into()))
}
pub fn read(r: &Reading) -> Option<Profile> {
    r.paths.iter().find_map(|s| open(s)?.read())
}
pub fn save(r: &Reading, old: &Profile, p: &Profile) -> Res<()> {
    let d = old.g.as_ref().ok_or("Нет профиля")?;
    let h = r
        .paths
        .iter()
        .find(|s| **s == d.path)
        .and_then(|s| open(s))
        .ok_or("Подключите Razer")?;
    let before = h.read().ok_or("Нет ответа Razer")?;
    ensure(
        before.rate == old.rate && before.dpi == old.dpi,
        "Параметры изменились. Перечитайте профиль.",
    )?;
    if p.rate != old.rate {
        ensure(d.rates().contains(&p.rate), "Недоступная частота")?
    }
    if p.dpi != old.dpi {
        let x = p.dpi.first().ok_or("Нет DPI")?[0];
        ensure(
            !old.dpi.is_empty() && d.dpi_valid(x),
            "Проверьте диапазон и шаг DPI",
        )?;
        let [a, b] = x.to_be_bytes();
        h.ask(4, 5, &[1, a, b, a, b, 0, 0])?;
    }
    if p.rate != old.rate {
        if d.high {
            let code = (0..=64)
                .find(|c| decode(*c) == Some(p.rate))
                .ok_or("Неверная частота")?;
            for storage in [0, 1] {
                h.ask(0, 0x40, &[storage, code])?;
            }
        } else {
            h.ask(0, 5, &[p.rate])?;
        }
    }
    let after = h.read().ok_or("Перечитайте параметры Razer")?;
    ensure(
        after.dpi == p.dpi && after.rate == p.rate,
        "Razer не подтвердила параметры. Перечитайте профиль.",
    )
}
#[test]
fn reports() {
    let q = packet(31, 4, 5, &[1, 3, 32, 3, 32, 0, 0]);
    assert_eq!(&q[6..16], &[7, 4, 5, 1, 3, 32, 3, 32, 0, 0]);
    assert_eq!(q[89], 7);
    let mut a = q;
    a[1] = 2;
    assert!(valid(&a, &q));
    a[10] ^= 1;
    assert!(!valid(&a, &q));
    assert!(model("vid_1532&pid_00c1&mi_02").unwrap().high);
    assert!(model("vid_1532&pid_ffff&mi_02").is_none());
    assert_eq!(decode(4), Some(32));
    assert_eq!(decode(0), None)
}
