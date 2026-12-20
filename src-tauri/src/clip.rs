//! 剪贴板读写（Windows 原生 API）
//! 支持三种格式：文本(CF_UNICODETEXT)、图片(CF_DIB)、文件列表(CF_HDROP)

use windows::core::BOOL;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, POINT};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::Shell::DROPFILES;

/// 打开剪贴板（其他进程占用时短暂重试）
fn open() -> bool {
    for _ in 0..5 {
        unsafe {
            if OpenClipboard(None).is_ok() {
                return true;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    false
}

/// 剪贴板序列号：每次内容变化都会 +1，用于检测变化
pub fn seqnum() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// 读取文本
pub fn read_text() -> Option<String> {
    unsafe {
        if !open() {
            return None;
        }
        let h = match GetClipboardData(CF_UNICODETEXT.0 as u32) {
            Ok(h) => h,
            Err(_) => {
                let _ = CloseClipboard();
                return None;
            }
        };
        let p = GlobalLock(HGLOBAL(h.0)) as *const u16;
        if p.is_null() {
            let _ = CloseClipboard();
            return None;
        }
        let mut len = 0;
        while *p.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
        let _ = GlobalUnlock(HGLOBAL(h.0));
        let _ = CloseClipboard();
        Some(s)
    }
}

/// 读取图片（CF_DIB 原始字节）
pub fn read_dib() -> Option<Vec<u8>> {
    unsafe {
        if !open() {
            return None;
        }
        let h = match GetClipboardData(CF_DIB.0 as u32) {
            Ok(h) => h,
            Err(_) => {
                let _ = CloseClipboard();
                return None;
            }
        };
        let p = GlobalLock(HGLOBAL(h.0)) as *const u8;
        if p.is_null() {
            let _ = CloseClipboard();
            return None;
        }
        let size = GlobalSize(HGLOBAL(h.0));
        let data = std::slice::from_raw_parts(p, size).to_vec();
        let _ = GlobalUnlock(HGLOBAL(h.0));
        let _ = CloseClipboard();
        Some(data)
    }
}

/// 读取文件路径列表（CF_HDROP）
pub fn read_files() -> Option<Vec<String>> {
    unsafe {
        if !open() {
            return None;
        }
        let h = match GetClipboardData(CF_HDROP.0 as u32) {
            Ok(h) => h,
            Err(_) => {
                let _ = CloseClipboard();
                return None;
            }
        };
        let p = GlobalLock(HGLOBAL(h.0)) as *const u8;
        if p.is_null() {
            let _ = CloseClipboard();
            return None;
        }
        let drop = &*(p as *const DROPFILES);
        let mut cur = p.add(drop.pFiles as usize) as *const u16;
        let mut out = Vec::new();
        loop {
            if *cur == 0 {
                break;
            }
            let mut len = 0;
            while *cur.add(len) != 0 {
                len += 1;
            }
            out.push(String::from_utf16_lossy(std::slice::from_raw_parts(
                cur, len,
            )));
            cur = cur.add(len + 1);
        }
        let _ = GlobalUnlock(HGLOBAL(h.0));
        let _ = CloseClipboard();
        Some(out)
    }
}

/// 通用写入：分配全局内存并提交到剪贴板
fn write_data(fmt: u32, data: &[u8]) -> bool {
    unsafe {
        let h = match GlobalAlloc(GMEM_MOVEABLE, data.len()) {
            Ok(h) => h,
            Err(_) => return false,
        };
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(h);

        let ok = open()
            && {
                let _ = EmptyClipboard();
                SetClipboardData(fmt, Some(HANDLE(h.0))).is_ok()
            };
        let _ = CloseClipboard();
        if !ok {
            let _ = GlobalFree(Some(h));
        }
        ok
    }
}

pub fn write_text(s: &str) -> bool {
    let utf16: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe {
        std::slice::from_raw_parts(utf16.as_ptr() as *const u8, utf16.len() * 2)
    };
    write_data(CF_UNICODETEXT.0 as u32, bytes)
}

pub fn write_dib(dib: &[u8]) -> bool {
    write_data(CF_DIB.0 as u32, dib)
}

pub fn write_files(paths: &[String]) -> bool {
    // DROPFILES 头 + 双空终止的 UTF-16 路径列表
    let mut buf: Vec<u16> = Vec::new();
    for p in paths {
        buf.extend(p.encode_utf16());
        buf.push(0);
    }
    buf.push(0);
    let header = DROPFILES {
        pFiles: std::mem::size_of::<DROPFILES>() as u32,
        pt: POINT { x: 0, y: 0 },
        fNC: BOOL(0),
        fWide: BOOL(1),
    };
    let hdr_bytes = unsafe {
        std::slice::from_raw_parts(
            &header as *const DROPFILES as *const u8,
            std::mem::size_of::<DROPFILES>(),
        )
    };
    let str_bytes =
        unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, buf.len() * 2) };
    let mut data = Vec::with_capacity(hdr_bytes.len() + str_bytes.len());
    data.extend_from_slice(hdr_bytes);
    data.extend_from_slice(str_bytes);
    write_data(CF_HDROP.0 as u32, &data)
}

/// 剪贴板 DIB → PNG。
/// 做法：给 DIB 补上 BITMAPFILEHEADER 拼成 BMP 文件，交给 image 库解码再编码 PNG。
pub fn dib_to_png(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let header_size = u32::from_le_bytes(dib[0..4].try_into().ok()?) as usize;
    if header_size < 40 || dib.len() <= header_size {
        return None;
    }
    let bpp = u16::from_le_bytes(dib[14..16].try_into().ok()?) as usize;
    let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    let used = u32::from_le_bytes(dib[32..36].try_into().ok()?) as usize;
    // 调色板 / 位掩码长度
    let palette: usize = match compression {
        3 | 6 => 12, // BI_BITFIELDS / BI_ALPHABITFIELDS
        _ if bpp <= 8 => (if used == 0 { 1usize << bpp } else { used }) * 4,
        _ => 0,
    };
    let offset = 14 + header_size + palette;
    let mut bmp = Vec::with_capacity(offset + dib.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&((offset + dib.len()) as u32).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&(offset as u32).to_le_bytes());
    bmp.extend_from_slice(dib);

    let img = image::load_from_memory(&bmp).ok()?.to_rgba8();
    // 部分应用会在 DIB 的 alpha 通道写入 0（如截屏工具），强制不透明
    let mut rgba = img;
    for px in rgba.pixels_mut() {
        px[3] = 255;
    }
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(rgba)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .ok()?;
    Some(out)
}

/// PNG → 剪贴板 DIB（32 位 BGRA，自下而上）
pub fn png_to_dib(png: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(png).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let row = (w as usize) * 4;
    let mut dib = Vec::with_capacity(40 + row * h as usize);
    dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
    dib.extend_from_slice(&(w as i32).to_le_bytes()); // biWidth
    dib.extend_from_slice(&(h as i32).to_le_bytes()); // biHeight（正值 = 自下而上）
    dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    dib.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    dib.extend_from_slice(&((row * h as usize) as u32).to_le_bytes()); // biSizeImage
    dib.extend_from_slice(&2835i32.to_le_bytes()); // 96 DPI
    dib.extend_from_slice(&2835i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..h).rev() {
        for x in 0..w {
            let px = img.get_pixel(x, y);
            dib.extend_from_slice(&[px[2], px[1], px[0], px[3]]); // BGRA
        }
    }
    Some(dib)
}
