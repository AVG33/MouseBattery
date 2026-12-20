use super::*;
// SteelSeries USB command layout and sensor calibration data:
// https://github.com/flozz/rivalcfg/tree/master/rivalcfg/devices
const CORE: &[u8] = &[
    4, 6, 8, 11, 13, 15, 18, 20, 22, 25, 27, 29, 32, 34, 36, 39, 41, 43, 46, 48, 50, 52, 55, 57,
    59, 62, 64, 66, 69, 71, 73, 76, 78, 80, 83, 85, 87, 90, 92, 94, 97, 99, 101, 104, 106, 108,
    111, 113, 115, 118, 120, 122, 125, 127, 129, 132, 134, 136, 139, 141, 143, 146, 148, 150, 153,
    155, 157, 160, 162, 164, 167, 169, 171, 173, 176, 178, 180, 183, 185, 188, 190, 192, 195, 197,
];
const AIR: &[u8] = &[
    0, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 22, 23, 24, 25, 26, 27, 29, 30,
    31, 32, 33, 35, 37, 38, 39, 40, 41, 42, 44, 45, 46, 47, 48, 50, 51, 52, 53, 54, 56, 57, 58, 59,
    60, 62, 63, 64, 65, 66, 68, 69, 70, 71, 72, 74, 75, 76, 77, 78, 80, 81, 82, 83, 84, 86, 87, 88,
    89, 90, 92, 93, 94, 95, 96, 98, 99, 100, 101, 102, 104, 105, 106, 107, 108, 110, 111, 112, 113,
    114, 116, 117, 118, 119, 120, 122, 123, 124, 125, 126, 128, 129, 130, 131, 132, 134, 135, 136,
    137, 138, 140, 141, 142, 143, 144, 146, 147, 148, 149, 150, 152, 153, 154, 155, 156, 158, 159,
    160, 161, 162, 164, 165, 166, 167, 168, 170, 171, 172, 173, 174, 176, 177, 178, 179, 180, 181,
    182, 183, 184, 185, 186, 187, 188, 189, 191, 192, 194, 195, 196, 197, 198, 199, 201, 202, 203,
    204, 205, 207, 208, 209, 210, 211, 213, 214,
];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Rival,
    RivalRadio,
    AeroxCore,
    Aerox5,
    Air,
    AirRadio,
}
use Kind::*;
fn model(path: &str) -> Option<Kind> {
    let (_, s) = path.split_once("vid_1038&pid_")?;
    let (pid, mi) = s.split_once('&')?;
    if !mi.starts_with("mi_03") {
        return None;
    }
    Some(match pid {
        "1824" | "184c" => Rival,
        "1830" => RivalRadio,
        "1836" => AeroxCore,
        "1850" => Aerox5,
        "183a" | "187a" | "1854" | "185e" | "1862" | "185a" | "1876" | "1842" | "184a" => Air,
        "1838" | "1878" | "1852" | "185c" | "1860" | "1858" | "1874" | "1840" | "1848" => AirRadio,
        _ => return None,
    })
}
fn open(path: &str) -> Option<(Kind, Hid)> {
    let kind = model(path)?;
    let h = Hid::open(path, 0xc0000000, true)?;
    (h.cap.UsagePage >= 0xff00
        && (16..=513).contains(&h.cap.OutputReportByteLength)
        && (kind != AirRadio || h.cap.InputReportByteLength == 65))
        .then_some((kind, h))
}
impl Kind {
    fn core(self) -> bool {
        matches!(self, Rival | AeroxCore)
    }
    fn commands(self, p: &Profile, dpi: bool, rate: bool) -> Res<Vec<Vec<u8>>> {
        let mut out = vec![];
        let flag = if self == AirRadio { 64 } else { 0 };
        if dpi {
            ensure(
                (1..=5).contains(&p.dpi.len()) && p.stage < p.dpi.len(),
                "Нужно от 1 до 5 уровней DPI",
            )?;
            let mut b = match self {
                Rival => vec![11, 0],
                RivalRadio => vec![32],
                _ => vec![45 | flag],
            };
            b.extend([
                p.dpi.len() as u8,
                p.stage as u8 + u8::from(self.core() || self == RivalRadio),
            ]);
            let (table, min) = if self.core() { (CORE, 200) } else { (AIR, 100) };
            for &[x, y] in &p.dpi {
                ensure(x == y && x >= min && x % 100 == 0, "Шаг DPI равен 100")?;
                b.push(
                    *table
                        .get(((x - min) / 100) as usize)
                        .ok_or("DPI вне диапазона")?,
                );
                if self == RivalRadio {
                    b.push(0)
                }
            }
            out.push(b);
        }
        if rate {
            ensure(matches!(p.rate, 1 | 2 | 4 | 8), "Выберите частоту")?;
            let v = p.rate.trailing_zeros() as u8 + u8::from(self.core() || self == Aerox5);
            out.push(match self {
                Rival => vec![4, 0, v],
                RivalRadio => vec![23, v],
                _ => vec![43 | flag, v],
            })
        }
        if !out.is_empty() {
            out.push(if matches!(self, Rival | RivalRadio) {
                vec![9]
            } else {
                vec![17 | flag, 0]
            })
        }
        Ok(out)
    }
}
pub fn draft(r: &Reading) -> Option<Profile> {
    r.paths.iter().find_map(|path| {
        let (kind, _) = open(path)?;
        Some(Profile {
            dpi: vec![[800; 2]],
            g: Some(logi::Data {
                path: path.clone(),
                steel: true,
                step: 100,
                values: if kind.core() {
                    vec![200, 8500]
                } else {
                    vec![100, 18000]
                },
                mask: 0x8b,
                ..Default::default()
            }),
            ..Default::default()
        })
    })
}
pub fn changed(a: &Profile, b: &Profile) -> bool {
    a.dpi != b.dpi || a.stage != b.stage || b.g.as_ref().is_some_and(|d| d.send_dpi)
}
pub fn save(r: &Reading, old: &Profile, p: &Profile) -> Res<()> {
    let path = &old.g.as_ref().ok_or("Нет профиля")?.path;
    let (kind, h) = r
        .paths
        .iter()
        .find(|x| *x == path)
        .and_then(|x| open(x))
        .ok_or("Подключите SteelSeries")?;
    let commands = kind.commands(p, changed(old, p), p.rate != old.rate)?;
    for cmd in commands {
        let mut buf = vec![0; h.cap.OutputReportByteLength as usize];
        buf[1..=cmd.len()].copy_from_slice(&cmd);
        ensure(
            h.io(&mut buf, true, 500) == Some(buf.len()),
            "Ошибка отправки SteelSeries. Проверьте настройки в GG.",
        )?;
        wait(50);
        if kind == AirRadio {
            let mut reply = [0; 65];
            ensure(
                h.io(&mut reply, false, 500) == Some(65),
                "Нет ответа приёмника. Проверьте настройки в GG.",
            )?;
        }
    }
    Ok(())
}
#[test]
fn packets() {
    let p = Profile {
        rate: 2,
        dpi: vec![[800; 2], [1600; 2]],
        ..Default::default()
    };
    assert_eq!(
        Rival.commands(&p, true, true).unwrap(),
        [vec![11, 0, 2, 1, 18, 36], vec![4, 0, 2], vec![9]]
    );
    assert_eq!(
        RivalRadio.commands(&p, true, false).unwrap()[0],
        [32, 2, 1, 9, 0, 18, 0]
    );
    assert_eq!(
        AirRadio.commands(&p, true, true).unwrap(),
        [vec![109, 2, 0, 9, 18], vec![107, 1], vec![81, 0]]
    );
    assert!(Air
        .commands(
            &Profile {
                dpi: vec![[18100; 2]],
                ..Default::default()
            },
            true,
            false
        )
        .is_err());
    assert_eq!(model("vid_1038&pid_1838&mi_02#"), None);
    assert!(Rival.commands(&p, false, false).unwrap().is_empty())
}
