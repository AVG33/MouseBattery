use super::*;
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Data {
    pub local: bool,
    pub native_macro: bool,
    pub steel: bool,
    pub corsair: bool,
    pub pulsar: u16,
    pub send_dpi: bool,
    pub high: bool,
    pub path: String,
    pub page: Vec<u8>,
    pub desc: Vec<u8>,
    pub mask: u8,
    pub values: Vec<u16>,
    pub step: u16,
    pub macro_ok: bool,
    pub index: usize,
}
impl Data {
    pub fn rates(&self) -> Vec<u8> {
        if self.high {
            return vec![8, 4, 2, 1, 32, 64, 128];
        }
        [8, 4, 2, 1]
            .into_iter()
            .filter(|n| self.mask & (1 << (n - 1)) != 0)
            .collect()
    }

    pub fn dpi_valid(&self, v: u16) -> bool {
        if !self.page.is_empty() {
            return (400..=12000).contains(&v) && v % 100 == 0;
        }
        if self.step == 0 {
            return self.values.contains(&v);
        }
        let min = *self.values.iter().min().unwrap_or(&0);
        let max = *self.values.iter().max().unwrap_or(&0);
        (min..=max).contains(&v) && (v - min) % self.step == 0
    }
}
struct Device(Hid, u8);
fn open(p: &str) -> Option<Hid> {
    if !["vid_046d&", "vid&0002046d", "vid&0001046d"]
        .iter()
        .any(|id| p.contains(id))
    {
        return None;
    }
    let h = Hid::open(p, 0xc0000000, true)?;
    let c = &h.cap;
    (c.InputReportByteLength == 20
        && c.OutputReportByteLength == 20
        && matches!((c.UsagePage, c.Usage), (0xff00, 2) | (0xff43, 0x202)))
    .then_some(h)
}
impl Device {
    fn ask(&self, f: u8, op: u8, data: &[u8]) -> Res<Vec<u8>> {
        ensure(data.len() <= 16, "Размер сообщения")?;
        let mut b = [0; 20];
        b[..4].copy_from_slice(&[17, self.1, f, op << 4 | 13]);
        b[4..4 + data.len()].copy_from_slice(data);
        ensure(self.0.io(&mut b, true, 200) == Some(20), "Запрос отклонён")?;
        let timeout = if op >= 5 { 1200 } else { 200 };
        let t = Instant::now();
        while t.elapsed().as_millis() < timeout as u128 {
            let mut a = [0; 20];
            if self.0.io(&mut a, false, timeout) != Some(20) {
                break;
            }
            if a[..4] == b[..4] {
                return Ok(a[4..].to_vec());
            }
            if a[..2] == b[..2] && a[2] == 255 && a[3..5] == b[2..4] {
                break;
            }
        }
        Err("Logitech не отвечает. Закройте G HUB и разбудите мышь.".into())
    }
    fn feature(&self, id: u16) -> Option<u8> {
        self.ask(0, 0, &id.to_be_bytes())
            .ok()
            .map(|b| b[0])
            .filter(|i| *i != 0)
    }
    fn name(&self) -> Option<String> {
        let f = self.feature(5)?;
        if !matches!(self.ask(f, 2, &[]).ok()?[0], 3 | 5) {
            return None;
        }
        let n = self.ask(f, 0, &[]).ok()?[0] as usize;
        if !(1..=64).contains(&n) {
            return None;
        }
        let mut b = vec![];
        for i in (0..n).step_by(16) {
            b.extend(self.ask(f, 1, &[i as u8]).ok()?)
        }
        Some(
            String::from_utf8_lossy(&b[..n])
                .trim_matches([' ', '\0'])
                .to_string(),
        )
    }
    fn page(&self, f: u8, n: u8, check: bool) -> Res<Vec<u8>> {
        let mut b = vec![];
        for i in 0..16 {
            b.extend(self.ask(f, 5, &[0, n, 0, i * 16])?)
        }
        ensure(
            !check || crc(&b) == u16::from_be_bytes([b[254], b[255]]),
            "Проверьте профиль в памяти мыши через G HUB.",
        )?;
        Ok(b)
    }
    fn write(&self, f: u8, n: u8, b: &[u8]) -> Res<()> {
        ensure(n > 0 && b.len() == 256, "Недопустимый сектор")?;
        self.ask(f, 6, &[0, n, 0, 0, 1, 0])?;
        for part in b.chunks(16) {
            self.ask(f, 7, part)?;
        }
        self.ask(f, 8, &[])?;
        ensure(self.page(f, n, true)? == b, "Запись не подтверждена")
    }
    fn onboard(&self, f: u8, mask: u8) -> Res<Profile> {
        let desc = self.ask(f, 0, &[])?;
        let count = desc[3] as usize;
        ensure(
            desc[0] == 1
                && matches!(desc[1], 1 | 2 | 3 | 5)
                && desc[7..9] == [1, 0]
                && (1..=16).contains(&count)
                && (3..=16).contains(&desc[5])
                && desc[6] > desc[3]
                && self.ask(f, 2, &[])?[0] == 1,
            "Включите встроенную память Logitech в G HUB.",
        )?;
        let a = self.ask(f, 4, &[])?;
        let n = a[1];
        ensure(a[0] == 0 && n > 0 && n <= desc[3], "Недоступный профиль")?;
        let dir = self.page(f, 0, true)?;
        ensure(
            (0..count).all(|i| dir[4 * i..4 * i + 2] == [0, i as u8 + 1])
                && dir[n as usize * 4 - 2] == 1
                && dir[4 * count..4 * count + 2] == [255, 255],
            "Нестандартный каталог",
        )?;
        let i = self.ask(f, 11, &[])?[0] as usize;
        let page = self.page(f, n, true)?;
        ensure(
            i < 5 && matches!(page[0], 1 | 2 | 4 | 8),
            "Режим сенсора недоступен",
        )?;
        let dpi = u16::from_le_bytes([page[3 + 2 * i], page[4 + 2 * i]]);
        ensure((100..=30000).contains(&dpi), "Неизвестный DPI")?;
        let mut macro_ok = false;
        if desc[2] == 1 {
            for j in desc[3] + 1..desc[6] {
                let Ok(b) = self.page(f, j, false) else { break };
                if b.iter().all(|v| *v == 255) {
                    macro_ok = true;
                    break;
                }
            }
        }
        Ok(Profile {
            n,
            active: n,
            rate: page[0],
            dpi: vec![[dpi; 2]],
            keys: page[32..]
                .chunks_exact(4)
                .take(desc[5].min(6) as usize)
                .map(|k| k.to_vec())
                .collect(),
            g: Some(Data {
                page,
                desc,
                index: i,
                mask,
                macro_ok,
                ..Data::default()
            }),
            ..Profile::default()
        })
    }
    fn read(&self, _name: &str) -> Res<Profile> {
        let rate = self.feature(0x8060);
        let mask = rate
            .and_then(|f| self.ask(f, 0, &[]).ok())
            .map_or(0, |v| v[0]);
        // A mouse identified by HID++ can expose profiles under a localized
        // name. Check its actual memory descriptor, directory and CRC instead.
        if let Some(f) = self.feature(0x8100) {
            if let Ok(p) = self.onboard(f, mask) {
                return Ok(p);
            }
        }
        let mut d = Data {
            mask,
            ..Data::default()
        };
        let mut p = Profile::default();
        if let Some(f) = self.feature(0x2201) {
            if self.ask(f, 0, &[]).is_ok_and(|v| v[0] == 1) {
                if let (Ok(list), Ok(v)) = (self.ask(f, 1, &[]), self.ask(f, 2, &[])) {
                    if list[0] == 0 && v[0] == 0 {
                        for b in list[1..].chunks_exact(2) {
                            let n = u16::from_be_bytes([b[0], b[1]]);
                            if n == 0 {
                                break;
                            }
                            if n > 0xe000 {
                                d.step = n - 0xe000
                            } else {
                                d.values.push(n)
                            }
                        }
                        let x = u16::from_be_bytes([v[1], v[2]]);
                        if (100..=30000).contains(&x) && d.dpi_valid(x) {
                            p.dpi.push([x; 2])
                        }
                    }
                }
            }
        }
        if let Some(ms) = rate.and_then(|f| self.ask(f, 1, &[]).ok()).map(|b| b[0]) {
            if matches!(ms, 1 | 2 | 4 | 8) && mask & (1 << (ms - 1)) != 0 {
                p.rate = ms
            }
        }
        ensure(
            !p.dpi.is_empty() || p.rate != 0,
            "Нет доступных команд. Проверьте встроенную память в G HUB.",
        )?;
        p.g = Some(d);
        Ok(p)
    }
}
fn crc(data: &[u8]) -> u16 {
    let mut x = 65535u16;
    for &b in &data[..254] {
        x ^= (b as u16) << 8;
        for _ in 0..8 {
            x = (x << 1) ^ if x & 32768 != 0 { 0x1021 } else { 0 }
        }
    }
    x
}
fn seal(b: &mut [u8]) {
    let c = crc(b);
    b[254..].copy_from_slice(&c.to_be_bytes())
}
pub fn identify(r: &mut Reading) {
    for path in &r.paths.clone() {
        let Some(h) = open(path) else { continue };
        let radio = r.link != "Bluetooth"
            && (path.contains("pid_c5") || r.name.to_lowercase().contains("receiver"));
        let mut dev = Device(h, 0);
        for &slot in if radio {
            &[1, 2, 3, 4, 5, 6][..]
        } else {
            &[255, 1][..]
        } {
            dev.1 = slot;
            let Some(name) = dev.name() else { continue };
            r.name = name;
            if radio {
                r.link = "2,4 ГГц".into()
            }
            if let Some(data) = dev
                .feature(0x1004)
                .map(|f| (f, 1))
                .or_else(|| dev.feature(0x1000).map(|f| (f, 0)))
                .and_then(|(f, o)| dev.ask(f, o, &[]).ok())
            {
                match data[2] {
                    3 => r.level(100, Some(false), "Logitech HID++"),
                    5 | 6 => {
                        r.status = "Ошибка батареи".into();
                        r.pct = None
                    }
                    0..=4 if data[0] > 0 => r.level(data[0], Some(data[2] != 0), "Logitech HID++"),
                    _ => (),
                }
            }
            if [0x8100, 0x2201, 0x8060]
                .iter()
                .any(|&id| dev.feature(id).is_some())
            {
                r.logi = Some((path.clone(), slot))
            }
            if r.source.is_empty() {
                r.source = "Logitech HID++".into()
            }
            return;
        }
    }
}
fn connect(r: &Reading) -> Res<Device> {
    let (path, slot) = r
        .logi
        .as_ref()
        .ok_or("Управление через драйвер недоступно. Используйте «Ввод и Windows».")?;
    let d = Device(open(path).ok_or("Проверьте подключение")?, *slot);
    ensure(d.name().as_ref() == Some(&r.name), "Мышь сменилась")?;
    Ok(d)
}
pub fn read(r: &Reading) -> Res<Profile> {
    connect(r)?.read(&r.name)
}
pub fn macro_data(steps: &[(u8, u32)]) -> Res<Vec<u8>> {
    pack(steps)?;
    ensure((1..=84).contains(&steps.len()), "Нужно от 1 до 84 событий")?;
    let mut data = vec![255; 256];
    for (i, &(op, v)) in steps.iter().enumerate() {
        ensure(
            v > 0 && v <= 65535 && matches!(op, 2 | 3 | 32..=35),
            "Для Logitech доступны клавиши и паузы",
        )?;
        data[3 * i..3 * i + 3].copy_from_slice(&[
            if op == 2 {
                67
            } else if op == 3 {
                68
            } else {
                64
            },
            (v >> 8) as u8,
            v as u8,
        ])
    }
    seal(&mut data);
    Ok(data)
}
pub fn save(r: &Reading, old: &Profile, p: &Profile, mac: &[u8]) -> Res<Profile> {
    let h = connect(r)?;
    ensure(
        h.read(&r.name)? == *old,
        "Настройки изменились. Перечитайте профиль.",
    )?;
    let d = old.g.as_ref().ok_or("Нет профиля")?;
    if p.rate != old.rate {
        ensure(
            matches!(p.rate, 1 | 2 | 4 | 8) && d.mask & (1 << (p.rate - 1)) != 0,
            "Частота недоступна",
        )?
    }
    if p.dpi != old.dpi {
        ensure(d.dpi_valid(p.dpi[0][0]), "Недопустимый DPI")?
    }
    if d.page.is_empty() {
        if p.dpi != old.dpi {
            let [a, b] = p.dpi[0][0].to_be_bytes();
            h.ask(h.feature(0x2201).ok_or("Нет команды DPI")?, 3, &[0, a, b])?;
        }
        if p.rate != old.rate {
            h.ask(
                h.feature(0x8060).ok_or("Нет команды частоты")?,
                2,
                &[p.rate],
            )?;
        }
        let new = h.read(&r.name)?;
        ensure(
            new.dpi == p.dpi && new.rate == p.rate,
            "Не подтверждено мышью",
        )?;
        return Ok(new);
    }
    let f = h.feature(0x8100).ok_or("Нет памяти")?;
    let mut data = d.page.clone();
    ensure(
        p.keys.len() == old.keys.len() && p.keys.iter().any(|k| k == &[128, 1, 0, 1]),
        "Нужен левый щелчок",
    )?;
    data[0] = p.rate;
    data[3 + d.index * 2..5 + d.index * 2].copy_from_slice(&p.dpi[0][0].to_le_bytes());
    let mut new_slot = 0;
    if p.keys.iter().any(Vec::is_empty) {
        ensure(
            d.macro_ok && mac.len() == 256,
            "Запишите и сохраните макрос",
        )?;
        for i in d.desc[3] + 1..d.desc[6] {
            if h.page(f, i, false)?.iter().all(|b| *b == 255) {
                new_slot = i;
                break;
            }
        }
        ensure(new_slot > 0, "Нет свободной памяти")?
    }
    for (i, k) in p.keys.iter().enumerate() {
        let v = [0, new_slot, 0, 0];
        let b = if k.is_empty() { &v[..] } else { &k[..] };
        ensure(b.len() == 4, "Неверное назначение")?;
        data[32 + i * 4..36 + i * 4].copy_from_slice(b)
    }
    seal(&mut data);
    let folder = std::path::PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Нет папки")?)
        .join("MouseBattery/Backups");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    fs::write(
        folder.join(format!(
            "G-{}-{}.bin",
            old.n,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        )),
        &d.page,
    )
    .map_err(|e| e.to_string())?;
    if new_slot > 0 {
        ensure(
            h.page(f, new_slot, false)?.iter().all(|x| *x == 255),
            "Сектор занят",
        )?;
        h.write(f, new_slot, mac)?;
    }
    ensure(
        h.page(f, old.n, true)? == d.page
            && h.ask(f, 4, &[])?[1] == old.n
            && h.ask(f, 2, &[])?[0] == 1,
        "Профиль изменился",
    )?;
    h.write(f, old.n, &data)?;
    h.read(&r.name)
}
#[test]
fn g_macro() {
    let v = macro_data(&[(2, 4), (32, 300), (3, 4)]).unwrap();
    assert_eq!(&v[..10], &[67, 0, 4, 64, 1, 44, 68, 0, 4, 255]);
    assert_eq!(crc(&v), u16::from_be_bytes([v[254], v[255]]))
}
