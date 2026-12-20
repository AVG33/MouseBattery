use super::*;
use std::cell::RefCell;
use std::sync::mpsc::{channel, Receiver, Sender};
use system::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Compact,
    Studio,
    Device,
    Update,
    Pair,
}
use self::View::*;
pub type Rows = Vec<(String, String, bool)>;
pub fn item(id: &str, title: &str) -> (String, String, bool) {
    (id.into(), title.into(), false)
}
pub enum Event {
    List(Vec<Reading>),
    Profile(Res<Profile>),
    Macro(Res<(u8, Vec<u8>)>),
    Check(Res<Option<update::Asset>>),
    Downloaded(Res<Vec<u8>>),
    Installed(Res<()>),
}
pub type Hits = Vec<(i32, i32, i32, i32, String)>;
pub struct App {
    pub pairing: u8,
    pub preview: bool,
    pub h: HWND,
    pub popup: HWND,
    pub scale: f32,
    pub z: f32,
    pub view: View,
    pub back: Option<View>,
    pub hits: Hits,
    pub menu: Rows,
    pub scroll: usize,
    pub hover: String,
    pub down: String,
    pub row: i32,
    pub edit: String,
    pub input: String,
    pub init_input: bool,
    pub width: i32,
    pub height: i32,
    pub list: Vec<Reading>,
    pub r: Reading,
    pub selected: String,
    pub shape: bool,
    pub pin: bool,
    pub min: bool,
    pub startup: bool,
    pub full: bool,
    pub theme: u32,
    pub dark: bool,
    pub light: bool,
    pub place: i32,
    pub taskbar: u32,
    pub tx: Sender<Event>,
    pub rx: Receiver<Event>,
    pub polling: bool,
    pub next: Instant,
    pub signal: Handle,
    pub check: Instant,
    pub auto: bool,
    auto_install: bool,
    downloading: bool,
    staged: Option<Vec<u8>>,
    pub checking: bool,
    pub installing: bool,
    pub update: Option<update::Asset>,
    pub update_msg: String,
    pub busy: bool,
    pub editor: editor::Editor,
    pub device: device::Test,
    pub pending_open: bool,
    pub first: bool,
    pub last_tick: Instant,
}
impl App {
    fn new(h: HWND, popup: HWND, signal: Handle) -> Self {
        unsafe {
            let scale = GetDpiForWindow(h) as f32 / 96.;
            let theme = value("Theme", 0);
            let (tx, rx) = channel();
            Self {
                pairing: 0,
                preview: false,
                h,
                popup,
                scale,
                z: scale,
                view: Compact,
                back: None,
                hits: vec![],
                menu: vec![],
                scroll: 0,
                hover: String::new(),
                down: String::new(),
                row: -1,
                edit: String::new(),
                input: String::new(),
                init_input: false,
                width: 0,
                height: 0,
                list: vec![],
                r: Reading::missing(),
                selected: read(&key(), "Selected"),
                shape: value(shape_name(), 0) != 0,
                pin: value("NearClock", 1) != 0,
                min: value("StartMinimized", 1) != 0,
                startup: !read(RUN, PRODUCT).is_empty(),
                full: MOUSE && value("FullInterface", 0) != 0,
                theme,
                dark: dark(theme),
                light: light(),
                place: 0,
                taskbar: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
                tx,
                rx,
                polling: false,
                next: Instant::now(),
                signal,
                check: Instant::now() + Duration::from_secs(8),
                auto: value("AutoCheck", 1) != 0,
                auto_install: value("AutoInstall", 1) != 0,
                downloading: false,
                staged: None,
                checking: false,
                installing: false,
                update: None,
                update_msg: String::new(),
                busy: false,
                editor: Default::default(),
                device: Default::default(),
                pending_open: false,
                first: true,
                last_tick: Instant::now(),
            }
        }
    }
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.h) != 0 }
    }
    pub fn refresh(&self) {
        unsafe {
            InvalidateRect(self.h, null(), 0);
            InvalidateRect(self.popup, null(), 0);
        }
    }
    pub fn tray(&self, msg: &str) {
        if self.preview {
            return;
        }
        unsafe {
            let i = draw::badge(&self.r, self.shape, self.light);
            system::tray(self.h, self.pin, i, &self.r.summary(), msg, false);
            DestroyIcon(i);
        }
    }
    fn remove(&self) {
        system::tray(self.h, self.pin, null_mut(), "", "", true);
    }
    fn quit(&mut self, force: bool) {
        if !force && (self.installing || !self.leave()) {
            return;
        }
        self.remove();
        unsafe { PostQuitMessage(0) }
    }
    pub fn leave(&mut self) -> bool {
        if self.busy {
            info(self.h, "Дождитесь завершения операции с устройством.");
            return false;
        }
        self.editor.stop();
        !self.editor.dirty() || question(self.h, "Отменить несохранённые изменения?")
    }
    fn select(&mut self) {
        let r = if self.selected.is_empty() {
            self.list.first()
        } else {
            self.list.iter().find(|r| r.key == self.selected)
        }
        .cloned()
        .unwrap_or_else(Reading::missing);
        let changed = r.key != self.r.key
            || r.name != self.r.name
            || r.maya != self.r.maya
            || r.logi != self.r.logi;
        let redraw = self.r != r;
        self.r = r;
        if MOUSE && !self.preview && changed && !local::activate(&self.r) {
            self.tray("Не удалось включить локальные назначения")
        }
        if redraw {
            self.tray("")
        }
        if changed {
            self.hide_menu();
            self.edit.clear();
            self.down.clear()
        }
        if changed && self.view == Device {
            self.device.reset(&self.r)
        }
        if changed && self.view == Studio && self.visible() && !self.busy && !self.editor.dirty() {
            self.load(0)
        }
        if self.pending_open {
            self.pending_open = false;
            self.show(Studio)
        }
        self.first = false;
        if redraw || self.view == Pair {
            self.refresh()
        }
    }
    pub fn poll(&mut self) {
        if self.polling || self.busy {
            return;
        }
        self.polling = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(Event::List(hid::poll()));
        });
    }
    fn begin_install(&mut self, asset: update::Asset, bytes: Option<Vec<u8>>) {
        self.installing = true;
        self.update_msg = "Проверяем и устанавливаем…".into();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = bytes
                .map_or_else(|| update::download(&asset), Ok)
                .and_then(|b| update::apply(&asset, &b));
            let _ = tx.send(Event::Installed(result));
        });
        self.refresh();
    }
    fn auto_enabled(&self) -> bool {
        self.auto && self.auto_install && !self.preview
    }
    fn automatic_update(&mut self) {
        if self.update.is_none()
            || self.installing
            || self.downloading
            || self.checking
            || !idle(
                self.auto_enabled(),
                self.visible(),
                !self.menu.is_empty(),
                self.busy || self.pending_open || local::playing(),
                self.editor.dirty() || !self.edit.is_empty(),
            )
        {
            return;
        }
        let asset = self.update.as_ref().unwrap().clone();
        if let Some(bytes) = self.staged.take() {
            self.begin_install(asset, Some(bytes));
        } else {
            self.downloading = true;
            self.update_msg = format!("Скачиваем версию {}…", asset.version);
            let tx = self.tx.clone();
            thread::spawn(move || {
                let _ = tx.send(Event::Downloaded(update::download(&asset)));
            });
        }
    }
    fn update_failed(&mut self, e: String) {
        self.staged = None;
        self.update = None;
        self.check = Instant::now() + Duration::from_secs(3600);
        self.update_msg = e;
        if !self.visible() {
            self.tray("Не удалось обновить программу. Подробности в меню «Обновления».")
        }
    }
    fn updates(&mut self) {
        if self.installing || self.checking || self.downloading {
            return;
        }
        self.checking = true;
        self.update_msg = "Проверяем GitHub…".into();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(Event::Check(update::latest()));
        });
    }
    fn timer(&mut self) {
        unsafe {
            if WaitForSingleObject(self.signal.0, 0) == 0 {
                self.open()
            }
            while let Ok(ev) = self.rx.try_recv() {
                match ev {
                    Event::List(list) => {
                        self.polling = false;
                        if self.view == Pair && self.visible() {
                            let receiver = list
                                .iter()
                                .find(|r| original_maya(&r.maya) && r.link != "USB");
                            if receiver.is_none() {
                                self.pairing = 1
                            } else if self.pairing != 0 {
                                self.pairing = if receiver.unwrap().pct.is_some() {
                                    3
                                } else {
                                    2
                                }
                            }
                        }
                        self.next = Instant::now()
                            + Duration::from_secs(if self.view == Pair && self.visible() {
                                1
                            } else if MOUSE {
                                15
                            } else {
                                3
                            });
                        self.list = list;
                        self.select()
                    }
                    Event::Check(res) => {
                        self.checking = false;
                        self.check = Instant::now()
                            + Duration::from_secs(if res.is_err() { 3600 } else { 21600 });
                        match res {
                            Err(e) => self.update_msg = e,
                            Ok(asset) => {
                                if let Some(a) = &asset {
                                    if !self.auto_enabled()
                                        && self.view != Update
                                        && self.update.as_ref().map(|b| &b.version)
                                            != Some(&a.version)
                                    {
                                        self.tray(&format!(
                                            "Доступна версия {}. Нажмите для обновления.",
                                            a.version
                                        ))
                                    }
                                    self.update_msg = format!("Доступна версия {}", a.version)
                                } else {
                                    self.update_msg = "Установлена последняя версия".into()
                                }
                                self.staged = None;
                                self.update = asset;
                            }
                        }
                    }
                    Event::Downloaded(r) => {
                        self.downloading = false;
                        match r {
                            Ok(bytes) => {
                                if self.auto_enabled() {
                                    self.staged = Some(bytes);
                                    self.update_msg =
                                        "Готово к установке после закрытия окна.".into();
                                } else {
                                    self.update_msg = "Автоустановка отключена.".into();
                                }
                            }
                            Err(e) => self.update_failed(e),
                        }
                    }
                    Event::Installed(r) => {
                        self.installing = false;
                        match r {
                            Ok(()) => self.quit(true),
                            Err(e) => self.update_failed(e),
                        }
                    }
                    Event::Profile(r) => {
                        self.busy = false;
                        let ok = r.is_ok();
                        self.editor.loaded(r);
                        if ok && MOUSE && !self.preview && !local::activate(&self.r) {
                            self.editor.fail("Windows не включила назначения кнопок.")
                        }
                        self.hide_menu();
                        self.edit.clear();
                        if self.editor.key != self.r.key
                            && !self.editor.dirty()
                            && self.view == Studio
                        {
                            self.load(0)
                        }
                    }
                    Event::Macro(r) => {
                        self.busy = false;
                        self.editor.macro_loaded(r)
                    }
                }
                self.refresh()
            }
            self.automatic_update();
            if Instant::now() >= self.next {
                self.poll()
            }
            if self.auto && Instant::now() >= self.check {
                self.updates()
            }
            if self.last_tick.elapsed().as_millis() >= 500 {
                self.last_tick = Instant::now();
                if self.place < 10 {
                    self.place += 1;
                    if self.place == 1 || self.place == 5 {
                        self.tray("")
                    }
                    if pin(self.h, self.pin) {
                        self.place = 11
                    }
                    if self.place >= 10 {
                        self.refresh()
                    }
                }
                let l = light();
                if l != self.light {
                    self.light = l;
                    self.tray("")
                }
                let d = dark(self.theme);
                if d != self.dark {
                    self.dark = d;
                    self.refresh()
                }
                if self.view == Device && self.visible() {
                    self.device.tick();
                    self.refresh()
                }
            }
        }
    }
    pub fn hide_menu(&mut self) {
        unsafe {
            ShowWindow(self.popup, SW_HIDE);
        }
        self.menu.clear();
        self.row = -1;
    }
    pub fn hide(&mut self) {
        if self.installing {
            return;
        }
        self.hide_menu();
        self.editor.stop();
        self.device.register(null_mut());
        unsafe {
            ShowWindow(self.h, SW_HIDE);
        }
        self.pending_open = false;
        self.back = None;
    }
    fn open(&mut self) {
        if self.installing {
            return;
        }
        if self.full && self.first {
            self.pending_open = true;
            self.poll();
            return;
        }
        self.show(if self.full { Studio } else { Compact })
    }
    pub fn show(&mut self, v: View) {
        unsafe {
            if self.installing {
                return;
            }
            self.hide_menu();
            self.editor.stop();
            self.edit.clear();
            self.down.clear();
            self.hits.clear();
            self.hover.clear();
            let old = self.view;
            self.view = v;
            SetWindowLongPtrW(
                self.h,
                GWL_EXSTYLE,
                if v == Studio || v == Device {
                    WS_EX_APPWINDOW as isize
                } else {
                    WS_EX_TOOLWINDOW as isize
                },
            );
            if v == Device {
                self.device.reset(&self.r);
                self.device.register(self.h)
            } else {
                self.device.register(null_mut())
            }
            let (w, h) = match v {
                Compact => (396, if MOUSE { 374 } else { 320 }),
                Studio => (1064, 688),
                Device => (760, 504),
                Pair => (460, 358),
                Update => (392, 332),
            };
            let area = area();
            let aw = area.right - area.left;
            let ah = area.bottom - area.top;
            self.z = self
                .scale
                .min((aw - 12) as f32 / w as f32)
                .min((ah - 12) as f32 / h as f32);
            self.width = w;
            self.height = h;
            let pw = self.px(w);
            let ph = self.px(h);
            let r = self.px(32);
            let (x, y) = if v == Compact {
                (area.right - pw - 12, area.bottom - ph - 12)
            } else {
                (area.left + (aw - pw) / 2, area.top + (ah - ph) / 2)
            };
            SetWindowTextW(
                self.h,
                wide(&format!(
                    "{TITLE}{}",
                    match v {
                        Studio => "  •  Настройки мыши",
                        Device => "  •  Устройство",
                        Update => "  •  Обновления",
                        _ => "",
                    }
                ))
                .as_ptr(),
            );
            SetWindowRgn(self.h, CreateRoundRectRgn(0, 0, pw + 1, ph + 1, r, r), 0);
            if IsIconic(self.h) != 0 {
                ShowWindow(self.h, SW_RESTORE);
            }
            SetWindowPos(
                self.h,
                if v == Compact {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                },
                x,
                y,
                pw,
                ph,
                SWP_SHOWWINDOW,
            );
            SetForegroundWindow(self.h);
            SetFocus(self.h);
            if v == Studio
                && !self.busy
                && !self.editor.dirty()
                && (old != Studio
                    || self.editor.key != self.r.key
                    || self.editor.original.is_none())
            {
                self.load(0)
            }
            if v == Update && self.update.is_none() {
                self.updates()
            }
            if v != Update {
                self.poll()
            }
            self.refresh()
        }
    }
    pub fn px(&self, n: i32) -> i32 {
        (n as f32 * self.z).round() as i32
    }
    pub fn menu(&mut self, items: Rows) {
        unsafe {
            if items.is_empty() {
                return;
            }
            let mut pt = zeroed();
            GetCursorPos(&mut pt);
            let a = area();
            let w = self.px(268);
            let h = self.px(12 + items.len().min(12) as i32 * 34);
            let mut x = pt.x - self.px(18);
            let mut y = pt.y + 5;
            if self.hover == "theme" && self.visible() {
                x = pt.x - self.px(218);
                y += self.px(15)
            }
            if y + h > a.bottom {
                y = pt.y - h
            }
            self.scroll = 0;
            self.menu = items;
            self.row = -1;
            SetWindowRgn(
                self.popup,
                CreateRoundRectRgn(0, 0, w + 1, h + 1, self.px(22), self.px(22)),
                0,
            );
            SetWindowPos(
                self.popup,
                HWND_TOPMOST,
                x.clamp(a.left, (a.right - w).max(a.left)),
                y.max(a.top),
                w,
                h,
                SWP_SHOWWINDOW,
            );
            SetForegroundWindow(self.popup);
            SetFocus(self.popup);
            self.refresh()
        }
    }
    fn traymenu(&mut self) {
        let mut v = if MOUSE {
            vec![
                ("compact".into(), "Компактный интерфейс".into(), !self.full),
                ("studio".into(), "Полный интерфейс".into(), self.full),
                item("device", "Устройство и тест кнопок"),
                item("choose", "Выбрать мышь         ›"),
                item("poll", "Обновить заряд"),
            ]
        } else {
            vec![item("compact", "Показать заряд")]
        };
        v.push((
            "shape".into(),
            if MOUSE {
                "Значок мыши вместо цифр"
            } else {
                "Значок геймпада вместо цифр"
            }
            .into(),
            self.shape,
        ));
        v.extend([
            item("theme", "Тема                                ›"),
            item(
                "updates",
                if self.update.is_some() {
                    "● Доступно обновление"
                } else {
                    "Обновления…"
                },
            ),
            ("pin".into(), "Показывать возле часов".into(), self.pin),
            ("min".into(), "Запускать свёрнутой".into(), self.min),
            ("startup".into(), "Запуск с Windows".into(), self.startup),
        ]);
        if self.place == 10 {
            v.push(item("taskbar", "Параметры панели задач…"))
        }
        if MOUSE && local::configured(&self.r) {
            v.insert(
                4,
                (
                    "localToggle".into(),
                    "Назначения Windows".into(),
                    value("LocalButtons", 1) != 0,
                ),
            );
        }
        v.push(item("quit", "Выйти"));
        self.menu(v)
    }
    fn compact(&self, c: &mut Canvas) {
        let r = &self.r;
        let col = if r.charge || r.pct == Some(100) {
            c.green
        } else if r.pct.is_some_and(|p| p < 20) || r.status.contains("Ошибка") {
            c.red
        } else if r.pct.is_none() {
            c.muted
        } else {
            c.ac
        };
        c.device(
            if MOUSE {
                r.pct.is_some()
            } else {
                !r.link.is_empty()
            },
            184,
            47,
            192,
            122,
        );
        let n = r.name.chars().count() as i32;
        c.text(
            &r.name,
            24,
            28,
            if MOUSE { 167 } else { 107 },
            if MOUSE && n > 14 { 14 } else { 19 },
            c.text,
            true,
        );
        if !r.link.is_empty() {
            let w = match r.link.as_str() {
                "USB" => 64,
                "Bluetooth" => 96,
                _ => 86,
            };
            let x = if MOUSE { 293 - w } else { 132 };
            c.rect(x, 16, w, 25, 12, c.tint);
            c.rect(x + 10, 25, 7, 7, 4, c.ac);
            c.text(&r.link, x + 24, 28, w - 25, 13, c.ac, true)
        }
        c.symbol("theme", if c.dark { "☼" } else { "☾" }, 321, 28);
        if self.update.is_some() {
            c.rect(328, 15, 7, 7, 4, c.ac)
        }
        c.symbol("hide", "×", 361, 28);
        if let Some(p) = r.pct {
            c.text(&p.to_string(), 21, 92, 115, 64, c.text, true);
            c.text(
                "%",
                if p == 100 {
                    133
                } else if p >= 10 {
                    100
                } else {
                    64
                },
                102,
                51,
                32,
                c.muted,
                true,
            )
        } else {
            c.text("—", 24, 90, 120, 54, c.muted, true)
        }
        if r.charge {
            c.text("ϟ", 25, 141, 20, 22, col, true)
        } else {
            c.rect(26, 136, 10, 10, 5, col)
        }
        c.text(
            &r.status,
            46,
            140,
            200,
            if r.status.chars().count() > 19 {
                13
            } else {
                15
            },
            col,
            true,
        );
        c.rect(24, 172, 348, 10, 5, c.line);
        if let Some(p) = r.pct.filter(|p| *p > 0) {
            c.rect(24, 172, (348 * p as i32 / 100).max(10), 10, 5, col)
        }
        c.rect(24, 201, 348, 1, 0, c.line);
        for (i, (id, text, val)) in [
            ("pin", "Показывать возле часов", self.pin),
            ("min", "Запускать свёрнутой", self.min),
            ("startup", "Запуск с Windows", self.startup),
        ]
        .iter()
        .enumerate()
        {
            c.switch(id, text, 24, 225 + i as i32 * 35, 260, *val, true)
        }
        if self.place == 10 {
            c.text("Настроить…", 286, 225, 95, 13, c.ac, true);
            c.hit("taskbar", 286, 210, 95, 29)
        }
        c.text(
            "Выйти",
            331,
            295,
            54,
            14,
            if c.hot == "quit" { c.red } else { c.muted },
            true,
        );
        c.hit("quit", 323, 280, 61, 28);
        if MOUSE {
            c.button("studio", "Полный интерфейс", 24, 319, 348, 39, true)
        }
    }
    fn render(&self, c: &mut Canvas, popup: bool) {
        if popup {
            c.clear(c.card);
            for (i, (_, s, on)) in self.menu.iter().enumerate().skip(self.scroll).take(12) {
                let y = 6 + (i - self.scroll) as i32 * 34;
                if *on || self.row == i as i32 {
                    c.rect(6, y, 256, 33, 8, if *on { c.tint } else { c.field })
                }
                if *on {
                    c.text("✓", 15, y + 16, 23, 16, c.ac, true)
                }
                c.text(s, 39, y + 16, 216, 13, if *on { c.ac } else { c.text }, *on)
            }
            if self.menu.len() > 12 {
                c.rect(
                    263,
                    6 + (self.scroll * 363 / (self.menu.len() - 12)) as i32,
                    3,
                    44,
                    2,
                    c.ac,
                )
            }
            return;
        }
        c.clear(c.bg);
        c.rect(0, 0, self.width, self.height, 16, c.line);
        c.rect(1, 1, self.width - 2, self.height - 2, 15, c.bg);
        match self.view {
            Compact => self.compact(c),
            Device => self.device.draw(c, &self.r),
            Studio => self.draw_editor(c),
            Pair => {
                c.text("Сопряжение Maya X", 24, 32, 410, 20, c.text, true);
                for(i,s)in ["1. Извлеките приёмник из USB-порта.","2. Удерживайте левую, среднюю и правую кнопки 3 секунды, пока не замигает индикатор.","3. Вставьте приёмник и поднесите к нему включённую мышь."].iter().enumerate(){c.label(s,24,58+i as i32*61,412,60,15,c.text,false,false)}
                c.label(
                    [
                        "Ожидание отключения приёмника…",
                        "Приёмник извлечён. Выполните шаги 2 и 3.",
                        "Приёмник подключён. Ожидание мыши…",
                        "Связь с Maya X подтверждена.",
                    ][self.pairing as usize],
                    24,
                    244,
                    410,
                    47,
                    14,
                    c.ac,
                    true,
                    false,
                );
                c.button("back", "Закрыть", 307, 303, 129, 36, true)
            }
            Update => {
                c.text("Обновления", 22, 29, 340, 21, c.text, true);
                c.text(
                    &format!("{TITLE}   ·   {}", update::VERSION),
                    23,
                    56,
                    340,
                    13,
                    c.muted,
                    false,
                );
                c.rect(22, 78, 348, 78, 12, c.card);
                c.label(&self.update_msg, 36, 81, 320, 43, 14, c.ac, true, false);
                c.text(
                    &format!("github.com/AVG33/{PRODUCT}"),
                    36,
                    136,
                    320,
                    12,
                    c.muted,
                    false,
                );
                c.switch(
                    "auto",
                    "Проверять каждые 6 часов",
                    24,
                    179,
                    340,
                    self.auto,
                    true,
                );
                c.switch(
                    "autoinstall",
                    "Скачивать и устанавливать автоматически",
                    24,
                    214,
                    348,
                    self.auto_install,
                    true,
                );
                c.label(
                    if !self.auto {
                        "Фоновая проверка отключена."
                    } else if !self.auto_install {
                        "Программа уведомит о новой версии."
                    } else if self.editor.dirty() {
                        "Сохраните изменения перед обновлением."
                    } else {
                        "Установка в трее после закрытия окна."
                    },
                    24,
                    232,
                    348,
                    32,
                    12,
                    c.muted,
                    false,
                    false,
                );
                c.button("back", "Закрыть", 22, 273, 112, 39, false);
                c.button(
                    if self.installing || self.checking || self.downloading {
                        ""
                    } else {
                        "upgrade"
                    },
                    &self
                        .update
                        .as_ref()
                        .map(|a| format!("Обновить до {}", a.version))
                        .unwrap_or_else(|| "Проверить ещё раз".into()),
                    144,
                    273,
                    226,
                    39,
                    true,
                );
            }
        }
        if !self.edit.is_empty() {
            let x = self.width / 2 - 160;
            let y = self.height / 2 - 65;
            c.panel(x, y, 320, 130);
            c.text(
                "Введите значение  ·  Enter / Esc",
                x + 18,
                y + 28,
                285,
                14,
                c.muted,
                true,
            );
            c.rect(x + 18, y + 51, 284, 52, 10, c.field);
            c.label(
                &format!("{}│", self.input),
                x + 20,
                y + 52,
                280,
                50,
                21,
                c.ac,
                true,
                true,
            )
        }
    }
    fn paint(&mut self, h: HWND) {
        unsafe {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut rect = zeroed();
            GetClientRect(h, &mut rect);
            static GD: std::sync::Once = std::sync::Once::new();
            GD.call_once(draw::init);
            let mem = CreateCompatibleDC(dc);
            let bmp = CreateCompatibleBitmap(dc, rect.right, rect.bottom);
            let prev = SelectObject(mem, bmp);
            {
                let mut c = Canvas::new(mem, self.z, self.dark, self.hover.clone());
                self.render(&mut c, h == self.popup);
                if h == self.h {
                    self.hits = std::mem::take(&mut c.hits)
                }
            }
            BitBlt(dc, 0, 0, rect.right, rect.bottom, mem, 0, 0, SRCCOPY);
            SelectObject(mem, prev);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(h, &ps);
        }
    }
    pub fn numeric(&mut self, id: &str, v: i32) {
        self.edit = id.into();
        self.input = v.to_string();
        self.init_input = true
    }
    pub fn action(&mut self, id: &str) {
        if self.installing {
            return;
        }
        if self.busy && matches!(id, "choose" | "updates" | "studio" | "compact" | "device") {
            return;
        }
        if self.editor.recording && id != "record" && id != "capture" {
            self.editor.stop()
        }
        match id {
            "" => (),
            "localToggle" if !self.preview && MOUSE => {
                if !store("LocalButtons", u32::from(value("LocalButtons", 1) == 0))
                    || !local::activate(&self.r)
                {
                    info(self.h, "Не удалось изменить режим кнопок Windows.")
                }
            }
            "quit" => self.quit(false),
            "hide" => self.hide(),
            "minimize" => unsafe {
                ShowWindow(self.h, SW_MINIMIZE);
            },
            "back" => {
                if let Some(view) = self.back.take() {
                    self.show(view)
                } else {
                    self.hide()
                }
            }
            "studio" | "compact" => {
                self.full = id == "studio";
                store("FullInterface", self.full as _);
                self.open()
            }
            "device" => self.show(Device),
            "poll" => self.poll(),
            "choose" => {
                let mut list = vec![(
                    "select:".into(),
                    "Автоматически".into(),
                    self.selected.is_empty(),
                )];
                for r in &self.list {
                    list.push((
                        format!("select:{}", r.key),
                        format!("{} · {}", r.name, r.link),
                        r.key == self.selected,
                    ))
                }
                self.menu(list)
            }
            _ if id.starts_with("select:") => {
                if self.leave() {
                    self.editor = Default::default();
                    self.selected = id[7..].into();
                    write(&key(), "Selected", &self.selected);
                    self.select();
                    if self.visible() && self.view == Studio && !self.busy {
                        self.load(0)
                    }
                    self.poll()
                }
            }
            "theme" => self.menu(vec![
                ("t0".into(), "▣   Как в Windows".into(), self.theme == 0),
                ("t1".into(), "☼   Светлая".into(), self.theme == 1),
                ("t2".into(), "☾   Тёмная".into(), self.theme == 2),
                item("updates", "↓    Обновления"),
            ]),
            "t0" | "t1" | "t2" => {
                self.theme = (id.as_bytes()[1] - 48) as u32;
                store("Theme", self.theme);
                self.dark = dark(self.theme)
            }
            "pin" => {
                self.remove();
                self.pin = !self.pin;
                store("NearClock", self.pin as _);
                self.place = 0;
                self.tray("")
            }
            "shape" => {
                self.shape = !self.shape;
                store(shape_name(), self.shape as _);
                self.tray("")
            }
            "min" => {
                self.min = !self.min;
                store("StartMinimized", self.min as _);
                if self.startup {
                    startup(true, self.min);
                }
            }
            "startup" => {
                if startup(!self.startup, self.min) {
                    self.startup = !self.startup
                } else {
                    info(self.h, "Не удалось изменить автозапуск.")
                }
            }
            "taskbar" => unsafe {
                ShellExecuteW(
                    self.h,
                    null(),
                    wide("ms-settings:taskbar").as_ptr(),
                    null(),
                    null(),
                    1,
                );
            },
            "updates" => {
                if self.view != Update {
                    self.back = self.visible().then_some(self.view)
                }
                self.show(Update)
            }
            "auto" | "autoinstall" => {
                let (name, val) = if id == "auto" {
                    ("AutoCheck", !self.auto)
                } else {
                    ("AutoInstall", !self.auto_install)
                };
                if !store(name, val as u32) {
                    self.update_msg = "Не удалось сохранить настройку.".into();
                } else {
                    if id == "auto" {
                        self.auto = val;
                    } else {
                        self.auto_install = val;
                    }
                    if !self.auto_enabled() && self.staged.take().is_some() {
                        self.update_msg = "Обновление доступно по кнопке.".into();
                    }
                }
            }
            "upgrade" => {
                if self.downloading || self.checking {
                    return;
                }
                if let Some(a) = self.update.clone() {
                    if self.leave() {
                        let bytes = self.staged.take();
                        self.begin_install(a, bytes);
                    }
                } else {
                    self.updates()
                }
            }
            _ if self.view == Device => self.device_action(id),
            _ if self.view == Studio => self.edit_action(id),
            _ => (),
        }
        self.refresh()
    }
}
fn shape_name() -> &'static str {
    if MOUSE {
        "ShowMouse"
    } else {
        "ShowGamepad"
    }
}
unsafe fn area() -> RECT {
    let mut p = zeroed();
    GetCursorPos(&mut p);
    let mut m: MONITORINFO = zeroed();
    m.cbSize = size_of::<MONITORINFO>() as _;
    GetMonitorInfoW(MonitorFromPoint(p, 2), &mut m);
    m.rcWork
}

