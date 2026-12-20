use super::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

// Only applied after explicit confirmation. WH_MOUSE_LL has no source handle:
// bindings apply to the entire desktop while this profile is selected.
fn id(r: &Reading) -> String {
    format!("Buttons-v1-{}-{}", r.key, r.name)
}
pub fn use_windows(r: &Reading) -> bool {
    system::value(&format!("Windows-{}", id(r)), 0) != 0
}
pub fn toggle_mode(r: &Reading) -> bool {
    system::store(&format!("Windows-{}", id(r)), u32::from(!use_windows(r)))
}
pub fn defaults() -> Vec<Vec<u8>> {
    (0..5).map(|i| vec![128, 1, 0, 1 << i]).collect()
}
fn vk(k: u8) -> Option<u16> {
    (8..=254)
        .find(|&v| editor::hidkey(v) == Some(k))
        .map(|v| v as u16)
}
pub fn macro_data(steps: &[(u8, u32)]) -> Res<Vec<u8>> {
    ensure(
        !steps.is_empty() && steps.len() <= 96,
        "Нужно от 1 до 96 событий",
    )?;
    let mut total = 0u64;
    let mut any = false;
    for &(op, n) in steps {
        match op {
            1 if n <= 31 => any |= n != 0,
            16 if matches!(n, 1 | 255) => any = true,
            2 | 3 if n < 224 && vk(n as u8).is_some() => any = true,
            9 | 10 if n <= 128 && n.is_power_of_two() => (),
            32..=35 => total += n as u64,
            _ => return Err("Недопустимый шаг макроса".into()),
        }
    }
    ensure(
        any && total <= 15000,
        "Добавьте нажатия. Сумма пауз до 15 секунд.",
    )?;
    let mut b = vec![254];
    b.extend(pack(steps)?);
    Ok(b)
}
fn valid(keys: &[Vec<u8>]) -> bool {
    keys.len() == 5
        && keys[0] == [128, 1, 0, 1]
        && keys.iter().all(|k| match k.as_slice() {
            [128, 1, 0, 1 | 2 | 4 | 8 | 16] => true,
            [128, 2, 0, x] => vk(*x).is_some(),
            [254, data @ ..] => unpack(data).and_then(|v| macro_data(&v)).is_ok(),
            _ => false,
        })
}
fn load(r: &Reading) -> Res<Vec<Vec<u8>>> {
    let s = system::read(&system::key(), &id(r));
    if s.is_empty() {
        return Ok(defaults());
    }
    let keys: Vec<Vec<u8>> = serde_json::from_str(&s).map_err(|_| "Неверный профиль кнопок")?;
    ensure(valid(&keys), "Повреждены назначения кнопок")?;
    Ok(keys)
}
pub fn read(r: &Reading) -> Res<Profile> {
    ensure(!r.key.is_empty(), "Подключите мышь")?;
    let mut p = if r.logi.is_some() {
        logi::read(r).unwrap_or_default()
    } else {
        razer::read(r)
            .or_else(|| corsair::read(r))
            .or_else(|| pulsar::read(r))
            .or_else(|| steel::draft(r))
            .unwrap_or_default()
    };
    if p.keys.is_empty() || r.logi.is_some() && (use_windows(r) || configured(r)) {
        let d = p.g.get_or_insert_with(Default::default);
        d.native_macro = d.macro_ok;
        d.local = true;
        d.macro_ok = true;
        p.keys = load(r)?;
    }
    Ok(p)
}
pub fn save(r: &Reading, old: &Profile, p: &Profile, mac: &[u8]) -> Res<Profile> {
    let d = old.g.as_ref().ok_or("Нет профиля")?;
    if !d.local {
        return logi::save(r, old, p, mac);
    }
    let mut new = p.clone();
    for k in &mut new.keys {
        if k.is_empty() {
            *k = mac.to_vec()
        }
    }
    ensure(valid(&new.keys), "Проверьте назначение макроса")?;
    let raw = serde_json::to_string(&new.keys).map_err(|e| e.to_string())?;
    ensure(
        raw.len() < 2048,
        "Слишком много событий. Сократите макросы.",
    )?;
    ensure(load(r)? == old.keys, "Перечитайте настройки кнопок")?;
    if d.steel {
        steel::save(r, old, p)?;
        new.g.as_mut().unwrap().send_dpi = false;
    } else if d.pulsar != 0 && (old.rate != p.rate || old.dpi != p.dpi || old.stage != p.stage) {
        pulsar::save(r, old, p)?;
    } else if old.rate != p.rate || old.dpi != p.dpi {
        if d.corsair {
            corsair::save(r, old, p)?
        } else if !d.path.is_empty() {
            razer::save(r, old, p)?
        } else if r.logi.is_some() {
            let mut base = old.clone();
            base.keys.clear();
            let g = base.g.as_mut().unwrap();
            g.local = false;
            g.macro_ok = g.native_macro;
            g.native_macro = false;
            if !g.page.is_empty() {
                base.keys = g.page[32..]
                    .chunks_exact(4)
                    .take(g.desc[5].min(6) as usize)
                    .map(|k| k.to_vec())
                    .collect();
            }
            let mut target = base.clone();
            target.rate = p.rate;
            target.dpi = p.dpi.clone();
            logi::save(r, &base, &target, &[])?;
        } else {
            return Err("Команды сенсора недоступны".into());
        }
    }
    if old.keys != new.keys {
        ensure(
            system::write(&system::key(), &id(r), &raw) && load(r)? == new.keys,
            "Профиль кнопок не сохранён",
        )?;
    }
    Ok(new)
}
#[derive(Default)]
struct State {
    hook: usize,
    keys: Vec<Vec<u8>>,
    pressed: u8,
}
thread_local! {static ACTIVE:RefCell<State>=RefCell::new(State::default());}
static RUNNING: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicUsize = AtomicUsize::new(0);
pub fn configured(r: &Reading) -> bool {
    !r.key.is_empty() && r.maya.is_empty() && load(r).is_ok_and(|v| v != defaults())
}
pub fn activate(r: &Reading) -> bool {
    let keys = if r.key.is_empty() || !r.maya.is_empty() || system::value("LocalButtons", 1) == 0 {
        vec![]
    } else {
        load(r).unwrap_or_default()
    };
    ACTIVE.with(|s| unsafe {
        let mut a = s.borrow_mut();
        if a.keys == keys {
            return true;
        }
        GENERATION.fetch_add(1, SeqCst);
        if a.hook != 0 {
            UnhookWindowsHookEx(a.hook as _);
        }
        *a = State::default();
        if keys.is_empty() || keys == defaults() {
            return true;
        }
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), GetModuleHandleW(null()), 0);
        if h.is_null() {
            return false;
        }
        a.hook = h as usize;
        a.keys = keys;
        true
    })
}
unsafe extern "system" fn mouse(code: i32, w: usize, l: isize) -> isize {
    if code == 0
        && l != 0
        && matches!(
            w as u32,
            WM_RBUTTONDOWN
                | WM_RBUTTONUP
                | WM_MBUTTONDOWN
                | WM_MBUTTONUP
                | WM_XBUTTONDOWN
                | WM_XBUTTONUP
        )
    {
        let event = &*(l as *const MSLLHOOKSTRUCT);
        if event.flags & LLMHF_INJECTED == 0 {
            let i = match w as u32 {
                WM_RBUTTONDOWN | WM_RBUTTONUP => 1,
                WM_MBUTTONDOWN | WM_MBUTTONUP => 2,
                _ => {
                    if event.mouseData >> 16 == 1 {
                        3
                    } else {
                        4
                    }
                }
            };
            let down = matches!(w as u32, WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN);
            let block = ACTIVE.with(|s| {
                let Ok(mut a) = s.try_borrow_mut() else {
                    return false;
                };
                if !down {
                    let b = a.pressed & (1 << i) != 0;
                    a.pressed &= !(1 << i);
                    return b;
                }
                let Some(k) = a.keys.get(i) else { return false };
                if k.as_slice() == [128, 1, 0, 1 << i] {
                    return false;
                }
                let target = WindowFromPoint(event.pt);
                let mut target_pid = 0;
                GetWindowThreadProcessId(target, &mut target_pid);
                if target_pid == GetCurrentProcessId() {
                    return false;
                }
                let mut class = [0u16; 80];
                GetClassNameW(GetAncestor(target, GA_ROOT), class.as_mut_ptr(), 80);
                if matches!(
                    string(&class).as_str(),
                    "Shell_TrayWnd"
                        | "Shell_SecondaryTrayWnd"
                        | "NotifyIconOverflowWindow"
                        | "TopLevelWindowForOverflowXamlIsland"
                ) {
                    return false;
                }
                let window = GetForegroundWindow();
                let mut pid = 0;
                GetWindowThreadProcessId(window, &mut pid);
                if pid == 0 || pid == GetCurrentProcessId() {
                    return false;
                }
                if RUNNING.swap(true, SeqCst) {
                    a.pressed |= 1 << i;
                    return true;
                }
                let key = k.clone();
                let gen = GENERATION.load(SeqCst);
                let foreground = window as usize;
                if thread::Builder::new()
                    .spawn(move || {
                        play(&key, gen, foreground);
                        RUNNING.store(false, SeqCst);
                    })
                    .is_err()
                {
                    RUNNING.store(false, SeqCst);
                    return false;
                }
                a.pressed |= 1 << i;
                true
            });
            if block {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}
unsafe fn key(v: u16, down: bool) -> bool {
    let mut input: INPUT = zeroed();
    input.r#type = INPUT_KEYBOARD;
    input.Anonymous.ki.wVk = v;
    input.Anonymous.ki.dwFlags = if down { 0 } else { KEYEVENTF_KEYUP }
        | if matches!(v, 33..=40 | 45 | 46 | 91 | 92 | 163 | 165) {
            KEYEVENTF_EXTENDEDKEY
        } else {
            0
        };
    SendInput(1, &input, size_of::<INPUT>() as _) == 1
}
unsafe fn mouse_input(flags: u32, data: u32) -> bool {
    let mut input: INPUT = zeroed();
    input.r#type = INPUT_MOUSE;
    input.Anonymous.mi.dwFlags = flags;
    input.Anonymous.mi.mouseData = data;
    SendInput(1, &input, size_of::<INPUT>() as _) == 1
}
unsafe fn change_buttons(held: &mut u32, next: u32) -> bool {
    for (mask, down, up, data, vk) in [
        (1, 2, 4, 0, 1),
        (2, 8, 16, 0, 2),
        (4, 32, 64, 0, 4),
        (8, 128, 256, 1, 5),
        (16, 128, 256, 2, 6),
    ] {
        if (*held ^ next) & mask == 0 {
            continue;
        }
        if next & mask != 0 && GetAsyncKeyState(vk) < 0 {
            return false;
        }
        if !mouse_input(if next & mask != 0 { down } else { up }, data) {
            return false;
        }
        *held ^= mask;
    }
    true
}
unsafe fn play(k: &[u8], gen: usize, window: usize) {
    let current = || GENERATION.load(SeqCst) == gen && GetForegroundWindow() as usize == window;
    if !current() {
        return;
    }
    let steps = match k {
        [128, 1, 0, b] => {
            let (d, u, x) = match b {
                1 => (2, 4, 0),
                2 => (8, 16, 0),
                4 => (32, 64, 0),
                8 => (128, 256, 1),
                16 => (128, 256, 2),
                _ => return,
            };
            let mut pair: [INPUT; 2] = zeroed();
            for (input, flags) in pair.iter_mut().zip([d, u]) {
                input.r#type = INPUT_MOUSE;
                input.Anonymous.mi.dwFlags = flags;
                input.Anonymous.mi.mouseData = x
            }
            if SendInput(2, pair.as_ptr(), size_of::<INPUT>() as _) == 1 {
                SendInput(1, &pair[1], size_of::<INPUT>() as _);
            }
            return;
        }
        [128, 2, 0, x] => vec![(2, *x as u32), (3, *x as u32)],
        [254, b @ ..] => unpack(b).unwrap_or_default(),
        _ => return,
    };
    let mut buttons = 0;
    let mut held = Vec::new();
    for (op, n) in steps {
        if !current() {
            break;
        }
        if op == 1 {
            if !change_buttons(&mut buttons, n) {
                break;
            }
            continue;
        }
        if op == 16 {
            if !mouse_input(
                MOUSEEVENTF_WHEEL,
                if n == 1 { 120 } else { (-120i32) as u32 },
            ) {
                break;
            }
            continue;
        }
        if op >= 32 {
            let mut ms = n;
            while ms > 0 && current() {
                wait(ms.min(20) as u64);
                ms = ms.saturating_sub(20)
            }
            continue;
        }
        let Some(v) = vk(if op >= 9 {
            224 + n.trailing_zeros() as u8
        } else {
            n as u8
        }) else {
            break;
        };
        let down = op == 2 || op == 9;
        if down && GetAsyncKeyState(v as i32) < 0 {
            break;
        }
        if !key(v, down) {
            break;
        }
        if down {
            held.push(v)
        } else {
            held.retain(|x| *x != v)
        }
    }
    change_buttons(&mut buttons, 0);
    for v in held.into_iter().rev() {
        key(v, false);
    }
}
#[test]
fn local_bindings() {
    let mut v = defaults();
    assert!(valid(&v));
    v[4] = macro_data(&[(9, 1), (2, 6), (3, 6), (10, 1)]).unwrap();
    assert!(valid(&v));
    assert_eq!(vk(6), Some(67));
    assert!(macro_data(&[(2, 6), (32, 16000), (3, 6)]).is_err());
    assert!(macro_data(&[(2, 6)]).is_err());
    v[0] = vec![];
    assert!(!valid(&v));
}

pub fn playing() -> bool {
    RUNNING.load(SeqCst)
}

#[cfg(feature = "mouse")]
#[test]
fn local_roundtrip() {
    let r = Reading {
        key: format!(
            "test-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
        ),
        name: "Unit".into(),
        ..Default::default()
    };
    let old = read(&r).unwrap();
    let mut p = old.clone();
    p.keys[3].clear();
    let mac = macro_data(&[(2, 4), (32, 30), (3, 4)]).unwrap();
    let saved = save(&r, &old, &p, &mac).unwrap();
    assert_eq!(read(&r).unwrap(), saved);
    assert_eq!(saved.keys[3], mac);
    assert!(save(&r, &old, &p, &mac).is_err());
    assert_eq!(save(&r, &saved, &old, &[]).unwrap(), old);
    assert!(!configured(&r));
    unsafe {
        assert_eq!(
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                wide(&system::key()).as_ptr(),
                wide(&id(&r)).as_ptr()
            ),
            0
        )
    }
}
