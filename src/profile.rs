use super::*;
pub const IDS: [u8; 6] = [1, 2, 3, 4, 5, 20];
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Profile {
    pub n: u8,
    pub active: u8,
    pub dpi: Vec<[u16; 2]>,
    pub stage: usize,
    pub colors: [u8; 18],
    pub rate: u8,
    pub sleep: u16,
    pub debounce: u8,
    pub lift: u8,
    pub angle: i8,
    pub separate: bool,
    pub sync: bool,
    pub snap: bool,
    pub fast: bool,
    pub track: bool,
    pub keys: Vec<Vec<u8>>,
    pub g: Option<logi::Data>,
}
pub type Steps = Vec<(u8, u32)>;
pub fn pack(steps: &[(u8, u32)]) -> Res<Vec<u8>> {
    let mut held = std::collections::BTreeSet::new();
    let mut buttons = 0;
    let mut out = vec![];
    for &(op, v) in steps {
        if op >= 32 {
            let n = if v < 256 {
                1
            } else if v < 65536 {
                2
            } else if v < 16777216 {
                3
            } else {
                4
            };
            out.push(31 + n as u8);
            out.extend(&v.to_be_bytes()[4 - n..]);
            continue;
        }
        ensure(v < 256, "Недопустимый код")?;
        match op {
            1 => buttons = v,
            2 | 9 => ensure(held.insert((op, v)), "Клавиша уже нажата")?,
            3 | 10 => ensure(held.remove(&(op - 1, v)), "Нет нажатия")?,
            16 => (),
            _ => return Err("Неизвестный шаг".into()),
        }
        out.extend([op, v as u8])
    }
    ensure(
        held.is_empty() && buttons == 0,
        "Отпустите все кнопки и клавиши",
    )?;
    ensure(out.len() <= 4096, "Макрос слишком длинный")?;
    Ok(out)
}
pub fn unpack(mut b: &[u8]) -> Res<Steps> {
    let mut out = vec![];
    while !b.is_empty() {
        let op = b[0];
        ensure(
            matches!(op, 1 | 2 | 3 | 9 | 10 | 16 | 32..=35),
            "Для этого макроса нужна Aurora",
        )?;
        let n = if op >= 32 { (op - 31) as usize } else { 1 };
        ensure(b.len() > n, "Неполный макрос")?;
        out.push((op, b[1..=n].iter().fold(0u32, |a, &x| a * 256 + x as u32)));
        b = &b[n + 1..]
    }
    Ok(out)
}
impl Profile {
    pub fn hz(&self) -> u16 {
        if self.g.is_some() {
            1000 / self.rate.max(1) as u16
        } else {
            match self.rate {
                1 => 1000,
                2 => 500,
                32 => 2000,
                64 => 4000,
                128 => 8000,
                _ => 0,
            }
        }
    }
    fn validate(&self) -> Res<()> {
        ensure(
            (1..=3).contains(&self.n)
                && (1..=3).contains(&self.active)
                && self.stage < self.dpi.len()
                && self.dpi.len() <= 6
                && self.dpi.iter().flatten().all(|v| (100..=30000).contains(v))
                && self.hz() > 0
                && matches!(self.sleep, 10 | 30 | 60 | 300 | 600 | 1800)
                && matches!(self.lift, 135 | 1 | 2)
                && self.debounce <= 15
                && (-30..=30).contains(&self.angle)
                && (!self.track || self.fast),
            "Параметры Maya X вне диапазона",
        )?;
        ensure(
            self.keys.len() == 6 && self.keys.iter().any(|k| k == &[1, 1]),
            "Оставьте хотя бы один левый щелчок",
        )
    }
}
pub struct Maya(Hid);
fn word(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[i], b[i + 1]])
}
impl Maya {
    pub fn open(r: &Reading) -> Res<Self> {
        let path = &r.maya;
        ensure(
            path.contains("&mi_02")
                && ["001c", "001d", "001e"]
                    .iter()
                    .any(|id| path.contains(&format!("vid_373e&pid_{id}&"))),
            "Мышь не поддерживает профиль Maya X",
        )?;
        let h = Hid::open(path, 0xc0000000, false)
            .filter(|x| x.vendor())
            .ok_or("Мышь не найдена")?;
        let dev = Self(h);
        let b = dev.x(0, 131, 2, &[])?;
        ensure(
            b[7] <= 1 && (1..=100).contains(&b[8]),
            "Разбудите мышь и перечитайте настройки",
        )?;
        Ok(dev)
    }
    fn x(&self, g: u8, op: u8, len: u8, args: &[u8]) -> Res<[u8; 65]> {
        ensure(len <= 58 && args.len() <= len as usize, "Размер команды")?;
        let mut q = [0; 65];
        q[3..7].copy_from_slice(&[2, len, g, op]);
        q[7..7 + args.len()].copy_from_slice(args);
        for _ in 0..if op >= 128 { 3 } else { 1 } {
            ensure(self.0.set(&q), "Мышь отклонила команду")?;
            for i in 0..4 {
                wait(if i == 0 { 55 } else { 45 });
                let mut b = [0; 65];
                if self.0.get(&mut b)
                    && b[3] == 2
                    && b[4] <= 58
                    && b[5] == g
                    && b[6] == op
                    && (b[1] == 161
                        || g == 4
                            && op == 129
                            && b[1] == 162
                            && b[7] == 0
                            && b[8] == q[8]
                            && b[9..13] == [0; 4])
                {
                    return Ok(b);
                }
            }
        }
        Err("Нет ответа Maya X. Разбудите мышь и закройте Aurora.".into())
    }
    fn button(&self, n: u8, id: u8) -> Res<Vec<u8>> {
        let b = self.x(3, 128, 15, &[n, id, 0, 255, 10])?;
        ensure(
            b[7] == n && b[8] == id && b[10] != 255 && b[11] <= 10,
            "Ошибка чтения кнопки",
        )?;
        let mut k = vec![b[10]];
        k.extend(&b[12..12 + b[11] as usize]);
        Ok(k)
    }
    pub fn read(&self, n: u8) -> Res<Profile> {
        let active = self.x(0, 133, 1, &[])?[7];
        let n = if n == 0 { active } else { n };
        ensure((1..=3).contains(&n), "Профиль недоступен")?;
        let param = |g, op, len, extra| -> Res<[u8; 65]> {
            let b = self.x(g, op, len, &[n, extra])?;
            ensure(b[7] == n && b[4] >= 2, "Номер профиля не совпадает")?;
            Ok(b)
        };
        let get = |g, op| -> Res<u8> { Ok(param(g, op, 2, 0)?[8]) };
        let d = param(1, 129, 10, 6)?;
        ensure(
            (1..=6).contains(&d[8]) && d[4] >= 2 + 4 * d[8],
            "Не удалось прочитать DPI",
        )?;
        let dpi = (0..d[8] as usize)
            .map(|i| [word(&d, 9 + 4 * i), word(&d, 11 + 4 * i)])
            .collect();
        let stage = (get(1, 130)? as usize).wrapping_sub(1);
        let colors = param(2, 129, 19, 0)?[8..26].try_into().unwrap();
        let separate = get(1, 141)? == 1;
        let rate = match get(1, 128)? {
            16 => 1,
            x => x,
        };
        let p = Profile {
            active,
            n,
            dpi,
            stage,
            colors,
            separate,
            rate,
            sleep: word(&param(0, 135, 3, 0)?, 8),
            debounce: get(0, 136)?,
            lift: get(1, 136)?,
            snap: get(1, 132)? == 1,
            sync: get(1, 137)? == 1,
            fast: get(1, 139)? == 1,
            track: get(1, 147)? == 1,
            angle: get(1, 148)? as i8,
            keys: IDS
                .iter()
                .map(|&id| self.button(n, id))
                .collect::<Res<_>>()?,
            g: None,
        };
        p.validate()?;
        Ok(p)
    }
    pub fn save(&self, old: &Profile, p: &Profile, activate: bool) -> Res<Profile> {
        p.validate()?;
        let n = p.n;
        ensure(
            n == old.n && self.read(n)? == *old,
            "Настройки изменились. Перечитайте профиль.",
        )?;
        let mut order = [0, 1, 2, 3, 4, 5];
        order.sort_by_key(|&i| p.keys[i] != [1, 1]);
        for i in order {
            let k = &p.keys[i];
            if k == &old.keys[i] {
                continue;
            }
            ensure((1..=11).contains(&k.len()), "Неверное назначение")?;
            if matches!(k[0], 16..=18) {
                ensure(
                    k.len() >= 3 && self.len(k[2])? > 0,
                    "Сначала сохраните макрос",
                )?
            }
            let mut a = vec![n, IDS[i], 0, k[0], (k.len() - 1) as u8];
            a.extend(&k[1..]);
            self.x(3, 0, a.len() as u8, &a)?;
            ensure(self.button(n, IDS[i])? == *k, "Назначение не подтверждено")?
        }
        let set = |g, o, v| self.x(g, o, 2, &[n, v]);
        if p.separate != old.separate {
            set(1, 13, p.separate as u8)?;
        }
        let shrink = p.dpi.len() <= old.stage;
        if shrink {
            set(1, 2, p.stage as u8 + 1)?;
        }
        if p.dpi != old.dpi {
            let mut b = vec![n, p.dpi.len() as u8];
            for value in p.dpi.iter().flatten() {
                b.extend(value.to_be_bytes())
            }
            self.x(1, 1, 26, &b)?;
        }
        if !shrink && p.stage != old.stage {
            set(1, 2, p.stage as u8 + 1)?;
        }
        if p.colors != old.colors {
            let mut b = vec![n];
            b.extend(p.colors);
            self.x(2, 1, 19, &b)?;
        }
        if p.sleep != old.sleep {
            self.x(0, 7, 3, &[n, (p.sleep >> 8) as u8, p.sleep as u8])?;
        }
        for (g, op, v, before) in [
            (0, 8, p.debounce, old.debounce),
            (1, 8, p.lift, old.lift),
            (1, 9, p.sync as u8, old.sync as u8),
            (1, 4, p.snap as u8, old.snap as u8),
            (1, 20, p.angle as u8, old.angle as u8),
            (1, 19, 0, (old.track && !p.track) as u8),
            (1, 11, p.fast as u8, old.fast as u8),
            (1, 19, 1, (!p.track || old.track) as u8),
            (1, 0, p.rate, old.rate),
        ] {
            if v != before {
                set(g, op, v)?;
            }
        }
        let mut expected = p.clone();
        if activate && old.active != n {
            self.x(0, 5, 1, &[n])?;
            wait(300);
            expected.active = n
        }
        let result = self.read(n)?;
        ensure(
            expected == result,
            "Не все изменения подтверждены. Перечитайте профиль.",
        )?;
        Ok(result)
    }
    fn len(&self, slot: u8) -> Res<usize> {
        ensure((1..=30).contains(&slot), "Слот недоступен")?;
        let b = self.x(4, 129, 6, &[0, slot])?;
        ensure(
            word(&b, 7) == slot as u16 && word(&b, 9) == 0,
            "Неверный слот",
        )?;
        Ok(word(&b, 11) as usize)
    }
    pub fn load_macro(&self, slot: u8) -> Res<Vec<u8>> {
        let n = self.len(slot)?;
        ensure(n <= 4096, "Макрос слишком длинный")?;
        let mut out = vec![];
        for i in (0..n).step_by(50) {
            let count = (n - i).min(50) as u8;
            let b = self.x(
                4,
                131,
                7 + count,
                &[0, slot, 0, 0, (i >> 8) as u8, i as u8, count],
            )?;
            ensure(
                word(&b, 7) == slot as u16 && word(&b, 11) == i as u16 && b[13] == count,
                "Ошибка чтения макроса",
            )?;
            out.extend(&b[14..14 + count as usize])
        }
        Ok(out)
    }
    pub fn store(&self, s: u8, before: &[u8], data: &[u8]) -> Res<()> {
        ensure(
            data.len() <= 4096 && self.load_macro(s)? == before,
            "Макрос изменился. Загрузите снова.",
        )?;
        if before == data {
            return Ok(());
        }
        if data.is_empty() {
            self.x(4, 2, 2, &[0, s])?;
        } else {
            self.x(
                4,
                1,
                6,
                &[0, s, 0, 0, (data.len() >> 8) as u8, data.len() as u8],
            )?;
            for (i, chunk) in data.chunks(51).enumerate() {
                let pos = i * 51;
                let mut b = vec![0, s, 0, 0, (pos >> 8) as u8, pos as u8, chunk.len() as u8];
                b.extend(chunk);
                self.x(4, 3, b.len() as u8, &b)?;
            }
        }
        ensure(
            self.load_macro(s)? == data,
            "Запись макроса не подтверждена",
        )
    }
    pub fn free(&self, start: u8) -> Res<u8> {
        for i in 0..30 {
            let n = (start - 1 + i) % 30 + 1;
            if self.len(n)? == 0 {
                return Ok(n);
            }
        }
        Err("Все слоты заняты".into())
    }
    pub fn reset(&self, n: u8, radio: bool) -> Res<Profile> {
        if n == 0 {
            let mut b = [0; 65];
            b[3] = 2;
            b[4] = 2;
            b[7] = 192;
            b[8] = 1;
            ensure(self.0.set(&b), "Сброс отклонён")?;
            if radio {
                wait(1000);
                b[3] = 0;
                b[8] = 0;
                ensure(self.0.set(&b), "Ошибка сброса приёмника")?
            }
            wait(900)
        } else {
            ensure(n <= 3, "Неверный профиль")?;
            self.x(0, 13, 1, &[n])?;
            wait(400)
        }
        self.read(n)
    }
}
#[test]
fn codec() {
    let b = [
        9, 1, 2, 4, 32, 50, 3, 4, 10, 1, 1, 1, 33, 1, 12, 1, 0, 16, 255,
    ];
    assert_eq!(pack(&unpack(&b).unwrap()).unwrap(), b);
    assert!(pack(&[(2, 4)]).is_err());
    assert!(unpack(&[33, 1]).is_err());
}