thread_local! {static STATE:RefCell<Option<App>>=const{RefCell::new(None)};}
impl App {
    fn choose_row(&mut self) {
        let id = self.menu.get(self.row as usize).map(|v| v.0.clone());
        self.hide_menu();
        if self.visible() {
            unsafe {
                SetForegroundWindow(self.h);
                SetFocus(self.h);
            }
        }
        if let Some(action) = id {
            self.action(&action)
        }
    }
    fn msg(&mut self, h: HWND, m: u32, w: usize, l: isize) -> Option<isize> {
        unsafe {
            let pop = h == self.popup;
            let x = ((l as i16) as f32 / self.z) as i32;
            let y = (((l >> 16) as i16) as f32 / self.z) as i32;
            let hit = || {
                self.hits
                    .iter()
                    .rev()
                    .find(|(a, b, c, d, _)| x >= *a && x < a + c && y >= *b && y < b + d)
                    .map(|r| r.4.clone())
                    .unwrap_or_default()
            };
            if m == self.taskbar {
                self.tray("");
                self.place = 0;
                return Some(0);
            }
            match m {
                WM_TIMER => self.timer(),
                WM_PAINT => self.paint(h),
                WM_CLOSE if self.preview => self.quit(true),
                WM_CLOSE => {
                    if pop {
                        self.hide_menu()
                    } else {
                        self.hide()
                    }
                }
                WM_INPUT if self.view == Device => {
                    self.device.input(l);
                    return None;
                }
                WM_KILLFOCUS if pop => self.hide_menu(),
                WM_ACTIVATEAPP if w == 0 => {
                    self.editor.stop();
                    self.hide_menu();
                }
                _ if m == WM_APP + 257 => match l as u32 {
                    WM_LBUTTONUP => {
                        self.hide_menu();
                        if self.visible() && IsIconic(self.h) == 0 {
                            self.hide()
                        } else {
                            self.open()
                        }
                    }
                    WM_RBUTTONUP => self.traymenu(),
                    0x405 => self.action("updates"),
                    _ => (),
                },
                WM_MOUSEWHEEL if pop => {
                    let step = if (w >> 16) as i16 > 0 { -3 } else { 3 };
                    self.scroll = (self.scroll as i32 + step)
                        .clamp(0, self.menu.len().saturating_sub(12) as i32)
                        as usize;
                    self.row = -1;
                    self.refresh()
                }
                WM_MOUSEMOVE | WM_LBUTTONUP if pop => {
                    let row = if y < 6 {
                        -1
                    } else {
                        (y - 6) / 34 + self.scroll as i32
                    };
                    if row != self.row {
                        self.row = row;
                        self.refresh()
                    }
                    if m == WM_LBUTTONUP {
                        self.choose_row()
                    }
                }
                WM_LBUTTONDOWN if pop => (),
                WM_KEYDOWN if pop => match w {
                    27 => self.hide_menu(),
                    13 => self.choose_row(),
                    38 | 40 => {
                        self.row = (self.row + if w == 38 { -1 } else { 1 })
                            .clamp(0, self.menu.len().saturating_sub(1) as i32);
                        self.scroll = self
                            .scroll
                            .min(self.row as usize)
                            .max((self.row as usize).saturating_sub(11));
                        self.refresh()
                    }
                    _ => (),
                },
                WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP if self.editor.recording => {
                    self.editor
                        .key_event(w as u32, m == WM_KEYDOWN || m == WM_SYSKEYDOWN);
                    self.refresh()
                }
                WM_KEYDOWN | WM_SYSKEYDOWN if !self.edit.is_empty() => {
                    if w == 27 {
                        self.edit.clear()
                    } else if w == 13 {
                        if let Ok(v) = self.input.parse::<i32>() {
                            let id = std::mem::take(&mut self.edit);
                            self.action(&format!("num:{id}:{v}"))
                        }
                    } else if w == 8 {
                        self.input.pop();
                        self.init_input = false;
                    } else if (48..=57).contains(&w)
                        || (96..=105).contains(&w)
                        || w == 189
                        || w == 109
                    {
                        if self.init_input {
                            self.input.clear();
                            self.init_input = false
                        }
                        if self.input.len() < 7 {
                            self.input.push(if w == 189 || w == 109 {
                                '-'
                            } else {
                                (if w >= 96 { w - 48 } else { w }) as u8 as char
                            })
                        }
                    }
                    self.refresh()
                }
                WM_KEYDOWN if w == 27 => {
                    if matches!(self.view, Update | Pair) {
                        self.action("back")
                    } else {
                        self.hide()
                    }
                }
                WM_KEYDOWN if w == 93 || w == 121 && GetKeyState(16) < 0 => self.traymenu(),
                WM_MOUSEMOVE => {
                    let target = hit();
                    if self.hover != target {
                        self.hover = target;
                        self.refresh()
                    }
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if self.hover.is_empty() {
                            IDC_ARROW
                        } else {
                            IDC_HAND
                        },
                    ));
                    if self.down == "slider" && w & 1 != 0 {
                        self.slider(x)
                    }
                }
                WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN
                | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP | WM_MOUSEWHEEL
                    if self.editor.recording
                        && (hit() == "capture"
                            || self.editor.mask != 0
                            || m == WM_MOUSEWHEEL && self.hover == "capture") =>
                {
                    self.editor.mouse_event(m, w);
                    self.refresh()
                }
                WM_MOUSEWHEEL if self.view == Studio => {
                    self.editor.scroll((w >> 16) as i16 > 0);
                    self.refresh()
                }
                WM_LBUTTONDOWN => {
                    if !self.edit.is_empty() {
                        self.edit.clear();
                        self.refresh();
                        return Some(0);
                    }
                    self.down = hit();
                    if self.down.is_empty() && y < 90 {
                        ReleaseCapture();
                        PostMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as _, 0);
                    } else if self.down == "slider" {
                        self.slider(x);
                        SetCapture(h);
                    }
                }
                WM_LBUTTONUP => {
                    let id = hit();
                    if self.down == "slider" {
                        ReleaseCapture();
                    }
                    let down = std::mem::take(&mut self.down);
                    if id == down && !id.is_empty() {
                        self.action(&id)
                    }
                }
                WM_RBUTTONUP => self.traymenu(),
                WM_ENDSESSION if w != 0 => self.quit(true),
                _ => return None,
            }
            Some(0)
        }
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    if m == WM_ERASEBKGND {
        return 1;
    }
    let v = STATE.with(|s| s.try_borrow_mut().ok()?.as_mut()?.msg(h, m, w, l));
    v.unwrap_or_else(|| DefWindowProcW(h, m, w, l))
}
pub fn run(args: Vec<String>) {
    unsafe {
        SetProcessDPIAware();
        let _ = windows_sys::Win32::System::Com::CoInitializeEx(null(), 2);
        let preview = args.iter().any(|a| a == "--preview");
        let tray_only = args.iter().any(|a| a == "--tray");
        let handoff = args.get(2).is_some_and(|s| s == "--handoff") && args.len() == 4 && tray_only;
        let event_name = wide(&format!(r"Local\{PRODUCT}.Reveal.v1"));
        let signal = Handle(CreateEventW(
            null(),
            0,
            0,
            if preview { null() } else { event_name.as_ptr() },
        ));
        let first = GetLastError() != 183;
        if signal.0.is_null() || first && handoff {
            return;
        }
        if !first && !handoff {
            if !tray_only {
                SetEvent(signal.0);
            }
            return;
        }
        let module = GetModuleHandleW(null());
        let cls = wide(&format!("{PRODUCT}.Rust"));
        let wc = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(proc),
            hInstance: module,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(module, 1 as _),
            lpszClassName: cls.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let create = |extra| {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | extra,
                cls.as_ptr(),
                wide(TITLE).as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                module,
                null(),
            )
        };
        let h = create(0);
        let popup = create(WS_EX_TOPMOST);
        if h.is_null() || popup.is_null() {
            return;
        }
        let mut app = App::new(h, popup, signal);
        if handoff && !update::accept(&args[3]) {
            return;
        }
        if preview {
            app.place = 11;
            app.auto = false;
            app.preview = true
        } else {
            app.tray(if handoff {
                "Обновление установлено"
            } else {
                ""
            });
        }
        app.poll();
        let settings = MOUSE && args.iter().any(|x| x == "--settings");
        let show = !tray_only && (args.iter().any(|a| a == "--show") || !app.min);
        STATE.with(|s| {
            *s.borrow_mut() = Some(app);
            let mut b = s.borrow_mut();
            let a = b.as_mut().unwrap();
            if settings {
                a.pending_open = true
            } else if show {
                a.open()
            }
        });
        SetTimer(h, 1, 120, None);
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        STATE.with(|s| {
            if let Some(a) = s.borrow_mut().take() {
                a.remove()
            }
        });
        local::activate(&Reading::missing());
        for _ in 0..20 {
            if !local::playing() {
                break;
            }
            wait(10)
        }
        DestroyWindow(popup);
        DestroyWindow(h);
    }
}
fn idle(enabled: bool, visible: bool, menu: bool, busy: bool, dirty: bool) -> bool {
    enabled && !visible && !menu && !busy && !dirty
}
#[test]
fn automatic_update_guards() {
    for mask in 0..32 {
        assert_eq!(
            idle(
                mask & 1 != 0,
                mask & 2 != 0,
                mask & 4 != 0,
                mask & 8 != 0,
                mask & 16 != 0
            ),
            mask == 1
        );
    }
}
