// 原生 Win32 控制台：自绘 UI（Canvas 光栅 + GDI+ 文字），双缓冲、无闪烁、零依赖
//
// 设计稿（GPT 出的那张）：左侧导航栏 + 双屏预览卡 + 场景设置 / 显示选项 + 底部状态栏。
// 这里全部用 Canvas 手绘 + 命中矩形实现，不嵌入任何浏览器控件：
//   · 双击 exe 直接出原生窗口，没有 cmd 黑框
//   · 整屏一次 StretchDIBits，双缓冲，不闪
//   · 命中矩形和绘制用同一套 s() 缩放，DPI 改了也不会点歪
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::assets::Assets;
use crate::canvas::{self, Canvas, Col};
use crate::config::Config;
use crate::scene::Align;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct UiData {
    pub cfg: Config,
    pub cfg_path: PathBuf,
    pub status: String,
    pub online: bool,
    pub cold: Vec<u8>,
    pub cw: u32,
    pub ch: u32,
    pub boxf: Vec<u8>,
    pub bw: u32,
    pub bh: u32,
    pub restart_requested: bool,
    pub frames: u64,
    pub fps: u32,
    pub fails: u64,
    pub devices: u32,
    pub cpu: i32,
    pub up: u64,
}

/// 渲染线程每 200ms 往窗口喂一次的统计量
pub struct Pub {
    pub frames: u64,
    pub fps: u32,
    pub fails: u64,
    pub devices: u32,
    pub cpu: i32,
    pub up: u64,
}

pub fn publish(
    ui: &Arc<Mutex<UiData>>,
    cold: &[u8],
    cw: u32,
    ch: u32,
    boxf: &[u8],
    bw: u32,
    bh: u32,
    status: &str,
    online: bool,
    ps: Pub,
) {
    if let Ok(mut u) = ui.lock() {
        u.cold.clear();
        u.cold.extend_from_slice(cold);
        u.cw = cw;
        u.ch = ch;
        u.boxf.clear();
        u.boxf.extend_from_slice(boxf);
        u.bw = bw;
        u.bh = bh;
        u.status = status.to_string();
        u.online = online;
        u.frames = ps.frames;
        u.fps = ps.fps;
        u.fails = ps.fails;
        u.devices = ps.devices;
        u.cpu = ps.cpu;
        u.up = ps.up;
    }
}

/* ---------------- Win32 ---------------- */

type Hwnd = isize;
type Hdc = isize;
type Hs = isize;

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}
impl Rect {
    fn new(l: i32, t: i32, r: i32, b: i32) -> Rect {
        Rect { l, t, r, b }
    }
    fn has(&self, x: i32, y: i32) -> bool {
        x >= self.l && x < self.r && y >= self.t && y < self.b
    }
    fn w(&self) -> i32 {
        self.r - self.l
    }
    fn h(&self) -> i32 {
        self.b - self.t
    }
    fn cx(&self) -> i32 {
        (self.l + self.r) / 2
    }
    fn cy(&self) -> i32 {
        (self.t + self.b) / 2
    }
    fn inset(&self, d: i32) -> Rect {
        Rect::new(self.l + d, self.t + d, self.r - d, self.b - d)
    }
}

