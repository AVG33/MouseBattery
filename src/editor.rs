use super::*;
use device::num;
use system::{info, question};
const BUTTONS: [&str; 6] = ["Левая", "Правая", "Колесо", "Назад", "Вперёд", "Нижняя"];
const SLEEPS: [u16; 6] = [10, 30, 60, 300, 600, 1800];
const SLEEP_NAMES: [&str; 6] = [
    "10 секунд",
    "30 секунд",
    "1 минута",
    "5 минут",
    "10 минут",
    "30 минут",
];
const KEY_NAMES: &[(u8, &str)] = &[
    (40, "Enter"),
    (41, "Esc"),
    (42, "Backspace"),
    (43, "Tab"),
    (44, "Пробел"),
    (45, "-"),
    (46, "="),
    (47, "["),
    (48, "]"),
    (49, "\\"),
    (51, ";"),
    (52, "'"),
    (53, "~"),
    (54, ","),
    (55, "."),
    (56, "/"),
    (57, "CapsLock"),
    (73, "Insert"),
    (74, "Home"),
    (75, "PageUp"),
    (76, "Delete"),
    (77, "End"),
    (78, "PageDown"),
    (79, "→"),
    (80, "←"),
    (81, "↓"),
    (82, "↑"),
    (224, "Ctrl"),
    (225, "Shift"),
    (226, "Alt"),
    (227, "Win"),
    (228, "RCtrl"),
    (229, "RShift"),
    (230, "RAlt"),
    (231, "RWin"),
];
fn key_name(k: u8) -> String {
    match k {
        4..=29 => ((k - 4 + b'A') as char).to_string(),
        30..=39 => ((k - 29) % 10).to_string(),
        58..=69 => format!("F{}", k - 57),
        _ => KEY_NAMES
            .iter()
            .find(|x| x.0 == k)
            .map(|x| x.1.to_string())
            .unwrap_or_else(|| format!("HID {k}")),
    }
}
fn keys() -> impl Iterator<Item = u8> {
    (4..=49).chain(51..=69).chain(73..=82)
}
pub fn hidkey(v: u32) -> Option<u8> {
    Some(match v {
        65..=90 => (v - 61) as u8,
        49..=57 => (v - 19) as u8,
        48 => 39,
        112..=123 => (v - 54) as u8,
        13 => 40,
        27 => 41,
        8 => 42,
        9 => 43,
        32 => 44,
        189 => 45,
        187 => 46,
        219 => 47,
        221 => 48,
        220 => 49,
        186 => 51,
        222 => 52,
        192 => 53,
        188 => 54,
        190 => 55,
        191 => 56,
        20 => 57,
        45 => 73,
        36 => 74,
        33 => 75,
        46 => 76,
        35 => 77,
        34 => 78,
        39 => 79,
        37 => 80,
        40 => 81,
        38 => 82,
        17 | 162 => 224,
        16 | 160 => 225,
        18 | 164 => 226,
        91 => 227,
        163 => 228,
        161 => 229,
        165 => 230,
        92 => 231,
        _ => return None,
    })
}
fn actions(g: bool) -> Vec<(String, Vec<u8>)> {
    let mut v = vec![];
    for (i, n) in [
        "Левый щелчок",
        "Правый щелчок",
        "Средняя кнопка",
        "Назад",
        "Вперёд",
    ]
    .iter()
    .enumerate()
    {
        v.push((
            n.to_string(),
            if g {
                vec![128, 1, 0, 1 << i]
            } else {
                vec![1, i as u8 + 1]
            },
        ))
    }
    if g {
        v.push(("Переключать DPI".into(), vec![144, 5, 0, 0]))
    } else {
        for (n, code) in [
            ("Прокрутка вверх", vec![1, 16]),
            ("Прокрутка вниз", vec![1, 17]),
            ("Двойной щелчок", vec![2, 1, 1, 2, 0, 100]),
            ("Игровой режим", vec![20, 0]),
            ("Переключать DPI", vec![7, 6]),
            ("DPI вверх", vec![7, 1]),
            ("DPI вниз", vec![7, 2]),
            ("Сменить профиль", vec![8, 3]),
            ("Частота опроса", vec![13, 3]),
            ("Высота отрыва", vec![14, 3]),
            ("Пуск / пауза", vec![5, 0, 205]),
            ("Следующий трек", vec![5, 0, 206]),
            ("Предыдущий трек", vec![5, 0, 207]),
            ("Громче", vec![5, 0, 233]),
            ("Тише", vec![5, 0, 234]),
            ("Выключить звук", vec![5, 0, 226]),
            ("Отключить", vec![0]),
        ] {
            v.push((n.into(), code))
        }
    }
    v
}
fn binding(v: &[u8], g: bool) -> String {
    if let Some((s, _)) = actions(g).into_iter().find(|a| a.1 == v) {
        return s;
    }
    match v {
        [254, ..] => "Макрос Windows".into(),
        [] => "Новый макрос".into(),
        [4, m, k] | [128, 2, m, k] => {
            let mut name = String::new();
            for i in 0..8 {
                if *m & (1 << i) != 0 {
                    name += &key_name(224 + i);
                    name.push('+')
                }
            }
            name + &key_name(*k)
        }
        [16..=18, 0, s, ..] => format!("Макрос {s}"),
        [0, ..] if g => "Макрос мыши".into(),
        [7, 3, a, b, ..] => format!("DPI · {}", u16::from_be_bytes([*a, *b])),
        [2, 1, 1, n, ..] => format!("Щелчков · {n}"),
        _ => "Как в профиле".into(),
    }
}
fn step_text((op, v): (u8, u32)) -> String {
    match op {
        32.. => format!("Пауза  ·  {v} мс"),
        1 => {
            if v == 0 {
                "Отпустить кнопки мыши".into()
            } else {
                format!(
                    "Удерживать · {}",
                    (0..5)
                        .filter(|i| v & (1 << i) != 0)
                        .map(|i| BUTTONS[i])
                        .collect::<Vec<_>>()
                        .join(" + ")
                )
            }
        }
        16 => if v == 1 {
            "Прокрутка вверх"
        } else {
            "Прокрутка вниз"
        }
        .into(),
        _ => format!(
            "{}  ·  {}",
            if op == 2 || op == 9 {
                "Нажать"
            } else {
                "Отпустить"
            },
            key_name(if op < 9 {
                v as u8
            } else {
                224 + v.trailing_zeros().min(7) as u8
            })
        ),
    }
}
fn key_step(k: u8, down: bool) -> (u8, u32) {
    if k >= 224 {
        (if down { 9 } else { 10 }, 1 << (k - 224))
    } else {
        (if down { 2 } else { 3 }, k as u32)
    }
}
#[derive(Default)]
pub struct Editor {
    pub key: String,
    source: Reading,
    pub original: Option<Profile>,
    p: Profile,
    activate: bool,
    msg: String,
    error: bool,
    pub recording: bool,
    pub mask: u8,
    held: Vec<u8>,
    last: Option<Instant>,
    steps: Steps,
    initial: Steps,
    slot: u8,
    loaded_slot: u8,
    index: usize,
    top: usize,
    delay: u8,
    ms: u32,
    insert: usize,
    pending: Vec<u8>,
    modifiers: u8,
    repeat: u8,
    clicks: u8,
    interval: u16,
    lock: u16,
    mode: u8,
    bindslot: u8,
    custom: usize,
}
impl Editor {
    fn notice(&mut self, s: &str) {
        self.msg = s.into();
        self.error = false
    }
    pub fn fail(&mut self, s: &str) {
        self.msg = s.into();
        self.error = true
    }
    fn matches_device(&self, r: &Reading) -> bool {
        self.key == r.key
            && self.source.name == r.name
            && self.source.maya == r.maya
            && self.source.logi == r.logi
    }
    fn maya(&self) -> bool {
        self.p.g.is_none() && self.original.is_some()
    }
    fn local(&self) -> bool {
        self.p.g.as_ref().is_some_and(|d| d.local)
    }
    fn macros(&self) -> bool {
        self.maya() || self.p.g.as_ref().is_some_and(|g| g.macro_ok)
    }
    pub fn dirty(&self) -> bool {
        self.recording
            || self.steps != self.initial
            || !self.pending.is_empty()
            || self
                .original
                .as_ref()
                .is_some_and(|o| o != &self.p || self.activate && o.n != o.active)
    }
    pub fn loaded(&mut self, result: Res<Profile>) {
        match result {
            Err(e) => self.fail(&e),
            Ok(p) => {
                let key = self.key.clone();
                *self = Self {
                    key,
                    source: self.source.clone(),
                    activate: p.n == p.active && p.n != 0,
                    original: Some(p.clone()),
                    p,
                    slot: 1,
                    ms: 50,
                    repeat: 1,
                    clicks: 2,
                    interval: 100,
                    lock: 800,
                    bindslot: 1,
                    ..Default::default()
                };
                self.msg = if let Some(g) = &self.p.g {
                    if g.local && !g.page.is_empty() {
                        "Logitech · DPI и частота в памяти мыши, кнопки и макросы в Windows.".into()
                    } else if g.corsair {
                        format!(
                            "Corsair · активный уровень памяти, 100–{} DPI. Шаг 100.",
                            g.values[1]
                        )
                    } else if g.steel {
                        format!("Черновик SteelSeries · {}–{} DPI. Значения из мыши не читаются. Проверяйте результат в GG.",g.values[0],g.values[1])
                    } else if g.local && self.p.dpi.is_empty() && self.p.rate == 0 {
                        "Кнопки и макросы работают в Windows. Мышь не подтвердила команды DPI и частоты.".into()
                    } else if !g.page.is_empty() {
                        "Logitech · DPI 400–12 000, шаг 100. Запись экспериментальная.".into()
                    } else if g.values.is_empty() {
                        "Прямое управление частотой HID++.".into()
                    } else if g.step == 0 {
                        format!("DPI · {:?}", g.values)
                    } else {
                        format!(
                            "DPI · {}–{}, шаг {}",
                            g.values[0],
                            g.values.last().unwrap(),
                            g.step
                        )
                    }
                } else {
                    format!(
                        "Активен профиль {}. Изменения сохраняются по кнопке «Применить».",
                        self.p.active
                    )
                }
            }
        }
    }
    pub fn macro_loaded(&mut self, r: Res<(u8, Vec<u8>)>) {
        match r.and_then(|(n, b)| Ok((n, unpack(&b)?))) {
            Err(e) => self.fail(&e),
            Ok((n, v)) => {
                self.slot = n;
                self.loaded_slot = n;
                self.steps = v.clone();
                self.initial = v;
                self.end();
                self.notice("Слот готов. Для назначения выберите макрос в списке кнопки.")
            }
        }
    }
    fn end(&mut self) {
        self.index = self.steps.len().saturating_sub(1);
        self.top = self.steps.len().saturating_sub(6)
    }
    pub fn scroll(&mut self, up: bool) {
        self.top = if up {
            self.top.saturating_sub(1)
        } else {
            (self.top + 1).min(self.steps.len().saturating_sub(6))
        }
    }
    fn record(&mut self, v: (u8, u32)) {
        if let Some(t) = self.last {
            let delay = match self.delay {
                0 => t.elapsed().as_millis().min(65535) as u32,
                1 => self.ms,
                _ => 0,
            };
            if delay > 0 {
                self.steps.push((32, delay))
            }
        }
        self.last = Some(Instant::now());
        self.steps.push(v);
        self.end()
    }
    pub fn stop(&mut self) {
        if !self.recording {
            return;
        }
        self.recording = false;
        for k in std::mem::take(&mut self.held) {
            self.record(key_step(k, false))
        }
        if self.mask != 0 {
            self.mask = 0;
            self.record((1, 0))
        }
        self.last = None;
        self.notice("Запись остановлена. Проверьте события.")
    }
    pub fn key_event(&mut self, key: u32, down: bool) {
        if key == 123 {
            self.stop();
            return;
        }
        if self.steps.len() > 2048 {
            self.stop();
            return;
        }
        if let Some(k) = hidkey(key) {
            if k >= 224 && !self.maya() && !self.local() {
                return;
            }
            if down == self.held.contains(&k) {
                return;
            }
            if down {
                self.held.push(k)
            } else {
                self.held.retain(|v| *v != k)
            }
            self.record(key_step(k, down))
        }
    }
    pub fn mouse_event(&mut self, m: u32, w: usize) {
        if !self.maya() && !self.local() {
            return;
        }
        if m == WM_MOUSEWHEEL {
            self.record((16, if (w >> 16) as i16 > 0 { 1 } else { 255 }));
            return;
        }
        let bit = match m {
            WM_LBUTTONDOWN | WM_LBUTTONUP => 1,
            WM_RBUTTONDOWN | WM_RBUTTONUP => 2,
            WM_MBUTTONDOWN | WM_MBUTTONUP => 4,
            _ => {
                if w >> 16 == 1 {
                    8
                } else {
                    16
                }
            }
        };
        if matches!(
            m,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
        ) {
            self.mask |= bit
        } else {
            self.mask &= !bit
        }
        self.record((1, self.mask as u32))
    }
    fn inserts(&self) -> Vec<(String, Steps)> {
        let mut v = vec![("Пауза".into(), vec![(32, self.ms)])];
        if self.maya() || self.local() {
            for i in 0..5 {
                v.push((BUTTONS[i].into(), vec![(1, 1 << i), (1, 0)]))
            }
            v.push(("Прокрутка вверх".into(), vec![(16, 1)]));
            v.push(("Прокрутка вниз".into(), vec![(16, 255)]))
        }
        for k in keys().chain(
            224..if self.maya() || self.local() {
                232
            } else {
                224
            },
        ) {
            v.push((key_name(k), vec![key_step(k, true), key_step(k, false)]))
        }
        v
    }
}
impl Canvas {
    fn pick(&mut self, id: &str, s: &str, x: i32, y: i32, w: i32, on: bool) {
        self.rect(
            x,
            y,
            w,
            30,
            8,
            if on && self.hot == id {
                self.tint
            } else {
                self.field
            },
        );
        self.text(
            s,
            x + 10,
            y + 15,
            w - 32,
            13,
            if on { self.text } else { self.muted },
            false,
        );
        self.text("⌄", x + w - 21, y + 12, 21, 17, self.muted, true);
        if on {
            self.hit(id, x, y, w, 30)
        }
    }
}
fn enabled(id: &str, on: bool) -> &str {
    if on {
        id
    } else {
        ""
    }
}
impl App {
    pub fn draw_editor(&self, c: &mut Canvas) {
        let e = &self.editor;
        let p = &e.p;
        let r = &self.r;
        let available = !self.busy && e.matches_device(r) && e.original.is_some();
        let maya = available && e.maya();
        let g = p.g.is_some();
        let fusion = available && p.g.as_ref().is_some_and(|d| d.pulsar != 0);
        let steel = available && p.g.as_ref().is_some_and(|d| d.steel);
        let mac = available && e.macros();
        let dpi = available && !p.dpi.is_empty();
        c.device(r.pct.is_some(), -1, 12, 116, 73);
        c.text(
            &r.name,
            102,
            32,
            158,
            if r.name.chars().count() > 13 { 15 } else { 21 },
            c.text,
            true,
        );
        if !r.link.is_empty() {
            c.rect(263, 21, 87, 23, 11, c.tint);
            c.rect(272, 30, 6, 6, 3, c.ac);
            c.text(&r.link, 284, 32, 64, 12, c.ac, true)
        }
        if let Some(n) = r.pct {
            c.text(&format!("{n}%"), 103, 63, 46, 16, c.text, true);
            c.rect(150, 60, 78, 7, 4, c.line);
            let color = if r.charge {
                c.green
            } else if n < 20 {
                c.red
            } else {
                c.ac
            };
            c.rect(150, 60, 78 * n as i32 / 100, 7, 4, color);
            c.text(&r.status, 240, 63, 158, 12, color, true)
        } else {
            c.text(&r.status, 103, 63, 293, 14, c.muted, true)
        }
        c.rect(401, 21, 1, 54, 0, c.line);
        c.pick(
            "profile",
            &if p.n > 0 {
                format!("Профиль {}", p.n)
            } else {
                String::new()
            },
            428,
            16,
            162,
            maya,
        );
        c.switch(
            enabled("activate", maya && p.n != p.active),
            if p.n == p.active && p.n != 0 {
                "Активный профиль"
            } else {
                "Сделать активным"
            },
            429,
            64,
            190,
            e.activate,
            false,
        );
        c.button("compact", "Компактный вид", 631, 31, 151, 35, false);
        c.button("more", "Устройство", 793, 31, 125, 35, false);
        for (i, (id, s)) in [
            ("theme", if c.dark { "☼" } else { "☾" }),
            ("minimize", "−"),
            ("hide", "×"),
        ]
        .iter()
        .enumerate()
        {
            c.symbol(id, s, 942 + 41 * i as i32, 46)
        }
        for (i, (symbol, name, on)) in [
            ("◎", "Сенсор и DPI", available),
            ("◉", "Назначение кнопок", available && !p.keys.is_empty()),
            ("∿", "Макросы", mac),
        ]
        .iter()
        .enumerate()
        {
            let x = 20 + i as i32 * 346;
            c.panel(x, 98, 332, 510);
            c.rect(x + 18, 112, 32, 32, 10, c.tint);
            c.label(symbol, x + 18, 112, 32, 32, 19, c.ac, true, true);
            c.text(
                name,
                x + 59,
                128,
                255,
                17,
                if *on { c.text } else { c.muted },
                true,
            )
        }
        c.text("Уровень DPI", 38, 175, 101, 13, c.muted, false);
        c.pick(
            "stage",
            &if dpi {
                if let Some(d) = p.g.as_ref().filter(|d| !d.steel && d.pulsar == 0) {
                    format!("Уровень {}", d.index + 1)
                } else {
                    format!("{} из {}", p.stage + 1, p.dpi.len())
                }
            } else {
                String::new()
            },
            143,
            160,
            107,
            maya || fusion || steel,
        );
        c.button(
            enabled("minus", (maya || fusion || steel) && p.dpi.len() > 1),
            "−",
            259,
            158,
            34,
            30,
            false,
        );
        c.button(
            enabled(
                "plus",
                (maya || fusion) && p.dpi.len() < 6 || steel && p.dpi.len() < 5,
            ),
            "+",
            300,
            158,
            34,
            30,
            false,
        );
        let xy = p.dpi.get(p.stage).copied().unwrap_or_default();
        for (i, (s, id, x)) in [("X", "dx", 38), ("Y", "dy", 168)].iter().enumerate() {
            c.text(s, *x, 213, 18, 13, c.muted, false);
            c.step(
                id,
                xy[i] as i32,
                x + 18,
                197,
                100,
                dpi && (i == 0 || p.separate),
            )
        }
        let offset = p.stage * 3;
        let col = if maya {
            u32::from_be_bytes([
                0,
                p.colors[offset],
                p.colors[offset + 1],
                p.colors[offset + 2],
            ])
        } else {
            c.field
        };
        c.rect(297, 198, 37, 28, 8, col);
        if maya {
            c.hit("color", 297, 198, 37, 28)
        }
        c.switch(
            enabled("split", maya),
            "X и Y отдельно",
            38,
            244,
            138,
            p.separate,
            false,
        );
        c.rect(181, 242, 146, 4, 2, c.line);
        if maya {
            let w = (xy[0] as i32 - 100) * 146 / 29900;
            c.rect(181, 242, w, 4, 2, c.ac);
            c.rect(174 + w, 237, 14, 14, 7, c.ac);
            c.rect(178 + w, 241, 6, 6, 3, c.card);
            c.hit("slider", 175, 231, 159, 27)
        }
        for (i, n) in [
            "Частота опроса",
            "Высота отрыва",
            "Время до сна",
            "Отклик кнопок, мс",
            "Angle Tune, °",
        ]
        .iter()
        .enumerate()
        {
            c.text(n, 38, 286 + 38 * i as i32, 162, 13, c.muted, false)
        }
        let hz = p.hz();
        c.pick(
            "rate",
            &if steel && p.rate == 0 {
                "Выбрать".into()
            } else if p.rate == 0 {
                String::new()
            } else {
                format!("{hz} Гц")
            },
            203,
            271,
            131,
            maya || available
                && p.g
                    .as_ref()
                    .is_some_and(|d| d.mask.count_ones() > 1 && (p.rate != 0 || steel)),
        );
        c.pick(
            "lift",
            match p.lift {
                135 => "0,7 мм",
                1 => "1 мм",
                2 => "2 мм",
                _ => "",
            },
            203,
            309,
            131,
            maya,
        );
        c.pick(
            "sleep",
            SLEEPS
                .iter()
                .position(|v| *v == p.sleep)
                .map_or("", |i| SLEEP_NAMES[i]),
            203,
            347,
            131,
            maya,
        );
        c.step("debounce", p.debounce as _, 203, 385, 131, maya);
        c.step("angle", p.angle as _, 203, 423, 131, maya);
        for (i, (id, name, on)) in [
            ("sync", "Motion Sync", p.sync),
            ("snap", "Angle Snap", p.snap),
            ("fast", "High Speed", p.fast),
            ("track", "20K FPS", p.track),
        ]
        .iter()
        .enumerate()
        {
            c.switch(
                enabled(id, maya && (i != 3 || p.fast)),
                name,
                38 + 157 * (i as i32 % 2),
                476 + 34 * (i as i32 / 2),
                146,
                *on,
                false,
            )
        }
        c.label(if steel{"Черновик. Изменение DPI заменит весь список уровней. Частота отправляется отдельно."}else if maya{"Для 20K FPS включите High Speed. Высокая частота опроса ускоряет разряд."}else{"Серые параметры недоступны. Скорость курсора и прокрутка находятся в меню «Устройство»."},38,529,296,62,13,c.muted,false,false);
        for i in 0..6 {
            let y = 166 + 48 * i as i32;
            let name = if maya || e.local() {
                BUTTONS[i].into()
            } else {
                format!("Кнопка {}", i + 1)
            };
            c.text(&name, 384, y + 15, 70, 13, c.muted, false);
            c.pick(
                &format!("key{i}"),
                &p.keys.get(i).map_or(String::new(), |k| binding(k, g)),
                456,
                y,
                185,
                available && i < p.keys.len() && !(e.local() && i == 0),
            );
            c.button(
                enabled(&format!("extra{i}"), maya),
                "…",
                647,
                y,
                33,
                30,
                false,
            )
        }
        c.rect(383, 460, 298, 129, 11, c.field);
        c.text("Дополнительные действия", 395, 485, 272, 14, c.text, true);
        c.label(if maya{"Нажмите «…», чтобы назначить сочетание клавиш, повтор макроса или фиксацию DPI. Сохраните один левый щелчок."}else if e.local(){"Профиль Windows действует на все мыши, пока выбран. Назначения выполняются как щелчки. ЛКМ защищена."}else{"Доступны только подтверждённые функции. Для проверки кнопок откройте «Устройство». Сохраните левый щелчок."},395,495,270,84,13,c.muted,false,false);
        let loaded = mac && e.loaded_slot != 0 && e.loaded_slot == e.slot;
        c.pick(
            "slot",
            &if maya {
                format!("Макрос {}", e.slot)
            } else if mac {
                "Новый макрос".into()
            } else {
                String::new()
            },
            730,
            163,
            161,
            maya && e.steps == e.initial,
        );
        c.button(
            enabled("readmacro", maya),
            "Загрузить",
            903,
            160,
            123,
            32,
            false,
        );
        c.button(
            enabled("newmacro", mac),
            "Новый макрос",
            730,
            203,
            143,
            32,
            false,
        );
        c.button(
            enabled("erase", maya && loaded && !e.initial.is_empty()),
            "Удалить",
            884,
            203,
            142,
            32,
            false,
        );
        c.rect(730, 246, 296, 141, 10, c.field);
        if e.steps.is_empty() {
            c.label("⌨", 730, 264, 296, 40, 28, c.ac, true, true);
            c.label("Нет событий", 730, 305, 296, 29, 15, c.text, true, true);
            c.label(
                "Запишите или вставьте действие",
                730,
                334,
                296,
                25,
                13,
                c.muted,
                false,
                true,
            )
        }
        for (i, &step) in e.steps.iter().enumerate().skip(e.top).take(6) {
            let y = 251 + (i - e.top) as i32 * 22;
            if i == e.index {
                c.rect(735, y, 286, 22, 6, c.tint)
            }
            c.text(
                &step_text(step),
                743,
                y + 11,
                270,
                13,
                if i == e.index { c.ac } else { c.text },
                false,
            );
            c.hit(&format!("step{i}"), 735, y, 286, 22)
        }
        c.pick(
            "insert",
            &e.inserts()
                .get(e.insert)
                .map_or("Пауза".into(), |v| v.0.clone()),
            730,
            399,
            174,
            mac,
        );
        c.button(enabled("ins", loaded), "Вставить", 912, 397, 84, 32, false);
        c.button(
            enabled("del", loaded && !e.steps.is_empty()),
            "×",
            998,
            397,
            28,
            32,
            false,
        );
        c.pick(
            "delay",
            ["Реальные задержки", "Фиксированная, мс", "Без задержек"][e.delay as usize],
            730,
            441,
            186,
            mac,
        );
        c.step("ms", e.ms as i32, 926, 440, 100, mac);
        c.button(
            enabled("record", loaded),
            if e.recording {
                "■ Стоп"
            } else {
                "● Запись"
            },
            730,
            483,
            92,
            32,
            false,
        );
        c.button(enabled("undo", loaded), "Отмена", 829, 483, 84, 32, false);
        c.button(
            enabled("saveMacro", loaded && e.steps != e.initial),
            "Сохранить",
            920,
            483,
            106,
            32,
            true,
        );
        c.rect(
            730,
            527,
            296,
            62,
            9,
            if e.recording { 0x582e36 } else { c.field },
        );
        let note = if e.recording && g && !e.local() {
            "Идёт запись клавиш. F12 — стоп.".into()
        } else if e.recording {
            "Идёт запись. Нажимайте клавиши или кнопки на этом поле. F12 — стоп.".into()
        } else if !mac {
            "Запись макросов недоступна.".into()
        } else if loaded {
            format!(
                "Слот {}   ·   {} событий\nДля назначения откройте список кнопки.",
                e.slot,
                e.steps.len()
            )
        } else if e.local() {
            "Клавиши, щелчки и паузы. Макросы работают при запущенной программе.".into()
        } else if g {
            "Клавиши и паузы. Запись в свободный сектор при применении.".into()
        } else {
            "Загрузите макрос из памяти мыши или создайте новый.".into()
        };
        c.label(
            &note,
            738,
            530,
            280,
            56,
            13,
            if e.recording { 0xff9999 } else { c.muted },
            false,
            false,
        );
        c.hit("capture", 730, 527, 296, 62);
        c.label(
            &e.msg,
            27,
            617,
            407,
            58,
            13,
            if e.error { c.red } else { c.ac },
            false,
            false,
        );
        c.button("device", "Ввод и Windows", 440, 626, 132, 32, false);
        c.button(
            enabled("reset", maya || available && e.local()),
            if e.local() {
                "Сброс кнопок"
            } else {
                "Сброс профиля"
            },
            582,
            626,
            144,
            32,
            false,
        );
        c.button(
            enabled("read", !self.busy),
            "Перечитать",
            738,
            626,
            124,
            32,
            false,
        );
        c.button(
            enabled("apply", available),
            "Применить",
            875,
            623,
            169,
            40,
            true,
        );
    }
    pub fn load(&mut self, n: u8) {
        if self.busy {
            return;
        }
        self.editor = Editor {
            key: self.r.key.clone(),
            source: self.r.clone(),
            ..Editor::default()
        };
        self.work("Читаю настройки мыши…", move |r| {
            if !r.maya.is_empty() {
                Maya::open(&r)?.read(n)
            } else {
                local::read(&r)
            }
        })
    }
    fn work<F: FnOnce(Reading) -> Res<Profile> + Send + 'static>(&mut self, msg: &str, f: F) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.editor.notice(msg);
        let r = self.r.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _guard = BUS.lock().unwrap();
            let _ = tx.send(Event::Profile(f(r)));
        });
    }
    pub fn slider(&mut self, x: i32) {
        if !self.busy && self.editor.maya() && self.editor.key == self.r.key {
            let v = 100 + ((x - 181).clamp(0, 146) * 598 + 73) / 146 * 50;
            self.edit_action(&format!("num:dx:{v}"));
            self.refresh()
        }
    }
    fn macro_action(&mut self, id: &str) {
        let e = &mut self.editor;
        if id == "record" {
            if e.recording {
                e.stop()
            } else {
                e.recording = true;
                e.last = None
            }
            return;
        }
        e.stop();
        if id == "undo" {
            e.steps = e.initial.clone();
            e.end();
            return;
        }
        if id == "del" {
            if e.index < e.steps.len() {
                e.steps.remove(e.index);
                e.index = e.index.min(e.steps.len().saturating_sub(1));
                e.top = e.top.min(e.steps.len().saturating_sub(6))
            }
            return;
        }
        if id == "ins" {
            if let Some((_, steps)) = e.inserts().get(e.insert) {
                let start = (e.index + 1).min(e.steps.len());
                e.steps.splice(start..start, steps.clone());
                e.index = start + steps.len() - 1;
                e.top = e.index.saturating_sub(5)
            }
            return;
        }
        if matches!(id, "newmacro" | "readmacro" | "erase")
            && (e.steps != e.initial || !e.pending.is_empty())
            && !question(self.h, "Отменить правки макроса?")
        {
            return;
        }
        if !e.maya() {
            if id == "newmacro" {
                e.pending.clear();
                e.macro_loaded(Ok((1, vec![])))
            } else if id == "saveMacro" {
                match if e.local() {
                    local::macro_data(&e.steps)
                } else {
                    logi::macro_data(&e.steps)
                } {
                    Ok(b) => {
                        e.pending = b;
                        e.initial = e.steps.clone();
                        e.notice("Выберите «Новый макрос» в списке кнопки и нажмите «Применить».")
                    }
                    Err(s) => e.fail(&s),
                }
            }
            return;
        }
        let slot = e.slot;
        let old = pack(&e.initial);
        let value = match id {
            "erase" => {
                if !question(self.h, "Удалить этот макрос из памяти мыши?")
                {
                    return;
                }
                Some(vec![])
            }
            "saveMacro" => match pack(&e.steps) {
                Err(s) => {
                    e.fail(&s);
                    return;
                }
                Ok(v) if v.is_empty() => {
                    e.fail("Для удаления нажмите «Удалить».");
                    return;
                }
                Ok(v) => {
                    if !question(
                        self.h,
                        "Сохранить макрос в памяти мыши? Слот общий для всех профилей.",
                    ) {
                        return;
                    }
                    Some(v)
                }
            },
            _ => None,
        };
        let free = id == "newmacro";
        let tx = self.tx.clone();
        let r = self.r.clone();
        self.busy = true;
        e.notice("Проверяю содержимое слота…");
        thread::spawn(move || {
            let _guard = BUS.lock().unwrap();
            let res = (|| {
                let dev = Maya::open(&r)?;
                if free {
                    return Ok((dev.free(slot)?, vec![]));
                }
                if let Some(b) = value {
                    dev.store(slot, &old?, &b)?;
                    return Ok((slot, b));
                }
                Ok((slot, dev.load_macro(slot)?))
            })();
            let _ = tx.send(Event::Macro(res));
        });
    }
    fn choices(&mut self, tag: &str, items: Vec<String>, idx: usize) {
        self.menu(
            items
                .into_iter()
                .enumerate()
                .map(|(i, s)| (format!("{tag}:{i}"), s, idx == i))
                .collect(),
        )
    }
    fn custom(&mut self) {
        let e = &self.editor;
        let mut v = vec![
            item("chord", "Сочетание клавиш    ›"),
            item("bslot", &format!("Макрос  ·  слот {}", e.bindslot)),
            item(
                "play",
                ["Повторить", "Пока нажата", "До повторного нажатия"][e.mode as usize],
            ),
        ];
        if e.mode == 0 {
            v.push(item("repeat", &format!("Повторений   {}", e.repeat)))
        }
        v.extend([
            item("bindmacro", "Назначить макрос"),
            item("lock", &format!("Фиксация DPI   {}", e.lock)),
            item("bindlock", "Назначить фиксацию DPI"),
            item("clicks", &format!("Щелчков   {}", e.clicks)),
            item("interval", &format!("Интервал   {} мс", e.interval)),
            item("bindclick", "Назначить щелчки"),
        ]);
        self.menu(v)
    }
    fn chord(&mut self) {
        let mut v = vec![];
        for (i, name) in ["Ctrl", "Shift", "Alt", "Win"].iter().enumerate() {
            v.push((
                format!("mod:{i}"),
                name.to_string(),
                self.editor.modifiers & (1 << i) != 0,
            ))
        }
        v.push(item("chordkey", "Выбрать клавишу    ›"));
        self.menu(v)
    }
    pub fn edit_action(&mut self, id: &str) {
        if self.busy {
            return;
        }
        if self.editor.recording && id != "capture" {
            self.editor.stop();
            if id == "record" {
                return;
            }
        }
        if id == "more" {
            let mut v = vec![item("device", "Устройство и тест кнопок")];
            if self.r.logi.is_some() && self.editor.p.g.as_ref().is_some_and(|d| !d.page.is_empty())
            {
                v.push((
                    "windowsMode".into(),
                    "Кнопки через Windows".into(),
                    self.editor.local(),
                ));
            }
            if original_maya(&self.r.maya) {
                v.push(item("pair", "Сопряжение…"));
                if self.editor.maya() {
                    v.push(item("factory", "Полный сброс…"))
                }
            }
            self.menu(v);
            return;
        }
        if id == "windowsMode" && self.r.logi.is_some() {
            if local::configured(&self.r) {
                info(
                    self.h,
                    "Для возврата к памяти Logitech сначала нажмите «Сброс кнопок» и «Применить».",
                );
            } else if self.leave() && local::toggle_mode(&self.r) {
                self.load(0)
            }
            return;
        }
        if id == "read" {
            if self.leave() {
                self.load(if self.editor.key == self.r.key {
                    self.editor.p.n
                } else {
                    0
                });
                self.next = Instant::now()
            }
            return;
        }
        if id == "pair" {
            self.pairing = 0;
            self.back = Some(View::Studio);
            self.show(View::Pair);
            return;
        }
        if self.editor.original.is_none() || self.editor.key != self.r.key {
            return;
        }
        if !self.editor.matches_device(&self.r)
            || self.editor.maya() && self.r.maya.is_empty()
            || !self.editor.maya() && !self.r.maya.is_empty()
        {
            self.editor
                .fail("Подключение изменилось. Нажмите «Перечитать».");
            return;
        }
        if self.editor.recording && id != "capture" {
            self.editor.stop()
        }
        if matches!(
            id,
            "record" | "newmacro" | "readmacro" | "erase" | "saveMacro" | "undo" | "del" | "ins"
        ) {
            self.macro_action(id);
            return;
        }
        let e = &mut self.editor;
        if id == "reset" && e.local() {
            e.p.keys = local::defaults();
            e.pending.clear();
            e.notice("Чтобы вернуть обычные кнопки, нажмите «Применить».");
            return;
        }
        let local_mode = e.local();
        let steel = e.p.g.as_ref().is_some_and(|d| d.steel);
        let maya = e.maya();
        let p = &mut e.p;
        let stage = p.stage;
        let xy = p.dpi.get(stage).copied().unwrap_or_default();
        let g = p.g.is_some();
        let nstep =
            p.g.as_ref()
                .map_or(50, |d| if d.step != 0 { d.step as i32 } else { 100 });
        for (field, current, step, min, max) in [
            ("dx", xy[0] as i32, nstep, 100, 30000),
            ("dy", xy[1] as i32, 50, 100, 30000),
            ("debounce", p.debounce as i32, 1, 0, 15),
            ("angle", p.angle as i32, 1, -30, 30),
            ("ms", e.ms as i32, 1, 1, 65535),
            ("repeat", e.repeat as i32, 1, 1, 252),
            ("clicks", e.clicks as i32, 1, 2, 100),
            ("interval", e.interval as i32, 1, 1, 65535),
            ("lock", e.lock as i32, 50, 100, 30000),
        ] {
            if id == field {
                self.numeric(id, current);
                return;
            }
            if let Some(n) = num(id, field, current, step) {
                let v = n.clamp(min, max);
                match field {
                    "dx" => {
                        if steel {
                            p.g.as_mut().unwrap().send_dpi = true;
                        }
                        p.dpi[stage][0] = v as u16;
                        if !p.separate {
                            p.dpi[stage][1] = v as u16
                        }
                    }
                    "dy" => p.dpi[stage][1] = v as u16,
                    "angle" => p.angle = v as i8,
                    "debounce" => p.debounce = v as u8,
                    "ms" => e.ms = v as u32,
                    "repeat" => e.repeat = v as u8,
                    "clicks" => e.clicks = v as u8,
                    "interval" => e.interval = v as u16,
                    "lock" => e.lock = v as u16,
                    _ => (),
                }
                if matches!(field, "repeat" | "clicks" | "interval" | "lock") {
                    self.custom()
                }
                return;
            }
        }
        let (tag, x) = id.split_once(':').unwrap_or((id, "0"));
        let idx = x.parse::<usize>().unwrap_or(0);
        let colors = [
            ("Бирюзовый", 0x00a5ce_u32),
            ("Красный", 0xff0000),
            ("Зелёный", 0x00ff00),
            ("Синий", 0x0055ff),
            ("Фиолетовый", 0x9955ff),
            ("Розовый", 0xff39c0),
            ("Жёлтый", 0xffd600),
            ("Белый", 0xffffff),
            ("Свой цвет…", 0),
        ];
        match tag {
            "profile" => {
                let n = p.n;
                self.choices(
                    "prof",
                    (1..=3).map(|i| format!("Профиль {i}")).collect(),
                    n as usize - 1,
                )
            }
            "prof" => {
                if self.leave() {
                    self.load(idx as u8 + 1)
                }
            }
            "activate" => e.activate = !e.activate,
            "stage" => {
                let items = p
                    .dpi
                    .iter()
                    .enumerate()
                    .map(|(i, v)| format!("{}  ·  {} DPI", i + 1, v[0]))
                    .collect();
                self.choices("level", items, stage)
            }
            "level" => p.stage = idx,
            "plus" => {
                if p.dpi.len() < 6 {
                    p.stage = p.dpi.len();
                    p.dpi
                        .push([[400, 800, 1600, 3200, 6400, 12800][p.stage]; 2]);
                    p.colors[p.stage * 3..p.stage * 3 + 3].copy_from_slice(&[0, 170, 190])
                }
            }
            "minus" => {
                if p.dpi.len() > 1 {
                    p.dpi.pop();
                    p.stage = p.stage.min(p.dpi.len() - 1)
                }
            }
            "split" => {
                p.separate = !p.separate;
                if !p.separate {
                    for a in &mut p.dpi {
                        a[1] = a[0]
                    }
                }
            }
            "color" => self.choices("col", colors.iter().map(|a| a.0.into()).collect(), 99),
            "col" => {
                let b = &mut p.colors[stage * 3..stage * 3 + 3];
                if idx < 8 {
                    b.copy_from_slice(&colors[idx].1.to_be_bytes()[1..])
                } else {
                    choose_color(self.h, b)
                }
            }
            "rate" => {
                let rates = if let Some(d) = &p.g {
                    d.rates()
                } else {
                    rates(&self.r.maya)
                };
                let v = rates
                    .iter()
                    .map(|n| {
                        let mut t = p.clone();
                        t.rate = *n;
                        (format!("hz:{n}"), format!("{} Гц", t.hz()), *n == p.rate)
                    })
                    .collect();
                self.menu(v)
            }
            "hz" => p.rate = idx as u8,
            "lift" => {
                let selected = [135, 1, 2].iter().position(|v| *v == p.lift).unwrap_or(0);
                self.choices(
                    "height",
                    ["0,7 мм", "1 мм", "2 мм"].map(String::from).to_vec(),
                    selected,
                )
            }
            "height" => p.lift = [135, 1, 2][idx],
            "sleep" => {
                let selected = SLEEPS.iter().position(|v| *v == p.sleep).unwrap_or(0);
                self.choices("sl", SLEEP_NAMES.map(String::from).to_vec(), selected)
            }
            "sl" => p.sleep = SLEEPS[idx],
            "sync" => p.sync = !p.sync,
            "snap" => p.snap = !p.snap,
            "fast" => {
                p.fast = !p.fast;
                if !p.fast {
                    p.track = false
                }
            }
            "track" => p.track = !p.track,
            "reset" | "factory" => {
                let n = if tag == "factory" { 0 } else { p.n };
                if maya
                    && question(
                        self.h,
                        if n == 0 {
                            "Сбросить мышь и приёмник? Настройки профилей и макросы могут быть удалены."
                        } else {
                            "Вернуть настройки этого профиля по умолчанию?"
                        },
                    )
                {
                    self.work("Сброс…", move |r| {
                        Maya::open(&r)?.reset(n, r.link != "USB")
                    })
                }
            }
            "apply" => {
                if e.steps != e.initial {
                    e.fail("Сначала сохраните макрос или отмените правки.");
                    return;
                }
                let p = e.p.clone();
                let old = e.original.clone().unwrap();
                let activate = e.activate;
                if e.pending.is_empty() && old == p && (!activate || p.n == p.active) {
                    e.notice("Нет изменений.");
                    return;
                }
                if local_mode && p.keys!=old.keys && !question(self.h,"Сохранить назначения в Windows? Пока эта мышь выбрана и Mouse Battery запущена, они действуют на ВСЕ мыши вне программы. Для отмены нажмите «Сброс кнопок» и «Применить»."){return}
                if steel && (steel::changed(&old, &p) || p.rate != old.rate) {
                    let mut text =
                        "SteelSeries не возвращает текущие значения. Закройте GG.".to_string();
                    if steel::changed(&old, &p) {
                        text += &format!(
                            "\nЗаменить ВСЕ уровни DPI на {:?} (активный №{})?",
                            p.dpi.iter().map(|d| d[0]).collect::<Vec<_>>(),
                            p.stage + 1
                        );
                    }
                    if p.rate != old.rate {
                        text += &format!("\nУстановить {} Гц?", p.hz());
                    }
                    if !question(self.h, &text) {
                        return;
                    }
                }
                if local_mode
                    && !steel
                    && (p.dpi != old.dpi || p.rate != old.rate || p.stage != old.stage)
                {
                    let warning = if p.g.as_ref().is_some_and(|d| d.corsair) {
                        "Изменить профиль Corsair? Закройте iCUE. При смене частоты мышь может переподключиться."
                    } else {
                        "Изменить параметры сенсора? Закройте фирменную утилиту и не отключайте мышь до проверки."
                    };
                    if !question(self.h, warning) {
                        return;
                    }
                }
                if g&&!local_mode&&!question(self.h,"Применить настройки Logitech? Запись экспериментальная. Закройте G HUB, не отключайте мышь. Новый макрос занимает свободный сектор и не удаляется программой."){return}
                let mac = e.pending.clone();
                if mac.is_empty() && p.keys.iter().any(Vec::is_empty) {
                    e.fail("Сначала сохраните макрос.");
                    return;
                }
                if !mac.is_empty() && !p.keys.iter().any(Vec::is_empty) {
                    e.fail("Назначьте «Новый макрос» кнопке.");
                    return;
                }
                self.work(
                    "Записываю и проверяю изменения…",
                    move |r| {
                        if g {
                            local::save(&r, &old, &p, &mac)
                        } else {
                            Maya::open(&r)?.save(&old, &p, activate)
                        }
                    },
                )
            }
            "slot" | "bslot" => {
                let v = if tag == "slot" { e.slot } else { e.bindslot };
                self.choices(
                    if tag == "slot" { "slotset" } else { "bset" },
                    (1..=30).map(|i| format!("Макрос {i}")).collect(),
                    v as usize - 1,
                )
            }
            "slotset" => e.slot = idx as u8 + 1,
            "bset" => {
                e.bindslot = idx as u8 + 1;
                self.custom()
            }
            "insert" => {
                let items = e.inserts().into_iter().map(|v| v.0).collect();
                let n = e.insert;
                self.choices("insertset", items, n)
            }
            "insertset" => e.insert = idx,
            "delay" => {
                let n = e.delay;
                self.choices(
                    "delayset",
                    ["Реальные задержки", "Фиксированная, мс", "Без задержек"]
                        .map(String::from)
                        .to_vec(),
                    n as usize,
                )
            }
            "delayset" => e.delay = idx as u8,
            "keylist" | "chordkey" => {
                let v = keys()
                    .map(|k| item(&format!("send:{k}"), &key_name(k)))
                    .collect();
                self.menu(v)
            }
            "send" => {
                p.keys[e.custom] = if g {
                    vec![128, 2, 0, idx as u8]
                } else {
                    vec![4, e.modifiers, idx as u8]
                }
            }
            "binding" => p.keys[e.custom] = actions(g)[idx].1.clone(),
            "localEdit" if local_mode => {
                let data = p.keys[e.custom][1..].to_vec();
                if !e.dirty() || question(self.h, "Заменить черновик макроса?")
                {
                    e.pending.clear();
                    e.macro_loaded(Ok((1, data)));
                    e.notice("После сохранения назначьте «Новый макрос» нужной кнопке.")
                }
            }
            "gmacro" => p.keys[e.custom] = vec![],
            "chord" => self.chord(),
            "mod" => {
                e.modifiers ^= 1 << idx;
                self.chord()
            }
            "play" => {
                e.mode = (e.mode + 1) % 3;
                self.custom()
            }
            "bindmacro" => {
                p.keys[e.custom] = if e.mode == 0 {
                    vec![16, 0, e.bindslot, e.repeat]
                } else {
                    vec![16 + e.mode, 0, e.bindslot]
                }
            }
            "bindlock" => {
                let [a, b] = e.lock.to_be_bytes();
                p.keys[e.custom] = vec![7, 3, a, b, a, b]
            }
            "bindclick" => {
                p.keys[e.custom] =
                    vec![2, 1, 1, e.clicks, (e.interval >> 8) as u8, e.interval as u8]
            }
            "simplemacro" => p.keys[e.custom] = vec![16, 0, idx as u8, 1],
            "maclist" => {
                let v = (1..=30)
                    .map(|i| item(&format!("simplemacro:{i}"), &format!("Макрос {i}")))
                    .collect();
                self.menu(v)
            }
            _ if tag.starts_with("step") => e.index = tag[4..].parse().unwrap_or(0),
            _ if tag.starts_with("key") => {
                e.custom = tag[3..].parse().unwrap_or(0);
                e.modifiers = 0;
                let mut v = vec![item("keylist", "Клавиша    ›")];
                if local_mode && e.p.keys[e.custom].first() == Some(&254) {
                    v.push(item("localEdit", "Открыть макрос"))
                }
                if maya {
                    v.push(item("maclist", "Макрос    ›"))
                } else if e.macros() {
                    v.push(item("gmacro", "Новый макрос"))
                }
                for (i, (s, b)) in actions(g).into_iter().enumerate() {
                    if local_mode && i >= 5 {
                        continue;
                    }
                    v.push((format!("binding:{i}"), s, b == e.p.keys[e.custom]))
                }
                self.menu(v)
            }
            _ if tag.starts_with("extra") => {
                e.custom = tag[5..].parse().unwrap_or(0);
                e.modifiers = 0;
                match p.keys[e.custom].as_slice() {
                    [4, m, _] => e.modifiers = *m,
                    [16, 0, s, t] => {
                        e.bindslot = (*s).clamp(1, 30);
                        e.mode = 0;
                        e.repeat = (*t).clamp(1, 252)
                    }
                    [op @ 17..=18, 0, s] => {
                        e.bindslot = (*s).clamp(1, 30);
                        e.mode = *op - 16
                    }
                    [2, 1, 1, n, a, b] => {
                        e.clicks = (*n).clamp(2, 100);
                        e.interval = u16::from_be_bytes([*a, *b]).max(1)
                    }
                    [7, 3, a, b, ..] => e.lock = u16::from_be_bytes([*a, *b]).clamp(100, 30000),
                    _ => (),
                }
                self.custom()
            }
            _ => (),
        }
    }
}
#[repr(C)]
struct ColorDialog {
    size: u32,
    owner: HWND,
    instance: HWND,
    rgb: u32,
    custom: *mut u32,
    flags: u32,
    data: isize,
    hook: usize,
    template: *const u16,
}
#[link(name = "comdlg32")]
extern "system" {
    fn ChooseColorW(b: *mut ColorDialog) -> i32;
}
fn choose_color(h: HWND, b: &mut [u8]) {
    unsafe {
        let mut colors = [0u32; 16];
        let mut d = ColorDialog {
            size: size_of::<ColorDialog>() as u32,
            owner: h,
            rgb: u32::from_le_bytes([b[0], b[1], b[2], 0]),
            custom: colors.as_mut_ptr(),
            flags: 3,
            ..zeroed()
        };
        if ChooseColorW(&mut d) != 0 {
            b.copy_from_slice(&d.rgb.to_le_bytes()[..3])
        }
    }
}

#[test]
fn same_receiver_different_device() {
    let r = Reading {
        key: "one".into(),
        name: "Model A".into(),
        ..Default::default()
    };
    let mut e = Editor {
        key: r.key.clone(),
        source: r.clone(),
        ..Default::default()
    };
    e.loaded(local::read(&r));
    assert!(e.matches_device(&r) && e.local() && e.macros());
    let mut other = r.clone();
    other.name = "Model B".into();
    assert!(!e.matches_device(&other));
    e.recording = true;
    e.delay = 2;
    e.key_event(17, true);
    e.key_event(67, true);
    e.key_event(67, false);
    e.key_event(17, false);
    e.mouse_event(WM_MBUTTONDOWN, 0);
    e.mouse_event(WM_MBUTTONUP, 0);
    e.mouse_event(WM_MOUSEWHEEL, 120 << 16);
    e.stop();
    assert_eq!(
        e.steps,
        [(9, 1), (2, 6), (3, 6), (10, 1), (1, 4), (1, 0), (16, 1)]
    );
    assert_eq!(
        unpack(&local::macro_data(&e.steps).unwrap()[1..]).unwrap(),
        e.steps
    );
}
