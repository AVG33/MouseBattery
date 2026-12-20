#![windows_subsystem = "windows"]
#![allow(non_snake_case, dead_code, unused_imports)]
use std::{
    env,
    ffi::c_void,
    fs,
    mem::{size_of, zeroed},
    process::Command,
    ptr::{null, null_mut},
    sync::{Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::*, Registry::*, SystemInformation::*, Threading::*, IO::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
const MOUSE: bool = cfg!(feature = "mouse");
const PRODUCT: &str = if MOUSE {
    "MouseBattery"
} else {
    "DualSenseBattery"
};
const TITLE: &str = if MOUSE {
    "Mouse Battery"
} else {
    "DualSense Battery"
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn string(w: &[u16]) -> String {
    String::from_utf16_lossy(w.split(|v| *v == 0).next().unwrap_or_default())
}
fn wait(ms: u64) {
    thread::sleep(Duration::from_millis(ms))
}
fn ensure(ok: bool, msg: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
type Res<T> = Result<T, String>;
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
mod profile;
use profile::*;
use windows_sys::Win32::UI::HiDpi::*;
mod app;
use app::*;
mod corsair;
mod device;
mod draw;
mod editor;
mod system;
mod update;
use draw::Canvas;
mod hid;
mod local;
mod logi;
mod pulsar;
mod razer;
mod steel;
use hid::*;
fn main() {
    let args: Vec<_> = env::args().collect();
    if args.iter().any(|x| x == "--check-release") {
        println!("{:?}", update::latest());
        return;
    }
    if args.iter().any(|x| x == "--probe") {
        for r in poll() {
            println!("{} {}", r.summary(), r.source);
            if !r.maya.is_empty() {
                println!(
                    "{:?}",
                    Maya::open(&r)
                        .and_then(|d| d.read(0))
                        .map(|p| (p.dpi, p.rate))
                )
            }
        }
        return;
    }
    app::run(args)
}
