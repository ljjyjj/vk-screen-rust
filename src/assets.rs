// 素材：图片（GDI+ 解码 PNG/JPG/BMP/GIF首帧）+ 视频（ffmpeg 转 BGRA 流）
use crate::canvas::Canvas;
use crate::scene::Fit;
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;

#[repr(C)]
struct StartupInput {
    version: u32,
    callback: usize,
    callback_data: usize,
    suppress_bg: u32,
    suppress_external: u32,
}

#[repr(C)]
struct GdipRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[repr(C)]
struct BitmapData {
    width: u32,
    height: u32,
    stride: i32,
    fmt: i32,
    scan0: *mut u8,
    reserved: usize,
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, output: *mut c_void) -> i32;
    fn GdipCreateBitmapFromFile(name: *const u16, bitmap: *mut *mut c_void) -> i32;
    fn GdipGetImageWidth(image: *mut c_void, w: *mut u32) -> i32;
    fn GdipGetImageHeight(image: *mut c_void, h: *mut u32) -> i32;
    fn GdipCreateBitmapFromScan0(width: i32, height: i32, stride: i32, format: i32, scan0: *mut u8, bitmap: *mut *mut c_void) -> i32;
    fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
    fn GdipSetInterpolationMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipDrawImageRectI(graphics: *mut c_void, image: *mut c_void, x: i32, y: i32, w: i32, h: i32) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
    fn GdipBitmapLockBits(bitmap: *mut c_void, rect: *const GdipRect, flags: u32, format: i32, data: *mut BitmapData) -> i32;
    fn GdipBitmapUnlockBits(bitmap: *mut c_void, data: *mut BitmapData) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}

fn gdi_init() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let input = StartupInput { version: 1, callback: 0, callback_data: 0, suppress_bg: 0, suppress_external: 0 };
        let mut token: usize = 0;
        unsafe {
            GdiplusStartup(&mut token, &input, std::ptr::null_mut());
        }
    });
}

pub struct Image {
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
}

fn load_image(path: &str) -> Option<Image> {
    gdi_init();
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut src: *mut c_void = std::ptr::null_mut();
        if GdipCreateBitmapFromFile(wide.as_ptr(), &mut src) != 0 || src.is_null() {
            return None;
        }
        let mut w: u32 = 0;
        let mut h: u32 = 0;
        GdipGetImageWidth(src, &mut w);
        GdipGetImageHeight(src, &mut h);
        if w == 0 || h == 0 {
            GdipDisposeImage(src);
            return None;
        }
        let mut dst: *mut c_void = std::ptr::null_mut();
        if GdipCreateBitmapFromScan0(w as i32, h as i32, 0, PIXEL_FORMAT_32BPP_ARGB, std::ptr::null_mut(), &mut dst) != 0 {
            GdipDisposeImage(src);
            return None;
        }
        let mut g: *mut c_void = std::ptr::null_mut();
        GdipGetImageGraphicsContext(dst, &mut g);
        GdipSetInterpolationMode(g, 7);
        GdipDrawImageRectI(g, src, 0, 0, w as i32, h as i32);
        GdipDeleteGraphics(g);

        let rect = GdipRect { x: 0, y: 0, w: w as i32, h: h as i32 };
        let mut bd = BitmapData { width: 0, height: 0, stride: 0, fmt: 0, scan0: std::ptr::null_mut(), reserved: 0 };
        let mut out = Vec::new();
        if GdipBitmapLockBits(dst, &rect, 1, PIXEL_FORMAT_32BPP_ARGB, &mut bd) == 0 && !bd.scan0.is_null() {
            let stride = bd.stride as usize;
            out.reserve(w as usize * h as usize * 4);
            for y in 0..h as usize {
                let row = bd.scan0.add(y * stride);
                out.extend_from_slice(std::slice::from_raw_parts(row, w as usize * 4));
            }
            GdipBitmapUnlockBits(dst, &mut bd);
        }
        GdipDisposeImage(dst);
        GdipDisposeImage(src);
        if out.is_empty() {
            return None;
        }
        Some(Image { w: w as i32, h: h as i32, bgra: out })
    }
}

struct Video {
    child: Child,
    latest: Arc<Mutex<Vec<u8>>>,
    w: i32,
    h: i32,
    dead: Arc<AtomicBool>,
}

