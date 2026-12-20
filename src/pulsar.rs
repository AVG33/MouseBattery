use super::*;
// Fusion Sonix, unnumbered 64-byte feature reports on MI_03.
// Reference: packerlschupfer/pulsar-mouse-linux, drivers/x2a.py and xlite_v4_wireless.py.
fn packet(header: [u8; 3], n: u8, data: &[u8]) -> [u8; 65] {
    let mut b = [0; 65];
    b[2..5].copy_from_slice(&header);
    b[7] = n;
    b[8..8 + data.len()].copy_from_slice(data);
    let sum: u16 = b[1..63].iter().map(|&x| x as u16).sum();
    b[63..].copy_from_slice(&sum.to_le_bytes());
    b
}
fn pid(path: &str) -> Option<u16> {
    let (_, tail) = path.split_once("vid_3710&pid_")?;
    let (s, rest) = tail.split_once('&')?;
    if !rest.starts_with("mi_03") || s.len() != 4 {
        return None;
    }
    let v = u16::from_str_radix(s, 16).ok()?;
    matches!(
        v,
        0x1401..=0x1404 | 0x3401 | 0x3409 | 0x3410 | 0x5402 | 0x5403
    )
    .then_some(v)
}
struct Device(Hid, u16);
fn open(path: &str) -> Option<Device> {
    let id = pid(path)?;
    let h = Hid::open(path, 0xc0000000, false)?;
    (h.cap.FeatureReportByteLength == 65 && h.cap.UsagePage >= 0xff00).then_some(Device(h, id))
}
const RATES: [u8; 7] = [8, 4, 2, 1, 32, 64, 128];
fn encode(p: &Profile, d: &logi::Data) -> Res<Vec<u8>> {
    ensure(
        (1..=6).contains(&p.dpi.len()) && p.stage < p.dpi.len(),
        "Неверный уровень DPI",
    )?;
    let mut data = vec![p.stage as u8 + 1, p.dpi.len() as u8];
    for (i, &[x, y]) in p.dpi.iter().enumerate() {
        ensure(x == y && d.dpi_valid(x), "Проверьте диапазон и шаг DPI")?;
        data.push(i as u8 + 1);
        data.extend(x.to_le_bytes());
        data.extend(y.to_le_bytes())
    }
    Ok(data)
}
impl Device {
    fn ask(&self, header: [u8; 3], n: u8, data: &[u8]) -> Res<[u8; 65]> {
        ensure(
            self.0.set(&packet(header, n, data)),
            "Pulsar отклонила команду",
        )?;
        for _ in 0..15 {
            wait(25);
            let mut a = [0; 65];
            if self.0.get(&mut a) && a[1] == 1 && a[2..4] == header[..2] && (n == 0 || a[7] == n) {
                if header[1] < 128 {
                    wait(100)
                }
                return Ok(a);
            }
        }
        Err("Нет ответа Pulsar. Закройте Fusion и разбудите мышь.".into())
    }
    fn read(&self, path: &str) -> Res<Profile> {
        let id = if self.1 >= 0x5402 {
            let b = self.ask([1, 0x84, 4], 0, &[])?;
            ensure(b[7..9] == [0x10, 0x37], "Неизвестный приёмник")?;
            u16::from_le_bytes([b[9], b[10]])
        } else {
            self.1
        };
        let (step, max, profiles) = match id {
            0x1401 => (50, 26000, 5),
            0x1402..=0x1404 => (100, 26000, 5),
            0x3401 | 0x3409 | 0x3410 => (10, 30000, 6),
            _ => return Err("Неизвестная модель Pulsar".into()),
        };
        let n = self.ask([2, 0x86, 1], 0, &[])?[7];
        ensure((1..=profiles).contains(&n), "Проверьте профиль Pulsar")?;
        let value = self.ask([1, 0x89, 2], 0, &[])?[8];
        let high = self.1 == 0x5403;
        ensure(
            value.is_power_of_two() && value <= if high { 64 } else { 8 },
            "Неизвестная частота Pulsar",
        )?;
        let b = self.ask([5, 0x84, 0x15], n, &[])?;
        ensure(
            (1..=6).contains(&b[9]) && (1..=b[9]).contains(&b[8]),
            "Неизвестный профиль DPI",
        )?;
        let d = logi::Data {
            path: path.into(),
            pulsar: id,
            mask: 0x8b,
            high,
            values: vec![100, max],
            step,
            ..Default::default()
        };
        let mut p = Profile {
            n,
            active: n,
            rate: RATES[value.trailing_zeros() as usize],
            stage: b[8] as usize - 1,
            ..Default::default()
        };
        for i in 0..b[9] as usize {
            let j = 11 + i * 5;
            p.dpi.push([
                u16::from_le_bytes([b[j], b[j + 1]]),
                u16::from_le_bytes([b[j + 2], b[j + 3]]),
            ])
        }
        encode(&p, &d)?;
        p.g = Some(d);
        Ok(p)
    }
}
pub fn battery(r: &mut Reading) {
    for path in &r.paths {
        if !matches!(pid(path), Some(0x3409 | 0x3410 | 0x5402 | 0x5403)) {
            continue;
        }
        let Some(h) = open(path) else { continue };
        if h.1 >= 0x5402 {
            r.link = "2,4 ГГц".into()
        }
        let Ok(b) = h.ask([8, 0x81, 1], 0, &[]) else {
            continue;
        };
        if b[7] <= 100 {
            let charge = h.ask([8, 0x83, 1], 0, &[]).ok().map(|a| a[7] == 1);
            r.level(b[7], charge, "Pulsar Fusion");
            return;
        }
    }
}
pub fn read(r: &Reading) -> Option<Profile> {
    r.paths.iter().find_map(|s| open(s)?.read(s).ok())
}
pub fn save(r: &Reading, old: &Profile, p: &Profile) -> Res<()> {
    let d = old.g.as_ref().ok_or("Нет профиля")?;
    let h = r
        .paths
        .iter()
        .find(|x| **x == d.path)
        .and_then(|x| open(x))
        .ok_or("Подключите Pulsar")?;
    let mut expected = old.clone();
    expected.keys.clear();
    let base = expected.g.as_mut().unwrap();
    base.local = false;
    base.macro_ok = false;
    ensure(
        h.read(&d.path)? == expected,
        "Профиль Pulsar изменился. Перечитайте.",
    )?;
    let data = encode(p, d)?;
    ensure(d.rates().contains(&p.rate), "Недоступная частота")?;
    if old.dpi != p.dpi || old.stage != p.stage {
        h.ask([5, 4, 0x21], old.n, &data)?;
    }
    if old.rate != p.rate {
        let shift = RATES.iter().position(|v| *v == p.rate).ok_or("Частота")?;
        h.ask([1, 9, 2], 0, &[1 << shift])?;
    }
    let after = h.read(&d.path)?;
    ensure(
        after.dpi == p.dpi && after.rate == p.rate && after.stage == p.stage && after.n == old.n,
        "Pulsar не подтвердила параметры",
    )
}
#[test]
fn fusion() {
    assert_eq!(pid("vid_3710&pid_5406&mi_03"), None);
    let b = packet([1, 0x89, 2], 0, &[]);
    assert_eq!(b[63..], [140, 0]);
    let d = logi::Data {
        values: vec![100, 26000],
        step: 100,
        ..Default::default()
    };
    let p = Profile {
        dpi: vec![[800; 2]],
        ..Default::default()
    };
    assert_eq!(encode(&p, &d).unwrap(), [1, 1, 1, 32, 3, 32, 3]);
    assert!(encode(
        &Profile {
            dpi: vec![[800, 900]],
            ..Default::default()
        },
        &d
    )
    .is_err())
}