#[repr(C)]
struct PaintStruct {
    hdc: Hdc,
    f_erase: i32,
    rc: Rect,
    f_inc: i32,
    rg: [i32; 4],
}
#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w: usize,
    l: isize,
    time: u32,
    x: i32,
    y: i32,
    priv_: u32,
}
#[repr(C)]
struct WndClassW {
    style: u32,
    wndproc: usize,
    cls_extra: i32,
    wnd_extra: i32,
    hinst: Hs,
    icon: Hs,
    cursor: Hs,
    bkgnd: Hs,
    menu: *const u16,
    name: *const u16,
}
#[repr(C)]
struct BmiHeader {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bits: u16,
    comp: u32,
    size_image: u32,
    xppm: i32,
    yppm: i32,
    used: u32,
    important: u32,
}
#[repr(C)]
struct BitmapInfo {
    hdr: BmiHeader,
    colors: [u32; 1],
}
#[repr(C)]
struct OpenFileNameW {
    size: u32,
    owner: Hwnd,
    inst: Hs,
    filter: *const u16,
    cust_filter: *mut u16,
    max_cust: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_title: u32,
    init_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    file_ext: u16,
    def_ext: *const u16,
    cust_data: isize,
    hook: isize,
    template: *const u16,
    reserved: *mut c_void,
    reserved2: u32,
    flags_ex: u32,
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    hwnd: Hwnd,
    uid: u32,
    flags: u32,
    callback: u32,
    hicon: Hs,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    timeout_or_version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: [u8; 16],
    balloon_icon: Hs,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Hwnd,
        menu: Hs,
        inst: Hs,
        param: *mut c_void,
    ) -> Hwnd;
    fn DefWindowProcW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
    fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
    fn UpdateWindow(h: Hwnd);
    fn GetMessageW(m: *mut Msg, h: Hwnd, f: u32, t: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostQuitMessage(c: i32);
    fn DestroyWindow(h: Hwnd) -> i32;
    fn SetTimer(h: Hwnd, id: usize, ms: u32, cb: usize) -> usize;
    fn InvalidateRect(h: Hwnd, r: *const Rect, erase: i32) -> i32;
    fn BeginPaint(h: Hwnd, ps: *mut PaintStruct) -> Hdc;
    fn EndPaint(h: Hwnd, ps: *const PaintStruct) -> i32;
    fn LoadCursorW(inst: Hs, name: *const u16) -> Hs;
    fn GetModuleHandleW(n: *const u16) -> Hs;
    fn SetProcessDPIAware() -> i32;
    fn SetProcessDpiAwarenessContext(c: isize) -> i32;
    fn GetClientRect(h: Hwnd, r: *mut Rect) -> i32;
    fn GetDpiForSystem() -> u32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn FindWindowW(class: *const u16, name: *const u16) -> Hwnd;
    fn SetForegroundWindow(h: Hwnd) -> i32;
    fn IsIconic(h: Hwnd) -> i32;
    fn SendMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
    fn PostMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> i32;
    fn AdjustWindowRectEx(r: *mut Rect, style: u32, menu: i32, ex: u32) -> i32;
    fn GetWindowLongPtrW(h: Hwnd, idx: i32) -> isize;
    fn SetWindowLongPtrW(h: Hwnd, idx: i32, v: isize) -> isize;
}

#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(
        hdc: Hdc,
        xd: i32,
        yd: i32,
        wd: i32,
        hd: i32,
        xs: i32,
        ys: i32,
        ws: i32,
        hs: i32,
        bits: *const c_void,
        bmi: *const BitmapInfo,
        usage: u32,
        rop: u32,
    ) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(h: Hwnd, attr: u32, pv: *const c_void, cb: u32) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(h: Hwnd, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> Hs;
    fn Shell_NotifyIconW(msg: u32, data: *mut NotifyIconDataW) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn LoadImageW(inst: Hs, name: *const u16, typ: u32, cx: i32, cy: i32, load: u32) -> Hs;
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> Hs;
    fn GetLastError() -> u32;
}

/// 全局单实例锁：同一台机器同时只允许跑一份（防止两份抢同一块 USB 屏）
pub fn single_instance() -> bool {
    unsafe {
        let name = wide("Local\\VK-Screen-Rust-SingleInstance");
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if h == 0 {
            return true; // 建不了锁就放行，别把人挡在门外
        }
        GetLastError() != 183 // ERROR_ALREADY_EXISTS
    }
}

