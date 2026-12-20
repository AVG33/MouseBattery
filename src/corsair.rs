use super::*;
// Corsair NXP. See ckb-next/src/daemon/{dpi,firmware,device_mouse}.c.
// Only change the current hardware stage. Preserve its RGB and all other stages.
fn model(path: &str) -> Option<(u16, u16)> {
    let (_, s) = path.split_once("vid_1b1c&pid_")?;
    let (raw, _) = s.split_once('&')?;
    if raw.len() != 4 {
        return None;
    }
    let pid = u16::from_str_radix(raw, 16).ok()?;
    let max = match pid {
        0x1b3c => 6000,                    // Harpoon
        0x1b75 | 0x1b70 | 0x1b2e => 12000, // Harpoon Pro, M55, M65 Pro
        0x1b5a | 0x1b5c | 0x1b5d | 0x1b8b | 0x1b74 | 0x1bac => 18000,
        0x1b3e | 0x1b34 => 16000,
        _ => return None,
    };
    Some((pid, max))
}
struct Nxp(Hid, u16, u16);
fn open(path: &str) -> Option<Nxp> {
    let (id, max) = model(path)?;
    let h = Hid::open(path, 0xc0000000, true)?;
    (h.cap.InputReportByteLength == 65
        && h.cap.OutputReportByteLength == 65
        && h.cap.UsagePage >= 0xff00)
        .then_some(Nxp(h, id, max))
}
fn stage_packet(d: &logi::Data, x: u16) -> Res<Vec<u8>> {
    ensure(
        d.index < 6 && d.desc.len() == 3 && d.dpi_valid(x),
        "Проверьте диапазон и шаг DPI Corsair",
    )?;
    let [l, h] = x.to_le_bytes();
    let mut cmd = vec![7, 19, 0xd0 + d.index as u8, 1, 0, l, h, l, h];
    cmd.extend(&d.desc);
    Ok(cmd)
}
impl Nxp {
    fn send(&self, data: &[u8]) -> Res<()> {
        let mut b = [0; 65];
        b[1..=data.len()].copy_from_slice(data);
        ensure(
            self.0.io(&mut b, true, 400) == Some(65),
            "Ошибка передачи Corsair",
        )?;
        wait(15);
        Ok(())
    }
    fn get(&self, header: &[u8]) -> Res<[u8; 64]> {
        self.send(header)?;
        let mut a = [0; 65];
        for _ in 0..4 {
            if self.0.io(&mut a, false, 350) != Some(65) {
                break;
            }
            if a[0] == 0 && a[1..].starts_with(header) {
                return Ok(a[1..].try_into().unwrap());
            }
        }
        Err("Закройте iCUE и перечитайте настройки Corsair.".into())
    }
    fn read(&self, path: &str) -> Res<Profile> {
        let info = self.get(&[14, 1])?;
        ensure(
            info[12..14] == [0x1c, 0x1b]
                && info[14..16] == self.1.to_le_bytes()
                && matches!(info[16], 1 | 2 | 4 | 8),
            "Неизвестный ответ Corsair",
        )?;
        let i = self.get(&[14, 19, 2, 1])?[4];
        ensure(
            i < 6 && self.get(&[14, 19, 5, 1])?[4] & (1 << i) != 0,
            "Недоступный уровень Corsair",
        )?;
        let b = self.get(&[14, 19, 0xd0 + i, 1])?;
        let x = u16::from_le_bytes([b[5], b[6]]);
        ensure(
            b[5..7] == b[7..9] && (100..=self.2).contains(&x),
            "Разные оси Corsair",
        )?;
        Ok(Profile {
            dpi: vec![[x; 2]],
            rate: info[16],
            g: Some(logi::Data {
                corsair: true,
                path: path.into(),
                index: i as usize,
                mask: 0x8b,
                values: vec![100, self.2],
                step: 100,
                desc: b[9..12].to_vec(),
                ..Default::default()
            }),
            ..Default::default()
        })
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
        .ok_or("Подключите Corsair")?;
    let mut expected = old.clone();
    expected.keys.clear();
    let base = expected.g.as_mut().unwrap();
    base.local = false;
    base.macro_ok = false;
    ensure(
        h.read(&d.path)? == expected && d.rates().contains(&p.rate),
        "Параметры Corsair изменились",
    )?;
    if old.dpi != p.dpi {
        let x = p.dpi.first().ok_or("Нет уровня DPI")?[0];
        h.send(&stage_packet(d, x)?)?;
        wait(100);
        expected.dpi = p.dpi.clone();
        ensure(h.read(&d.path)? == expected, "Corsair не подтвердила DPI")?;
    }
    if old.rate != p.rate {
        h.send(&[7, 10, 0, 0, p.rate])?;
        expected.rate = p.rate;
        for _ in 0..8 {
            wait(350);
            if open(&d.path).is_some_and(|new| new.read(&d.path).ok().as_ref() == Some(&expected)) {
                return Ok(());
            }
        }
        return Err(
            "Corsair переподключается. Перечитайте частоту перед повторной записью.".into(),
        );
    }
    Ok(())
}
#[test]
fn corsair_stage() {
    let d = logi::Data {
        index: 2,
        desc: vec![11, 22, 33],
        values: vec![100, 12000],
        step: 100,
        ..Default::default()
    };
    assert_eq!(
        stage_packet(&d, 800).unwrap(),
        [7, 19, 210, 1, 0, 32, 3, 32, 3, 11, 22, 33]
    );
    assert!(stage_packet(&d, 13000).is_err());
    assert_eq!(model("vid_1b1c&pid_1b3c&mi_02"), Some((0x1b3c, 6000)));
    assert!(model("vid_1b1c&pid_1be3&mi_02").is_none())
}
