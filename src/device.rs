use super::*;
use windows_sys::Win32::UI::Input::*;
#[derive(Default)]
pub struct Test {
    paths: Vec<String>,
    handle: usize,
    matching: bool,
    moves: u32,
    counts: [u32; 6],
    last: Option<Instant>,
    hz: u32,
    peak: u32,
    speed: u32,
    lines: u32,
    original: [u32; 2],
    notice: String,
    key: String,
    ready: bool,
}
fn setting(code: u32) -> u32 {
    unsafe {
        let mut n = 0u32;
        if SystemParametersInfoW(code, 0, (&mut n as *mut u32).cast(), 0) != 0 {
            n
        } else {
            u32::MAX
        }
    }
}
fn family(r: &Reading) -> (&'static str, &'static str) {
    let name = r.name.to_uppercase();
    let path = r.paths.join(" ");
    if r.logi.is_some() {
        return (
            "Logitech HID++",
            "Откройте настройки для проверки встроенного профиля и сенсора.",
        );
    }
    if name.contains("MX MASTER") || name.contains("MX ANYWHERE") || name.contains("MX VERTICAL") {
        return (
            "Logitech MX",
            "Жесты и функции колеса доступны в Logi Options+.",
        );
    }
    if name.contains("LOGITECH") || path.contains("vid_046d") {
        return ("Logitech", "Профили игровых мышей доступны в G HUB.");
    }
    if name.contains("RAZER") || path.contains("vid_1532") {
        return ("Razer", "Закройте Synapse перед изменением DPI и частоты.");
    }
    if name.contains("STEELSERIES") || path.contains("vid_1038") {
        return (
            "SteelSeries",
            "На совместимых моделях доступна отправка уровней DPI и частоты.",
        );
    }
    if name.contains("CORSAIR") || path.contains("vid_1b1c") {
        return ("Corsair", "Профили и подсветка доступны в Corsair iCUE.");
    }
    if !r.maya.is_empty() {
        return (
            "LAMZU Aurora",
            "DPI, профили и макросы доступны в настройках мыши.",
        );
    }
    (
        if name.contains("PULSAR") {
            "Pulsar"
        } else if name.contains("LAMZU") {
            "LAMZU"
        } else if r.link == "Bluetooth" {
            "Bluetooth"
        } else {
            "HID"
        },
        "Проверьте доступные функции в настройках или утилите производителя.",
    )
}
impl Test {
    pub fn reset(&mut self, r: &Reading) {
        let ready = self.ready;
        *self = Self {
            ready,
            paths: r.paths.clone(),
            key: if r.key.is_empty() {
                String::new()
            } else {
                format!("{}|{}", r.key, r.name)
            },
            ..Default::default()
        };
        self.load()
    }
    fn load(&mut self) {
        self.speed = setting(0x70);
        self.lines = setting(0x68);
        self.original = [self.speed, self.lines];
        self.notice = "Изменения Windows действуют для всех мышей.".into()
    }
    pub fn register(&mut self, h: HWND) {
        unsafe {
            let d = RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 2,
                dwFlags: h.is_null() as _,
                hwndTarget: h,
            };
            self.ready = RegisterRawInputDevices(&d, 1, size_of::<RAWINPUTDEVICE>() as _) != 0
                && !h.is_null()
        }
    }
    pub fn input(&mut self, l: isize) {
        unsafe {
            let mut r: RAWINPUT = zeroed();
            let mut size = size_of::<RAWINPUT>() as u32;
            if GetRawInputData(
                l as _,
                RID_INPUT,
                (&mut r as *mut RAWINPUT).cast(),
                &mut size,
                size_of::<RAWINPUTHEADER>() as u32,
            ) == u32::MAX
                || r.header.dwType != 0
            {
                return;
            }
            if self.handle != r.header.hDevice as usize {
                self.handle = r.header.hDevice as usize;
                let mut b = [0u16; 1024];
                self.matching = GetRawInputDeviceInfoW(
                    r.header.hDevice,
                    RIDI_DEVICENAME,
                    b.as_mut_ptr().cast(),
                    &mut 1024,
                ) != u32::MAX
                    && self.paths.contains(&string(&b).to_lowercase())
            }
            if !self.matching {
                return;
            }
            let m = r.data.mouse;
            if m.lLastX != 0 || m.lLastY != 0 {
                self.moves += 1
            }
            let flags = m.Anonymous.ulButtons;
            for i in 0..5 {
                if flags & (1 << (2 * i)) != 0 {
                    self.counts[i] += 1
                }
            }
            if flags & 1024 != 0 {
                self.counts[5] += ((flags >> 16) as i16).unsigned_abs() as u32
            }
        }
    }
    pub fn tick(&mut self) {
        let t = self
            .last
            .replace(Instant::now())
            .map(|x| x.elapsed().as_secs_f32())
            .unwrap_or(0.5);
        self.hz = (self.moves as f32 / t.max(0.01)).round() as u32;
        self.peak = self.peak.max(self.hz);
        self.moves = 0
    }
    fn saved(&self) -> u32 {
        system::get(&format!("{}\\PointerProfiles", system::key()), &self.key, 0)
    }
    pub fn draw(&self, c: &mut Canvas, r: &Reading) {
        let (f, t) = family(r);
        let mut hw = String::new();
        for path in &r.paths {
            if let Some((a, b)) = path
                .split_once("&pid_")
                .or_else(|| path.split_once("&pid&"))
            {
                if let (Some(v), Some(p)) = (a.get(a.len().saturating_sub(4)..), b.get(..4)) {
                    hw = format!("   ·   {v}:{p}").to_uppercase();
                    break;
                }
            }
        }
        c.text(&r.name, 30, 30, 405, 21, c.text, true);
        c.text(
            &format!("{f}   ·   {}{hw}", r.link),
            31,
            56,
            406,
            13,
            c.ac,
            false,
        );
        c.button("studio", "Настройки", 446, 24, 135, 32, false);
        c.button("compact", "Малое окно", 589, 24, 103, 32, false);
        c.symbol("theme", if c.dark { "☼" } else { "☾" }, 716, 40);
        c.panel(26, 85, 350, 151);
        c.panel(26, 248, 350, 178);
        c.panel(389, 85, 345, 341);
        let ac = if r.charge {
            c.green
        } else if r.pct.is_some_and(|p| p < 20) {
            c.red
        } else {
            c.ac
        };
        c.text(
            &r.pct.map_or("—".into(), |p| format!("{p}%")),
            47,
            126,
            185,
            40,
            c.text,
            true,
        );
        c.text(&r.status, 48, 164, 203, 13, ac, true);
        c.text(
            &format!("Источник  ·  {}", r.source),
            48,
            187,
            209,
            12,
            c.muted,
            false,
        );
        c.device(!r.key.is_empty(), 216, 100, 144, 92);
        c.rect(48, 208, 305, 7, 3, c.field);
        c.rect(48, 208, r.pct.unwrap_or(0) as i32 * 305 / 100, 7, 3, ac);
        c.text("Проверка ввода", 48, 275, 302, 16, c.text, true);
        c.text(&format!("{} Гц", self.hz), 48, 310, 160, 24, c.ac, true);
        c.text(
            &format!("Пик   {} Гц", self.peak),
            210,
            311,
            150,
            14,
            c.muted,
            false,
        );
        c.text(
            if self.ready && !self.paths.is_empty() {
                "Двигайте мышь и нажимайте кнопки"
            } else {
                "Нет данных от устройства"
            },
            48,
            337,
            308,
            13,
            c.muted,
            false,
        );
        for (i, name) in ["ЛКМ", "ПКМ", "СКМ", "Назад", "Вперёд", "Колесо"]
            .iter()
            .enumerate()
        {
            let n = self.counts[i] / if i == 5 { 120 } else { 1 };
            let x = 47 + i as i32 * 52;
            c.rect(x, 356, 47, 53, 8, if n == 0 { c.field } else { c.tint });
            c.label(name, x, 359, 47, 21, 11, c.muted, false, true);
            c.label(&n.to_string(), x, 380, 47, 22, 14, c.text, true, true)
        }
        c.text("Параметры Windows", 413, 110, 300, 17, c.text, true);
        for (i, (id, name, v, max)) in [
            ("speed", "Скорость курсора", self.speed, 20),
            ("lines", "Строк за прокрутку", self.lines, 100),
        ]
        .iter()
        .enumerate()
        {
            let y = 135 + i as i32 * 45;
            c.text(name, 413, y + 17, 170, 14, c.text, false);
            if v <= max {
                c.step(id, *v as i32, 585, y, 127, true)
            } else {
                c.text("По системе", 590, y + 17, 127, 13, c.muted, false)
            }
        }
        c.button(
            if self.saved() != 0 { "preset" } else { "" },
            "Загрузить мой профиль",
            413,
            227,
            298,
            32,
            false,
        );
        c.rect(413, 272, 297, 1, 0, c.line);
        c.text("Для этой мыши", 413, 292, 300, 13, c.ac, true);
        c.label(t, 414, 302, 295, 52, 13, c.muted, false, false);
        c.button("windows", "Применить в Windows", 413, 365, 298, 39, true);
        c.label(&self.notice, 27, 444, 396, 40, 13, c.muted, false, false);
        c.button("clear", "Сброс теста", 430, 448, 106, 32, false);
        c.button("reload", "Обновить", 545, 448, 96, 32, false);
        c.button("hide", "Закрыть", 650, 448, 82, 32, false)
    }
}
impl Canvas {
    pub fn step(&mut self, id: &str, v: i32, x: i32, y: i32, w: i32, on: bool) {
        self.rect(x, y, w, 30, 8, self.field);
        let col = if on { self.ac } else { self.muted };
        self.label("−", x, y, 23, 30, 16, col, true, true);
        self.label("+", x + w - 23, y, 23, 30, 16, col, true, true);
        self.label(
            &if on { v.to_string() } else { "—".into() },
            x + 20,
            y,
            w - 40,
            30,
            13,
            if on { self.text } else { self.muted },
            false,
            true,
        );
        if on {
            self.hit(&format!("-{id}"), x, y, 23, 30);
            self.hit(id, x + 23, y, w - 46, 30);
            self.hit(&format!("+{id}"), x + w - 23, y, 23, 30)
        }
    }
}
pub fn num(id: &str, field: &str, current: i32, step: i32) -> Option<i32> {
    if id == format!("+{field}") {
        Some(current + step)
    } else if id == format!("-{field}") {
        Some(current - step)
    } else {
        id.strip_prefix(&format!("num:{field}:"))?.parse().ok()
    }
}
impl App {
    pub fn device_action(&mut self, id: &str) {
        let d = &mut self.device;
        if let Some(n) = num(id, "speed", d.speed as i32, 1) {
            d.speed = n.clamp(1, 20) as u32;
            return;
        }
        if let Some(n) = num(id, "lines", d.lines as i32, 1) {
            d.lines = n.clamp(0, 100) as u32;
            return;
        }
        match id {
            "speed" | "lines" => {
                let v = if id == "speed" { d.speed } else { d.lines };
                self.numeric(id, v as i32)
            }
            "reload" => {
                d.load();
                self.poll()
            }
            "clear" => {
                d.counts = [0; 6];
                d.moves = 0;
                d.peak = 0;
                d.hz = 0
            }
            "preset" => {
                let v = d.saved();
                if v > 0 {
                    if d.speed <= 20 {
                        d.speed = (v / 256).clamp(1, 20)
                    }
                    if d.lines <= 100 && v % 256 <= 100 {
                        d.lines = v % 256
                    }
                    d.notice = "Профиль загружен. Нажмите «Применить в Windows».".into()
                }
            }
            "windows" => unsafe {
                let ok = (d.speed == d.original[0]
                    || SystemParametersInfoW(0x71, 0, d.speed as usize as _, 3) != 0)
                    && (d.lines == d.original[1]
                        || SystemParametersInfoW(0x69, d.lines, null_mut(), 3) != 0);
                d.load();
                d.notice = if !ok {
                    "Не удалось применить все параметры."
                } else if !d.key.is_empty()
                    && d.speed <= 20
                    && system::number(
                        &format!("{}\\PointerProfiles", system::key()),
                        &d.key,
                        d.speed * 256 + if d.lines <= 100 { d.lines } else { 255 },
                    )
                {
                    "Профиль сохранён и применён в Windows."
                } else {
                    "Параметры Windows обновлены."
                }
                .into()
            },
            _ => (),
        }
    }
}