impl Drop for Video {
    fn drop(&mut self) {
        self.dead.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn ffmpeg_path() -> Option<String> {
    let cands = [
        "C:\\Users\\rem1l\\AppData\\Local\\Microsoft\\WinGet\\Links\\ffmpeg.exe".to_string(),
        "C:\\Users\\rem1l\\AppData\\Local\\MythCool\\Apps\\main3e4a22944fe89056fb10865dc315\\1.1.33.1109\\win32\\ffmpeg\\ffmpeg.exe".to_string(),
        "ffmpeg.exe".to_string(),
    ];
    for c in cands {
        if c == "ffmpeg.exe" || std::path::Path::new(&c).exists() {
            return Some(c);
        }
    }
    None
}

impl Video {
    fn spawn(path: &str, w: i32, h: i32, cover: bool, fps: u32) -> Option<Video> {
        let ff = ffmpeg_path()?;
        let w2 = (w / 2) * 2;
        let h2 = (h / 2) * 2;
        let vf = if cover {
            format!(
                "scale={}:{}:force_original_aspect_ratio=increase,crop={}:{},fps={},format=bgra",
                w2, h2, w2, h2, fps
            )
        } else {
            format!(
                "scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2,fps={},format=bgra",
                w2, h2, w2, h2, fps
            )
        };
        let mut child = Command::new(ff)
            .args(["-re", "-stream_loop", "-1", "-i", path, "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "bgra", "pipe:1"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn()
            .ok()?;
        let mut out = child.stdout.take()?;
        let latest = Arc::new(Mutex::new(vec![0u8; (w2 * h2 * 4) as usize]));
        let dead = Arc::new(AtomicBool::new(false));
        {
            let latest = latest.clone();
            let dead = dead.clone();
            let size = (w2 * h2 * 4) as usize;
            // 独立线程吃 ffmpeg 输出（-re 已按真实时间产出），渲染线程只取最新一帧，
            // 这样播放速度只跟真实时间有关，不会被渲染节拍拖慢或带快。
            std::thread::spawn(move || {
                let mut tmp = vec![0u8; size];
                loop {
                    if out.read_exact(&mut tmp).is_err() {
                        dead.store(true, Ordering::Relaxed);
                        break;
                    }
                    if let Ok(mut slot) = latest.lock() {
                        slot.copy_from_slice(&tmp);
                    }
                }
            });
        }
        Some(Video { child, latest, w: w2, h: h2, dead })
    }

    fn frame(&self) -> Vec<u8> {
        self.latest.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

pub struct Assets {
    images: HashMap<String, Option<Image>>,
    videos: HashMap<String, Video>,
    used: HashMap<String, std::time::Instant>,
    base: std::path::PathBuf,
    video_on: bool,
    pub fps: u32,
    family: *mut c_void,
    fonts: HashMap<i64, *mut c_void>,
    pub log: Vec<String>,
    /// UI 文字批处理缓存：(画布实例号, w, h, GDI+ bitmap, graphics)。
    /// 以前每画一行字都新建/销毁一次整屏 bitmap，一屏 80 行字就是 80 次 3MB 位图对象，
    /// 又慢又抖；同一个画布复用一套 bitmap+graphics 就够了。
    ui_cache: Option<(u64, i32, i32, *mut c_void, *mut c_void)>,
}

/// 线程约束（重要，改代码前先读）：
/// `Assets` 里缓存了 GDI+ 的 FontFamily / Font 原生句柄，这些对象不是线程安全的。
/// 本工程的使用约定是**一个 Assets 实例只归一个线程用**：
///   - 渲染线程：`main.rs` 里 `Assets::new(dir, true)` 在 spawn 的闭包内部创建，只有该线程碰；
///   - 窗口线程：`window.rs` 里自己一份，只有 UI 线程碰；
///   - HTTP 预览：`gui::Shared::preview_assets`，外面套 `Mutex`，同一时刻只有一个请求线程在用。
/// 也就是说跨线程只“先后”使用、不“同时”使用（Mutex 保证），这是 GDI+ 能接受的用法。
/// 下面这个 Send 只是为了能塞进 `Arc<Mutex<Shared>>`；**不要**把它理解成“Assets 可以随便跨线程共享”。
unsafe impl Send for Assets {}

impl Assets {
    pub fn new(base: std::path::PathBuf, video_on: bool) -> Assets {
        gdi_init();
        Assets { images: HashMap::new(), videos: HashMap::new(), used: HashMap::new(), base, video_on, fps: 60, family: std::ptr::null_mut(), fonts: HashMap::new(), log: Vec::new(), ui_cache: None }
    }

    pub fn gc_videos(&mut self) {
        let now = std::time::Instant::now();
        let stale: Vec<String> = self
            .videos
            .keys()
            .filter(|k| match self.used.get(*k) {
                Some(t) => now.duration_since(*t).as_secs() >= 3,
                None => true,
            })
            .cloned()
            .collect();
        for k in stale {
            self.log.push(format!("video gc {}", k));
            drop(self.videos.remove(&k));
            self.used.remove(&k);
        }
    }

    fn full(&self, p: &str) -> String {
        let path = std::path::Path::new(p);
        if path.is_absolute() {
            p.to_string()
        } else {
            self.base.join(path).to_string_lossy().to_string()
        }
    }

    fn image(&mut self, path: &str) -> Option<&Image> {
        if !self.images.contains_key(path) {
            let full = self.full(path);
            let img = load_image(&full);
            self.log.push(format!("image {} -> {}", path, if img.is_some() { "ok" } else { "fail" }));
            self.images.insert(path.to_string(), img);
        }
        self.images.get(path).and_then(|o| o.as_ref())
    }

    pub fn draw_image(&mut self, cv: &mut Canvas, path: &str, x: i32, y: i32, w: i32, h: i32, fit: Fit) {
        // 先取出所需数据，避免借用冲突
        let (sw, sh, data) = match self.image(path) {
            Some(img) => (img.w, img.h, img.bgra.clone()),
            None => return,
        };
        blit(cv, &data, sw, sh, x, y, w, h, fit);
    }

    pub fn draw_video(&mut self, cv: &mut Canvas, path: &str, x: i32, y: i32, w: i32, h: i32, fit: Fit) {
        if w <= 0 || h <= 0 {
            return;
        }
        if !self.video_on {
            // 预览/关闭视频时用同目录同名首帧图当静帧，别留黑块
            let stem = path.rsplit_once('.').map(|(s, _)| s).unwrap_or(path);
            for ext in [".png", ".jpg", ".bmp"] {
                let poster = format!("{}{}", stem, ext);
                if self.image(&poster).is_some() {
                    self.draw_image(cv, &poster, x, y, w, h, Fit::Cover);
                    return;
                }
            }
            return;
        }
        let key = format!("{}@{}x{}@{}@{}", path, w, h, self.fps, if fit == Fit::Cover { 1 } else { 0 });
        self.used.insert(key.clone(), std::time::Instant::now());
        let mut need_spawn = false;
        match self.videos.get(&key) {
            Some(v) => {
                if v.dead.load(Ordering::Relaxed) {
                    need_spawn = true;
                }
            }
            None => need_spawn = true,
        }
        if need_spawn {
            drop(self.videos.remove(&key));
            let full = self.full(path);
            if let Some(v) = Video::spawn(&full, w, h, fit == Fit::Cover, self.fps) {
                self.log.push(format!("video {} spawn {}x{}", path, v.w, v.h));
                self.videos.insert(key.clone(), v);
            } else {
                self.log.push(format!("video {} spawn fail", path));
                return;
            }
        }
        if let Some(v) = self.videos.get(&key) {
            let data = v.frame();
            if data.len() == (v.w * v.h * 4) as usize {
                blit(cv, &data, v.w, v.h, x, y, w, h, Fit::Fill);
            }
        }
    }
}

fn blit(cv: &mut Canvas, src: &[u8], sw: i32, sh: i32, x: i32, y: i32, w: i32, h: i32, fit: Fit) {
    if sw <= 0 || sh <= 0 || w <= 0 || h <= 0 {
        return;
    }
    let (dx, dy, dw, dh) = match fit {
        Fit::Fill => (x, y, w, h),
        Fit::Contain => {
            let sc = (w as f64 / sw as f64).min(h as f64 / sh as f64);
            let dw = (sw as f64 * sc).round() as i32;
            let dh = (sh as f64 * sc).round() as i32;
            (x + (w - dw) / 2, y + (h - dh) / 2, dw, dh)
        }
        Fit::Cover => {
            let sc = (w as f64 / sw as f64).max(h as f64 / sh as f64);
            let dw = (sw as f64 * sc).round() as i32;
            let dh = (sh as f64 * sc).round() as i32;
            (x + (w - dw) / 2, y + (h - dh) / 2, dw, dh)
        }
    };
    if dw <= 0 || dh <= 0 {
        return;
    }
    for py in 0..dh {
        let ty = dy + py;
        if ty < 0 || ty >= cv.h {
            continue;
        }
        let sy = (py as i64 * sh as i64 / dh as i64) as i32;
        if sy < 0 || sy >= sh {
            continue;
        }
        for px in 0..dw {
            let tx = dx + px;
            if tx < 0 || tx >= cv.w {
                continue;
            }
            let sx = (px as i64 * sw as i64 / dw as i64) as i32;
            if sx < 0 || sx >= sw {
                continue;
            }
            // 索引一律用 i64 算，再逐级校验，避免 i32 溢出后强转 usize 变成野地址
            let si = match (sy as i64).checked_mul(sw as i64).and_then(|v| v.checked_add(sx as i64)) {
                Some(v) if v >= 0 => (v as usize) * 4,
                _ => continue,
            };
            if si + 3 >= src.len() {
                continue;
            }
            let a = src[si + 3];
            if a == 0 {
                continue;
            }
            let c = [src[si + 2] as i32, src[si + 1] as i32, src[si] as i32];
            cv.px(tx, ty, c, a as f32 / 255.0);
        }
    }
}



/* ---------- GDI+ 文字（支持中文/任意字体，抗锯齿） ---------- */

#[repr(C)]
struct RectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdipCreateFontFamilyFromName(name: *const u16, collection: *mut c_void, family: *mut *mut c_void) -> i32;
    fn GdipDeleteFontFamily(family: *mut c_void) -> i32;
    fn GdipCreateFont(family: *mut c_void, em: f32, style: i32, unit: i32, font: *mut *mut c_void) -> i32;
    fn GdipDeleteFont(font: *mut c_void) -> i32;
    fn GdipCreateSolidFill(argb: u32, brush: *mut *mut c_void) -> i32;
    fn GdipDeleteBrush(brush: *mut c_void) -> i32;
    fn GdipSetTextRenderingHint(g: *mut c_void, hint: i32) -> i32;
    fn GdipCreateStringFormat(attr: i32, lang: u16, fmt: *mut *mut c_void) -> i32;
    fn GdipDeleteStringFormat(fmt: *mut c_void) -> i32;
    fn GdipSetStringFormatAlign(fmt: *mut c_void, align: i32) -> i32;
    fn GdipSetStringFormatLineAlign(fmt: *mut c_void, align: i32) -> i32;
    fn GdipDrawString(g: *mut c_void, text: *const u16, len: i32, font: *mut c_void, rect: *const RectF, fmt: *mut c_void, brush: *mut c_void) -> i32;
}

impl Assets {
    fn ensure_family(&mut self) -> *mut c_void {
        if !self.family.is_null() {
            return self.family;
        }
        let names = ["Microsoft YaHei UI", "Microsoft YaHei", "Segoe UI", "Arial"];
        let mut fam: *mut c_void = std::ptr::null_mut();
        for n in names {
            let wide: Vec<u16> = n.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                if GdipCreateFontFamilyFromName(wide.as_ptr(), std::ptr::null_mut(), &mut fam) == 0 && !fam.is_null() {
                    break;
                }
            }
        }
        self.family = fam;
        fam
    }

    fn font(&mut self, px: i32, bold: bool) -> *mut c_void {
        let key = (px as i64) * 2 + if bold { 1 } else { 0 };
        if let Some(f) = self.fonts.get(&key) {
            return *f;
        }
        let fam = self.ensure_family();
        if fam.is_null() {
            return std::ptr::null_mut();
        }
        let mut font: *mut c_void = std::ptr::null_mut();
        unsafe {
            GdipCreateFont(fam, px as f32, if bold { 1 } else { 0 }, 2, &mut font);
        }
        self.fonts.insert(key, font);
        font
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(&mut self, cv: &mut Canvas, x: i32, y: i32, text: &str, px: i32, col: [i32; 3], align: crate::scene::Align, bold: bool) {
        if text.is_empty() || px <= 0 {
            return;
        }
        // GDI+ 会直接往 cv.buf 里写像素：进 FFI 之前必须确认尺寸与缓冲完全对得上，
        // 否则一旦长度对不上，GDI+ 就是在往缓冲区外面写（这是最典型的“随机写崩溃”来源）
        if cv.w <= 0 || cv.h <= 0 {
            return;
        }
        let need = (cv.w as usize).checked_mul(cv.h as usize).and_then(|v| v.checked_mul(4));
        if need != Some(cv.buf.len()) {
            return;
        }
        let stride = match cv.w.checked_mul(4) {
            Some(v) if v > 0 => v,
            _ => return,
        };
        let font = self.font(px, bold);
        if font.is_null() {
            return;
        }
        let h = (px as f32 * 1.45).max(px as f32 + 4.0);
        let (rx, rw, a) = match align {
            crate::scene::Align::Left => (x, cv.w - x, 0),
            crate::scene::Align::Center => (x - cv.w / 2, cv.w, 1),
            crate::scene::Align::Right => (x - cv.w, cv.w, 2),
        };
        let argb = 0xFF00_0000u32 | ((col[0] as u32) << 16) | ((col[1] as u32) << 8) | (col[2] as u32);
        let wide: Vec<u16> = text.encode_utf16().collect();

        // 同一块画布复用一套 bitmap+graphics（换了画布实例就重建）。
        // 这里用 Canvas 的实例号，而不是 buf.as_ptr()：堆地址会被复用，
        // 反复 new 同尺寸的画布时新 Vec 很可能拿到同一个地址，用地址当 key 会命中
        // “过期但地址相同”的 bitmap，使 GDI+ 往一块已经不属于它的内存里写。
        let key = (cv.id, cv.w, cv.h);
        let stale = match self.ui_cache {
            Some((p, w, h, _, _)) => p != key.0 || w != key.1 || h != key.2,
            None => true,
        };
        if stale {
            if let Some((_, _, _, old_b, old_g)) = self.ui_cache.take() {
                unsafe {
                    if !old_g.is_null() {
                        GdipDeleteGraphics(old_g);
                    }
                    if !old_b.is_null() {
                        GdipDisposeImage(old_b);
                    }
                }
            }
            unsafe {
                let mut bmp: *mut c_void = std::ptr::null_mut();
                if GdipCreateBitmapFromScan0(cv.w, cv.h, stride, PIXEL_FORMAT_32BPP_ARGB, cv.buf.as_mut_ptr(), &mut bmp) == 0 && !bmp.is_null() {
                    let mut g: *mut c_void = std::ptr::null_mut();
                    if GdipGetImageGraphicsContext(bmp, &mut g) == 0 && !g.is_null() {
                        GdipSetTextRenderingHint(g, 5);
                        self.ui_cache = Some((key.0, key.1, key.2, bmp, g));
                    } else {
                        GdipDisposeImage(bmp);
                    }
                }
            }
        }
        let g = match self.ui_cache {
            Some((_, _, _, _, g)) if !g.is_null() => g,
            _ => return,
        };
        unsafe {
            // GDI+ 每个 Create 都要收返回值：失败时句柄是空的，再丢给 DrawString
            // 就是一次“参数非法 / 空指针解引用”，而且随机会崩在 gdiplus 内部
            let mut brush: *mut c_void = std::ptr::null_mut();
            if GdipCreateSolidFill(argb, &mut brush) != 0 || brush.is_null() {
                return;
            }
            let mut sf: *mut c_void = std::ptr::null_mut();
            if GdipCreateStringFormat(0, 0, &mut sf) != 0 || sf.is_null() {
                GdipDeleteBrush(brush);
                return;
            }
            GdipSetStringFormatAlign(sf, a);
            GdipSetStringFormatLineAlign(sf, 0);
            let rect = RectF { x: rx as f32, y: y as f32, w: rw.max(1) as f32, h };
            GdipDrawString(g, wide.as_ptr(), wide.len() as i32, font, &rect, sf, brush);
            GdipDeleteStringFormat(sf);
            GdipDeleteBrush(brush);
        }
    }
}

/// GDI+ 的 Family / Font / 临时 Bitmap / Graphics 都是原生句柄，不会跟着 Rust 的 Vec 自动回收。
/// 以前没写 Drop，进程里每次重建 Assets 就漏一批；现在统一在这里还回去。
impl Drop for Assets {
    fn drop(&mut self) {
        unsafe {
            if let Some((_, _, _, b, g)) = self.ui_cache.take() {
                if !g.is_null() {
                    GdipDeleteGraphics(g);
                }
                if !b.is_null() {
                    GdipDisposeImage(b);
                }
            }
            for (_, f) in self.fonts.drain() {
                if !f.is_null() {
                    GdipDeleteFont(f);
                }
            }
            if !self.family.is_null() {
                GdipDeleteFontFamily(self.family);
                self.family = std::ptr::null_mut();
            }
        }
    }
}

