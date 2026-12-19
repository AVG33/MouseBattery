use super::*;
use windows_sys::Win32::Graphics::GdiPlus as gp;
#[cfg(feature = "mouse")]
pub static ART: &[u8] = include_bytes!("../MouseBattery.bin");
#[cfg(not(feature = "mouse"))]
pub static ART: &[u8] = include_bytes!("../DualSenseBattery.bin");
pub fn init() {
    unsafe {
        let mut i: gp::GdiplusStartupInput = zeroed();
        i.GdiplusVersion = 1;
        i.SuppressExternalCodecs = 1;
        gp::GdiplusStartup(&mut 0, &i, null_mut());
    }
}
pub struct Canvas {
    pub g: *mut gp::GpGraphics,
    pub dark: bool,
    pub text: u32,
    pub muted: u32,
    pub bg: u32,
    pub card: u32,
    pub field: u32,
    pub line: u32,
    pub ac: u32,
    pub tint: u32,
    pub red: u32,
    pub green: u32,
    pub on: u32,
    pub hot: String,
    pub hits: Vec<(i32, i32, i32, i32, String)>,
}
impl Canvas {
    pub fn new(dc: HDC, z: f32, dark: bool, hot: String) -> Self {
        unsafe {
            let mut g = null_mut();
            gp::GdipCreateFromHDC(dc, &mut g);
            gp::GdipScaleWorldTransform(g, z, z, 0);
            gp::GdipSetSmoothingMode(g, 4);
            gp::GdipSetTextRenderingHint(g, 3);
            let c = |a, b| if dark { a } else { b };
            Self {
                g,
                dark,
                text: c(0xeff4fd, 0x152037),
                muted: c(0xafbed4, 0x576882),
                bg: c(0x131925, 0xf8fafe),
                card: c(0x1c2535, 0xffffff),
                field: c(0x283448, 0xf2f6fb),
                line: c(0x354359, 0xdee6f0),
                ac: if MOUSE {
                    c(0x4dd5da, 0x007c91)
                } else {
                    c(0x7faaff, 0x2a5ee5)
                },
                tint: if MOUSE {
                    c(0x16414b, 0xd8f3f5)
                } else {
                    c(0x253859, 0xe6ecff)
                },
                red: c(0xff8883, 0xbe373e),
                green: c(0x5be0a3, 0x008d64),
                on: c(0x0a1925, 0xffffff),
                hot,
                hits: vec![],
            }
        }
    }
    pub fn clear(&self, c: u32) {
        unsafe {
            gp::GdipGraphicsClear(self.g, 0xff000000 | c);
        }
    }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            let mut brush = null_mut();
            gp::GdipCreateSolidFill(0xff000000 | c, &mut brush);
            let d = (2 * r).min(w).min(h);
            if d <= 1 {
                gp::GdipFillRectangleI(self.g, brush.cast(), x, y, w, h);
            } else {
                let mut p = null_mut();
                gp::GdipCreatePath(0, &mut p);
                for (i, (a, b)) in [
                    (x, y),
                    (x + w - d, y),
                    (x + w - d, y + h - d),
                    (x, y + h - d),
                ]
                .iter()
                .enumerate()
                {
                    gp::GdipAddPathArcI(p, *a, *b, d, d, 180. + i as f32 * 90., 90.);
                }
                gp::GdipClosePathFigure(p);
                gp::GdipFillPath(self.g, brush.cast(), p);
                gp::GdipDeletePath(p);
            }
            gp::GdipDeleteBrush(brush.cast());
        }
    }
    pub fn panel(&self, x: i32, y: i32, w: i32, h: i32) {
        self.rect(x, y, w, h, 16, self.line);
        self.rect(x + 1, y + 1, w - 2, h - 2, 15, self.card)
    }
    pub fn label(
        &self,
        s: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        size: i32,
        c: u32,
        bold: bool,
        center: bool,
    ) {
        unsafe {
            let mut family = null_mut();
            let mut font = null_mut();
            let mut brush = null_mut();
            let mut fmt = null_mut();
            gp::GdipCreateFontFamilyFromName(
                wide(if bold {
                    "Segoe UI Semibold"
                } else {
                    "Segoe UI"
                })
                .as_ptr(),
                null_mut(),
                &mut family,
            );
            gp::GdipCreateFont(family, size as f32, 0, 2, &mut font);
            gp::GdipCreateSolidFill(0xff000000 | c, &mut brush);
            gp::GdipStringFormatGetGenericTypographic(&mut fmt);
            gp::GdipSetStringFormatFlags(fmt, if h >= size * 2 + 9 { 0 } else { 4096 });
            gp::GdipSetStringFormatLineAlign(fmt, 1);
            gp::GdipSetStringFormatAlign(fmt, center as i32);
            gp::GdipSetStringFormatTrimming(fmt, 3);
            let area = gp::RectF {
                X: x as f32,
                Y: y as f32,
                Width: w as f32,
                Height: h as f32,
            };
            gp::GdipDrawString(self.g, wide(s).as_ptr(), -1, font, &area, fmt, brush.cast());
            gp::GdipDeleteStringFormat(fmt);
            gp::GdipDeleteBrush(brush.cast());
            gp::GdipDeleteFont(font);
            gp::GdipDeleteFontFamily(family);
        }
    }
    pub fn text(&self, s: &str, x: i32, y: i32, w: i32, size: i32, c: u32, b: bool) {
        self.label(s, x, y - size, w, size * 2, size, c, b, false)
    }
    pub fn device(&self, active: bool, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            let offset = (self.dark as usize * 2 + active as usize) * 384 * 244 * 4;
            let mut image = null_mut();
            gp::GdipCreateBitmapFromScan0(
                384,
                244,
                1536,
                0xe200b,
                ART[offset..].as_ptr(),
                &mut image,
            );
            gp::GdipSetInterpolationMode(self.g, 7);
            gp::GdipDrawImageRectI(self.g, image.cast(), x, y, w, h);
            gp::GdipDisposeImage(image.cast());
        }
    }
    pub fn hit(&mut self, id: &str, x: i32, y: i32, w: i32, h: i32) {
        if !id.is_empty() {
            self.hits.push((x, y, w, h, id.to_string()))
        }
    }
    pub fn button(&mut self, id: &str, s: &str, x: i32, y: i32, w: i32, h: i32, main: bool) {
        let hot = self.hot == id && !id.is_empty();
        self.rect(
            x,
            y,
            w,
            h,
            8,
            if id.is_empty() {
                self.field
            } else if main {
                if hot {
                    self.green
                } else {
                    self.ac
                }
            } else if hot {
                self.tint
            } else {
                self.field
            },
        );
        self.label(
            s,
            x + 3,
            y,
            w - 6,
            h,
            if h >= 38 { 15 } else { 13 },
            if id.is_empty() {
                self.muted
            } else if main {
                self.on
            } else {
                self.ac
            },
            true,
            true,
        );
        self.hit(id, x, y, w, h)
    }
    pub fn switch(&mut self, id: &str, s: &str, x: i32, y: i32, w: i32, value: bool, big: bool) {
        let h = if big { 19 } else { 17 };
        let bw = if big { 34 } else { 31 };
        let yy = y - h / 2;
        let c = if id.is_empty() {
            self.line
        } else if value {
            self.ac
        } else if self.dark {
            0x50607b
        } else {
            0x97a5b8
        };
        self.rect(x, yy, bw, h, 10, c);
        self.rect(
            x + if value { bw - h + 3 } else { 3 },
            yy + 3,
            h - 6,
            h - 6,
            9,
            if value { self.on } else { 0xffffff },
        );
        self.text(
            s,
            x + bw + 9,
            y,
            w - bw - 9,
            13,
            if id.is_empty() {
                self.muted
            } else if self.hot == id {
                self.ac
            } else {
                self.text
            },
            false,
        );
        self.hit(id, x, y - 14, w, 28)
    }
    pub fn symbol(&mut self, id: &str, s: &str, x: i32, y: i32) {
        if self.hot == id {
            self.rect(x - 17, y - 17, 34, 34, 9, self.field)
        }
        self.label(s, x - 17, y - 17, 34, 34, 21, self.muted, false, true);
        self.hit(id, x - 17, y - 17, 34, 34)
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDeleteGraphics(self.g);
        }
    }
}
pub fn badge(r: &Reading, shape: bool, light: bool) -> HICON {
    unsafe {
        let target = GetSystemMetrics(SM_CXSMICON) as usize;
        let mut pos = 4 * 384 * 244 * 4;
        let mut size = 32;
        for s in [16, 20, 24, 32] {
            if s >= target || s == 32 {
                size = s;
                break;
            }
            pos += s * s * 204 * 2
        }
        pos += (shape as usize * 102 + r.pct.map_or(0, |v| v as usize + 1)) * size * size * 2;
        let fg = if light { 0x1f232b } else { 0xffffff };
        let low = r.pct.is_some_and(|v| v < 20) && !r.charge
            || r.status.contains("Ошибка")
            || r.status.contains("приостановлена");
        let active = if low {
            if light {
                0xbe373e
            } else {
                0xff6661
            }
        } else if r.charge || r.pct == Some(100) {
            if light {
                0x00825f
            } else {
                0x44e697
            }
        } else if MOUSE {
            if light {
                0x007c91
            } else {
                0x1dd8da
            }
        } else if light {
            0x2a5ee5
        } else {
            0x56b0ff
        };
        let mut pixels = vec![0u32; size * size];
        for (i, value) in pixels.iter_mut().enumerate() {
            let a = ART[pos + i * 2] as u32;
            let c: u32 = match ART[pos + i * 2 + 1] {
                2 => {
                    if light {
                        0xb5bdc9
                    } else {
                        0x5e6774
                    }
                }
                1 => active,
                _ if low || r.charge => active,
                _ => fg,
            };
            *value = a << 24;
            for j in [0, 8, 16] {
                *value |= (((c >> j) & 255) * a / 255) << j;
            }
        }
        let color = CreateBitmap(size as _, size as _, 1, 32, pixels.as_ptr().cast());
        let mask = CreateBitmap(size as _, size as _, 1, 1, [0u8; 256].as_ptr().cast());
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        });
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}
