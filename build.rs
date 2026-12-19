// Build a small COFF resource object so a Windows GNU toolchain needs no resource compiler.
use std::{env, fs, path::PathBuf};
fn u16s(out: &mut Vec<u8>, arr: &[u16]) {
    for v in arr {
        out.extend(v.to_le_bytes())
    }
}
fn u32s(out: &mut Vec<u8>, arr: &[u32]) {
    for v in arr {
        out.extend(v.to_le_bytes())
    }
}
fn pad(b: &mut Vec<u8>) {
    while b.len() % 4 != 0 {
        b.push(0)
    }
}
fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
fn block(name: &str, text: bool, value: &[u8], children: Vec<Vec<u8>>) -> Vec<u8> {
    let mut b = vec![];
    u16s(
        &mut b,
        &[
            0,
            (value.len() / if text { 2 } else { 1 }) as u16,
            text as u16,
        ],
    );
    b.extend(wide(name));
    pad(&mut b);
    b.extend(value);
    for c in children {
        pad(&mut b);
        b.extend(c)
    }
    let len = b.len() as u16;
    b[..2].copy_from_slice(&len.to_le_bytes());
    b
}
fn version(product: &str, title: &str) -> Vec<u8> {
    let v = env!("CARGO_PKG_VERSION");
    let digits: Vec<u32> = v.split('.').map(|s| s.parse().unwrap()).collect();
    let high = digits[0] << 16 | digits[1];
    let low = digits[2] << 16;
    let mut fixed = vec![];
    u32s(
        &mut fixed,
        &[
            0xfeef04bd, 0x10000, high, low, high, low, 63, 0, 0x40004, 1, 0, 0, 0,
        ],
    );
    let file = format!("{product}.exe");
    let entries = [
        ("FileDescription", title),
        ("ProductName", title),
        ("InternalName", product),
        ("OriginalFilename", &file),
        ("FileVersion", v),
        ("ProductVersion", v),
    ]
    .into_iter()
    .map(|(k, x)| block(k, true, &wide(x), vec![]))
    .collect();
    block(
        "VS_VERSION_INFO",
        false,
        &fixed,
        vec![
            block(
                "StringFileInfo",
                true,
                &[],
                vec![block("040904B0", true, &[], entries)],
            ),
            block(
                "VarFileInfo",
                true,
                &[],
                vec![block("Translation", false, &[9, 4, 176, 4], vec![])],
            ),
        ],
    )
}
fn word(b: &[u8], p: usize) -> usize {
    u16::from_le_bytes(b[p..p + 2].try_into().unwrap()) as usize
}
fn dword(b: &[u8], p: usize) -> usize {
    u32::from_le_bytes(b[p..p + 4].try_into().unwrap()) as usize
}
fn main() {
    let mouse = env::var_os("CARGO_FEATURE_MOUSE").is_some();
    let (product, title, path) = if mouse {
        ("MouseBattery", "Mouse Battery", "mouse.ico")
    } else {
        ("DualSenseBattery", "DualSense Battery", "pad.ico")
    };
    println!("cargo:rerun-if-changed={path}");
    println!("cargo:rerun-if-changed=build.rs");
    let ico = fs::read(path).unwrap();
    let count = word(&ico, 4);
    let mut group = ico[..6].to_vec();
    let mut images = vec![];
    for n in 0..count {
        let p = 6 + 16 * n;
        let start = dword(&ico, p + 12);
        let size = dword(&ico, p + 8);
        images.push(ico[start..start + size].to_vec());
        group.extend(&ico[p..p + 12]);
        u16s(&mut group, &[n as u16 + 1]);
    }
    let groups = [
        (3, images),
        (14, vec![group]),
        (16, vec![version(product, title)]),
    ];
    let n = count + 2;
    let mut r = vec![0; 14];
    u16s(&mut r, &[3]);
    let mut off = 40;
    for (id, list) in &groups {
        u32s(&mut r, &[*id, 0x80000000 | off]);
        off += 16 + 8 * list.len() as u32
    }
    for (_, list) in &groups {
        r.extend([0; 14]);
        u16s(&mut r, &[list.len() as u16]);
        for i in 0..list.len() {
            u32s(&mut r, &[i as u32 + 1, 0x80000000 | off]);
            off += 24
        }
    }
    for _ in 0..n {
        r.extend([0; 14]);
        u16s(&mut r, &[1]);
        u32s(&mut r, &[1033, off]);
        off += 16
    }
    let mut data = vec![];
    let mut reloc = vec![];
    for (_, list) in groups {
        for v in list {
            u32s(&mut reloc, &[r.len() as u32, 0]);
            u16s(&mut reloc, &[3]);
            u32s(&mut r, &[off + data.len() as u32, v.len() as u32, 0, 0]);
            data.extend(v);
            pad(&mut data)
        }
    }
    r.extend(data);
    let len = r.len() as u32;
    let mut obj = vec![];
    u16s(&mut obj, &[0x8664, 1]);
    u32s(&mut obj, &[0, 60 + len + reloc.len() as u32, 1, 0]);
    obj.extend(b".rsrc\0\0\0");
    u32s(&mut obj, &[0, 0, len, 60, 60 + len, 0]);
    u16s(&mut obj, &[n as u16, 0]);
    u32s(&mut obj, &[0x40300040]);
    obj.extend(r);
    obj.extend(reloc);
    obj.extend(b".rsrc\0\0\0");
    u32s(&mut obj, &[0, 1]);
    obj.extend([3, 0]);
    u32s(&mut obj, &[4]);
    let dest = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("resource.o");
    fs::write(&dest, obj).unwrap();
    println!("cargo:rustc-link-arg={}", dest.display());
}