/// 窗口线程的退出路径也要留痕：排查“进程无声消失”时，看看最后是 WM_CLOSE、WM_DESTROY 还是什么都没写
fn wlog(msg: &str) {
    use std::io::Write;
    let p = std::env::current_exe()
        .ok()
        .and_then(|x| x.parent().map(|d| d.join("push.log")));
    if let Some(p) = p {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = writeln!(f, "[WND] {}", msg);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

pub fn init_dpi() {
    unsafe {
        if SetProcessDpiAwarenessContext(-4) == 0 {
            SetProcessDPIAware();
        }
    }
}

fn title() -> String {
    format!("VK 双屏控制台 v{}", env!("CARGO_PKG_VERSION"))
}

/// 把已经收起的窗口叫回来。
/// 只读一个原子 HWND，绠不从别的线程碰窗口实例（实例指针在窗口线程的 GWLP_USERDATA 里）。
/// 真正的 ShowWindow 由窗口线程在自己的消息循环里做（WM_SHOWREQ）。
pub fn show_main() {
    let h = HWND.load(Ordering::SeqCst);
    if h == 0 {
        return;
    }
    unsafe {
        PostMessageW(h, WM_SHOWREQ, 0, 0);
    }
}

/// 请窗口线程结束消息循环（渲染线程收到 quit 后调用）。
/// 返回 false 表示窗口还不存在/已销毁，调用方需要自己兜底退出。
/// 走这条路而不是 std::process::exit，是为了让 run() 正常返回、所有 Drop 都跑到：
/// 句柄、GDI+ 对象、管道都能按顺序收掉。
pub fn request_quit() -> bool {
    let h = HWND.load(Ordering::SeqCst);
    if h == 0 {
        return false;
    }
    unsafe { PostMessageW(h, WM_REQQUIT, 0, 0) != 0 }
}

/// 已经有一份在跑？通过本机 8787 让它把窗口弹出来，然后新进程直接退出
pub fn activate_existing() -> bool {
    use std::io::{Read, Write};
    let mut ok = false;
    if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", 8787)) {
        let _ = s.set_read_timeout(Some(std::time::Duration::from_millis(800)));
        let req = b"GET /show HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n";
        if s.write_all(req).is_ok() {
            let mut buf = [0u8; 64];
            if s.read(&mut buf).unwrap_or(0) > 0 {
                ok = true;
            }
        }
    }
    if !ok {
        unsafe {
            let t = wide(&title());
            let h = FindWindowW(std::ptr::null(), t.as_ptr());
            if h != 0 {
                if IsIconic(h) != 0 {
                    ShowWindow(h, 9);
                } else {
                    ShowWindow(h, 5);
                }
                SetForegroundWindow(h);
                ok = true;
            }
        }
    }
    ok
}

/* ---------------- 指令 ---------------- */

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cmd {
    Nav(u8),
    Theme(usize),
    Fps(u32),
    ColdMode(&'static str),
    BoxMode(&'static str),
    Drop(u8),
    Pick(u8, u8),
    FitCold(bool),
    FitBox(bool),
    Rot(u8),
    PickCold,
    PickBox,
    Temps,
    AutoStart,
    BootStart,
    Restart,
    Min,
    Quit,
    Reset,
    OpenDir,
    OpenLog,
    OpenWeb,
    OpenRepo,
    None,
}

/* ---------------- 尺寸 & 配色 ---------------- */

const W: i32 = 1180;
const H: i32 = 760;
const SIDE_W: i32 = 104;
const TOP_H: i32 = 58;
const BOT_H: i32 = 60;

fn cbg1() -> Col {
    [11, 15, 24]
}
fn cbg2() -> Col {
    [7, 9, 14]
}

#[derive(Clone, Copy)]
struct Pal {
    bg1: Col,
    bg2: Col,
    side: Col,
    card: Col,
    card2: Col,
    line: Col,
    txt: Col,
    dim: Col,
    dim2: Col,
    ok: Col,
    red: Col,
    acc: Col,
    accd: Col,
}

fn mix(a: Col, b: Col, t: f32) -> Col {
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as i32,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as i32,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as i32,
    ]
}

fn pal(theme: &str) -> Pal {
    let t = crate::theme::get(theme);
    Pal {
        bg1: cbg1(),
        bg2: cbg2(),
        side: [12, 16, 25],
        card: [18, 23, 34],
        card2: [23, 29, 43],
        line: [36, 44, 60],
        txt: [234, 240, 248],
        dim: [148, 162, 182],
        dim2: [102, 116, 136],
        ok: [62, 208, 130],
        red: [225, 88, 76],
        acc: t.major,
        accd: mix(t.major, [14, 20, 34], 0.55),
    }
}

/* ---------------- 应用状态 ---------------- */

struct App {
    ui: Arc<Mutex<UiData>>,
    hits: Vec<(Rect, Cmd)>,
    drops: Vec<(Rect, u8, Vec<&'static str>, usize)>,
    cv: Canvas,
    assets: Assets,
    scale: f32,
    pw: i32,
    ph: i32,
    hover: Cmd,
    hwnd: Hwnd,
    hicon: Hs,
    page: u8,
    open_drop: u8,
    cold_tmp: Vec<u8>,
    box_tmp: Vec<u8>,
    mem_mb: u32,
    mem_at: Option<Instant>,
    boot: Option<bool>,
}

/* 窗口实例指针不放全局变量：
 *   static mut APP: *mut App 这种写法，意味着"任何线程、任何时刻"都能凭空拿到一个 &'static mut App。
 *   wndproc 在 WM_PAINT / WM_MOUSEMOVE / WM_LBUTTONUP / WM_CLOSE 都会取它，而消息是会重入的
 *   （模态文件对话框 GetOpenFileNameW 期间系统仍然派发绘制/鼠标消息），一旦重入就可能同时存在
 *   两个 &mut App —— 这正是"每次栈都不同的随机 0xC0000005"最典型的来源。
 *   现在把指针存进窗口自己的 GWLP_USERDATA：只有持有 HWND、且只在该窗口线程的消息处理里能取到，
 *   没有任何全局可变状态可供跨线程改写。 */
const GWLP_USERDATA: i32 = -21;

fn app_mut(hwnd: Hwnd) -> Option<&'static mut App> {
    if hwnd == 0 {
        return None;
    }
    let p = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut App;
    if p.is_null() {
        None
    } else {
        // 安全前提：该指针只在窗口线程的消息处理中取出，且窗口销毁前不会被释放
        Some(unsafe { &mut *p })
    }
}

/// 窗口句柄：唯一允许被别的线程读取的东西（原子量，只读）
static HWND: AtomicIsize = AtomicIsize::new(0);

/// 缩放系数用原子量存 f32 的位模式：设好一次之后只读。
/// 原来是 `static mut SCALE: f32`，绘制线程和布局读它时没有任何同步保证。
static SCALE_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3F80_0000); // 1.0f32

fn set_scale(v: f32) {
    if v.is_finite() && v > 0.1 {
        SCALE_BITS.store(v.to_bits(), Ordering::SeqCst);
    }
}

fn scale() -> f32 {
    f32::from_bits(SCALE_BITS.load(Ordering::SeqCst))
}

fn s(v: i32) -> i32 {
    (v as f32 * scale()).round() as i32
}
/// 逻辑坐标矩形 → 实际像素矩形（布局代码全用逻辑坐标写，改 DPI 只需要动 SCALE）
fn R(l: i32, t: i32, r: i32, b: i32) -> Rect {
    Rect::new(s(l), s(t), s(r), s(b))
}

/* ---------------- 基础绘制 ---------------- */

#[inline(never)]
fn rnd(cv: &mut Canvas, r: Rect, rad: i32, col: Col, a: f32) {
    let rad = rad.max(0).min((r.w() / 2).min(r.h() / 2));
    let (x, y, w, h) = (r.l, r.t, r.w(), r.h());
    if w <= 0 || h <= 0 {
        return;
    }
    if rad == 0 {
        cv.rect(x, y, w, h, col, a);
        return;
    }
    cv.rect(x + rad, y, w - 2 * rad, h, col, a);
    cv.rect(x, y + rad, w, h - 2 * rad, col, a);
    let rf = rad as f64;
    cv.disc(x as f64 + rf, y as f64 + rf, rf, col, a);
    cv.disc((x + w) as f64 - rf, y as f64 + rf, rf, col, a);
    cv.disc(x as f64 + rf, (y + h) as f64 - rf, rf, col, a);
    cv.disc((x + w) as f64 - rf, (y + h) as f64 - rf, rf, col, a);
}

#[inline(never)]
fn grad_v(cv: &mut Canvas, r: Rect, c1: Col, c2: Col, a: f32) {
    let h = r.h().max(1);
    for i in 0..h {
        let t = i as f32 / (h as f32 - 1.0).max(1.0);
        cv.rect(r.l, r.t + i, r.w(), 1, mix(c1, c2, t), a);
    }
}

/// 带 1px 描边的卡片
fn card(cv: &mut Canvas, r: Rect, fill: Col, line: Col) {
    let rad = s(12);
    rnd(cv, r, rad, line, 1.0);
    rnd(cv, r.inset(s(1)), rad - s(1), fill, 1.0);
}

fn cardr(cv: &mut Canvas, r: Rect, fill: Col, line: Col, rad: i32) {
    rnd(cv, r, rad, line, 1.0);
    rnd(cv, r.inset(s(1)), (rad - s(1)).max(0), fill, 1.0);
}

fn line(cv: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, wd: i32, col: Col) {
    cv.line(x0, y0, x1, y1, wd.max(1), col, 1.0);
}

fn txt(a: &mut App, x: i32, y: i32, t: &str, px: i32, col: Col, al: Align, bold: bool) {
    let sc = a.scale;
    let p = (px as f32 * sc).round() as i32;
    a.assets.draw_text(&mut a.cv, x, y, t, p, col, al, bold);
}

/// 在矩形里垂直居中画一行字
fn tcx(a: &mut App, r: Rect, t: &str, px: i32, col: Col, bold: bool) {
    let sc = a.scale;
    let y = r.cy() - ((px as f32 * sc).round() as i32) / 2 - s(1);
    txt(a, r.cx(), y, t, px, col, Align::Center, bold);
}

/// 左对齐、垂直居中
fn tlx(a: &mut App, x: i32, r: Rect, t: &str, px: i32, col: Col, bold: bool) {
    let sc = a.scale;
    let y = r.cy() - ((px as f32 * sc).round() as i32) / 2 - s(1);
    txt(a, x, y, t, px, col, Align::Left, bold);
}

fn dot(cv: &mut Canvas, cx: i32, cy: i32, r: i32, col: Col) {
    cv.disc(cx as f64, cy as f64, r as f64, col, 1.0);
}

/* ---------------- 图标（全部用线/圆拼，不依赖字体） ---------------- */

#[inline(never)]
fn icon(cv: &mut Canvas, x: i32, y: i32, sz: i32, kind: u8, col: Col) {
    let t = (sz / 10).max(2);
    let (cx, cy) = (x + sz / 2, y + sz / 2);
    match kind {
        // 0 主页
        0 => {
            line(cv, x, y + sz / 2, x + sz / 2, y, t, col);
            line(cv, x + sz / 2, y, x + sz, y + sz / 2, t, col);
            line(cv, x + sz / 5, y + sz / 2 - t, x + sz / 5, y + sz, t, col);
            line(cv, x + sz - sz / 5, y + sz / 2 - t, x + sz - sz / 5, y + sz, t, col);
            line(cv, x + sz / 5, y + sz - t, x + sz - sz / 5, y + sz - t, t, col);
        }
        // 1 场景（图片）
        1 => {
            line(cv, x, y + sz / 6, x + sz, y + sz / 6, t, col);
            line(cv, x, y + sz - sz / 6, x + sz, y + sz - sz / 6, t, col);
            line(cv, x, y + sz / 6, x, y + sz - sz / 6, t, col);
            line(cv, x + sz, y + sz / 6, x + sz, y + sz - sz / 6, t, col);
            dot(cv, x + sz / 4, y + sz / 3, (sz / 12).max(1), col);
            line(cv, x + sz / 6, y + sz - sz / 3, x + sz / 2, y + sz / 2 + sz / 12, t, col);
            line(cv, x + sz / 2, y + sz / 2 + sz / 12, x + sz - sz / 6, y + sz - sz / 3, t, col);
        }
        // 2 设置（齿轮）
        2 => {
            cv.circle(cx as f64, cy as f64, (sz as f64) * 0.40, t, col, 1.0);
            cv.circle(cx as f64, cy as f64, (sz as f64) * 0.12, t, col, 1.0);
            for i in 0..6 {
                let a = i as f64 * std::f64::consts::PI / 3.0;
                let (c, sn) = (a.cos(), a.sin());
                let r0 = sz as f64 * 0.40;
                let r1 = sz as f64 * 0.50;
                line(
                    cv,
                    cx + (c * r0) as i32,
                    cy + (sn * r0) as i32,
                    cx + (c * r1) as i32,
                    cy + (sn * r1) as i32,
                    t,
                    col,
                );
            }
        }
        // 3 关于（信息）
        3 => {
            cv.circle(cx as f64, cy as f64, (sz as f64) * 0.46, t, col, 1.0);
            dot(cv, cx, y + sz / 3, (sz / 10).max(1), col);
            line(cv, cx, y + sz / 2 + sz / 14, cx, y + sz - sz / 3, t, col);
        }
        // 4 显示器（屏）
        4 => {
            line(cv, x, y + sz / 5, x + sz, y + sz / 5, t, col);
            line(cv, x, y + sz - sz / 3, x + sz, y + sz - sz / 3, t, col);
            line(cv, x, y + sz / 5, x, y + sz - sz / 3, t, col);
            line(cv, x + sz, y + sz / 5, x + sz, y + sz - sz / 3, t, col);
            line(cv, cx, y + sz - sz / 3, cx, y + sz, t, col);
        }
        // 5 调色板（场景设置）
        5 => {
            cv.circle(cx as f64, cy as f64, (sz as f64) * 0.46, t, col, 1.0);
            dot(cv, cx - sz / 5, cy - sz / 5, (sz / 9).max(1), col);
            dot(cv, cx + sz / 5, cy - sz / 5, (sz / 9).max(1), col);
            dot(cv, cx - sz / 5, cy + sz / 5, (sz / 9).max(1), col);
        }
        // 6 勾
        6 => {
            line(cv, x + sz / 6, cy, cx, y + sz - sz / 3, t, col);
            line(cv, cx, y + sz - sz / 3, x + sz - sz / 6, y + sz / 4, t, col);
        }
        // 7 关闭（X）
        7 => {
            line(cv, x + sz / 5, y + sz / 5, x + sz - sz / 5, y + sz - sz / 5, t, col);
            line(cv, x + sz - sz / 5, y + sz / 5, x + sz / 5, y + sz - sz / 5, t, col);
        }
        // 8 刷新
        8 => {
            cv.arc(cx as f64, cy as f64, (sz as f64) * 0.38, -2.4, 1.6, t, col, 1.0);
            line(cv, cx + sz / 3, y + sz / 6, cx + sz / 3 + sz / 6, y + sz / 3, t, col);
            line(cv, cx + sz / 3, y + sz / 6, cx + sz / 6, y + sz / 3 + sz / 10, t, col);
        }
        // 9 电源
        9 => {
            cv.arc(cx as f64, cy as f64, (sz as f64) * 0.38, -1.2, 4.34, t, col, 1.0);
            line(cv, cx, y + sz / 8, cx, cy, t, col);
        }
        // 10 减号（最小化）
        10 => {
            line(cv, x + sz / 5, cy, x + sz - sz / 5, cy, t, col);
        }
        // 11 文件夹
        _ => {
            line(cv, x, y + sz / 4, x + sz / 2, y + sz / 4, t, col);
            line(cv, x + sz / 2, y + sz / 4, x + sz / 2 + sz / 8, y + sz / 3, t, col);
            line(cv, x, y + sz / 4, x, y + sz - sz / 5, t, col);
            line(cv, x + sz, y + sz / 3, x + sz, y + sz - sz / 5, t, col);
            line(cv, x, y + sz - sz / 5, x + sz, y + sz - sz / 5, t, col);
        }
    }
}


