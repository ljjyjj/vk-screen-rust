// 原生 Win32 控制台：自绘 UI（Canvas 光栅 + GDI+ 文字），双缓冲、无闪烁、零依赖
//
// 设计稿（GPT 出的那张）：左侧导航栅 + 双屏预览卡 + 场景设置 / 显示选项 + 底部状态栅。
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

/// 窗口线程的退出路径也要留痕：排查"进程无声消失"时，看看最后是 WM_CLOSE、WM_DESTROY 还是什么都没写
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
/// 只读一个原子 HWND，绝不从别的线程碰 APP（APP 归窗口线程独占，跨线程取 &'static mut 是 UB）。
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

static mut APP: *mut App = std::ptr::null_mut();
fn app() -> &'static mut App {
    unsafe { &mut *APP }
}

/// 窗口句柄：唯一允许被别的线程读取的东西（原子量，只读）
static HWND: AtomicIsize = AtomicIsize::new(0);

static mut SCALE: f32 = 1.0;
fn s(v: i32) -> i32 {
    unsafe { (v as f32 * SCALE).round() as i32 }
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

/* ---------------- 控件 ---------------- */

/// kind: 0 主按钮 1 次按钮 2 危险 3 软色
#[inline(never)]
fn button(a: &mut App, r: Rect, label: &str, kind: u8, cmd: Cmd, p: &Pal) {
    let hov = a.hover == cmd;
    let (fill, ln, tc) = match kind {
        0 => (
            if hov { mix(p.accd, p.acc, 0.30) } else { p.accd },
            mix(p.acc, p.accd, 0.40),
            [246, 250, 255],
        ),
        2 => (
            if hov { mix(p.red, p.bg1, 0.10) } else { mix(p.red, p.bg1, 0.28) },
            mix(p.red, p.bg1, 0.05),
            [255, 238, 236],
        ),
        3 => (
            if hov { mix(p.card2, p.acc, 0.18) } else { mix(p.card, p.acc, 0.10) },
            mix(p.line, p.acc, 0.35),
            p.txt,
        ),
        _ => (
            if hov { p.card2 } else { p.card },
            if hov { mix(p.line, p.txt, 0.22) } else { p.line },
            p.txt,
        ),
    };
    cardr(&mut a.cv, r, fill, ln, s(9));
    tcx(a, r, label, 14, tc, kind == 0);
    a.hits.push((r, cmd));
}

fn toggle(a: &mut App, r: Rect, on: bool, cmd: Cmd, p: &Pal) {
    // r 是整行可点区域，开关实际画在它垂直居中位置
    let tw = s(46);
    let th = s(24);
    let tr = Rect::new(r.l, r.cy() - th / 2, r.l + tw, r.cy() + th / 2);
    let track = if on { mix(p.acc, p.accd, 0.30) } else { mix(p.side, p.line, 0.55) };
    rnd(&mut a.cv, tr, th / 2, if on { track } else { p.line }, 1.0);
    rnd(&mut a.cv, tr.inset(s(1)), th / 2 - s(1), track, 1.0);
    let kr = th / 2 - s(3);
    let kx = if on { tr.r - s(3) - kr } else { tr.l + s(3) + kr };
    dot(&mut a.cv, kx, tr.cy(), kr, if on { [255, 255, 255] } else { p.dim });
    a.hits.push((r, cmd));
}

fn radio(a: &mut App, r: Rect, on: bool, label: &str, cmd: Cmd, p: &Pal) {
    let rr = s(8);
    let cx = r.l + rr;
    let cy = r.cy();
    a.cv.circle(cx as f64, cy as f64, rr as f64, s(2), if on { p.acc } else { p.line }, 1.0);
    if on {
        dot(&mut a.cv, cx, cy, rr - s(2), p.acc);
    }
    tlx(a, r.l + s(24), r, label, 13, if on { p.txt } else { p.dim }, false);
    a.hits.push((r, cmd));
}

fn dropdown(a: &mut App, r: Rect, value: &str, id: u8, opts: Vec<&'static str>, sel: usize, p: &Pal) {
    let hov = a.hover == Cmd::Drop(id);
    let open = a.open_drop == id;
    cardr(
        &mut a.cv,
        r,
        if open || hov { p.card2 } else { p.side },
        if open { mix(p.line, p.acc, 0.45) } else { p.line },
        s(8),
    );
    tlx(a, r.l + s(12), r, value, 13, p.txt, false);
    // 小三角
    let (cx, cy) = (r.r - s(14), r.cy());
    line(&mut a.cv, cx - s(4), cy - s(2), cx, cy + s(3), s(2), p.dim);
    line(&mut a.cv, cx, cy + s(3), cx + s(4), cy - s(2), s(2), p.dim);
    a.hits.push((r, Cmd::Drop(id)));
    a.drops.push((r, id, opts, sel));
}

/// 展开的下拉列表：整页画完后再叠上去，保证在最上层
#[inline(never)]
fn drop_overlay(a: &mut App, p: &Pal) {
    let od = a.open_drop;
    if od == 255 {
        return;
    }
    let mut found: Option<(Rect, Vec<&'static str>, usize)> = None;
    for (r, id, opts, sel) in a.drops.iter() {
        if *id == od {
            found = Some((*r, opts.clone(), *sel));
        }
    }
    let (anchor, opts, sel) = match found {
        Some(v) => v,
        None => return,
    };
    let row_h = s(34);
    let wpad = s(8);
    let h = row_h * opts.len() as i32 + wpad * 2;
    let lw = (anchor.w().max(s(176))).max(s(120));
    let list = Rect::new(anchor.l, anchor.b + s(4), anchor.l + lw, anchor.b + s(4) + h);
    // 投影
    rnd(&mut a.cv, Rect::new(list.l + s(4), list.t + s(5), list.r + s(4), list.b + s(5)), s(10), [0, 0, 0], 0.45);
    cardr(&mut a.cv, list, p.card2, mix(p.line, p.acc, 0.35), s(10));
    for (i, o) in opts.iter().enumerate() {
        let ir = Rect::new(
            list.l + s(4),
            list.t + wpad + row_h * i as i32,
            list.r - s(4),
            list.t + wpad + row_h * (i as i32 + 1),
        );
        let on = i == sel;
        let hov = a.hover == Cmd::Pick(od, i as u8);
        if on || hov {
            rnd(&mut a.cv, ir, s(6), if on { mix(p.card2, p.acc, 0.22) } else { mix(p.card2, p.txt, 0.07) }, 1.0);
        }
        tlx(a, ir.l + s(10), ir, o, 13, if on { mix(p.acc, p.txt, 0.55) } else { p.txt }, on);
        if on {
            icon(&mut a.cv, ir.r - s(22), ir.cy() - s(7), s(14), 6, p.acc);
        }
        a.hits.push((ir, Cmd::Pick(od, i as u8)));
    }
}

/// 缩略图：等比铺进圆角框
#[inline(never)]
fn thumb(a: &mut App, r: Rect, src: &[u8], sw: i32, sh: i32, rad: i32, cover: bool) {
    if sw <= 0 || sh <= 0 || src.len() < (sw as usize * sh as usize * 4) {
        rnd(&mut a.cv, r, rad, [0, 0, 0], 1.0);
        return;
    }
    blit_fit(&mut a.cv, src, sw, sh, r, rad, cover);
}

fn in_round(px: i32, py: i32, w: i32, h: i32, rad: i32) -> bool {
    let r = rad.max(0);
    if r == 0 {
        return true;
    }
    let cx = if px < r {
        r
    } else if px >= w - r {
        w - 1 - r
    } else {
        return true;
    };
    let cy = if py < r {
        r
    } else if py >= h - r {
        h - 1 - r
    } else {
        return true;
    };
    let dx = (px - cx) as f64;
    let dy = (py - cy) as f64;
    dx * dx + dy * dy <= (r as f64) * (r as f64)
}

/// 把 src 等比塞进 r：cover=铺满裁切，false=完整显示（留黑边）
#[inline(never)]
fn blit_fit(dst: &mut Canvas, src: &[u8], sw: i32, sh: i32, r: Rect, rad: i32, cover: bool) {
    let (dw, dh) = (r.w(), r.h());
    if dw <= 0 || dh <= 0 || sw <= 0 || sh <= 0 || src.len() < (sw as usize * sh as usize * 4) {
        return;
    }
    if !cover {
        rnd(dst, r, rad, [6, 8, 12], 1.0);
    }
    let (vis_w, vis_h) = if cover {
        let sc = (dw as f64 / sw as f64).max(dh as f64 / sh as f64);
        ((dw as f64 / sc).min(sw as f64), (dh as f64 / sc).min(sh as f64))
    } else {
        let sc = (dw as f64 / sw as f64).min(dh as f64 / sh as f64);
        (sw as f64 * sc, sh as f64 * sc)
    };
    // cover：画面铺满整个 r，源图裁一块；contain：画面缩到 r 里居中，源图整张
    let (draw_w, draw_h, src_w, src_h) = if cover {
        (dw, dh, vis_w, vis_h)
    } else {
        ((vis_w as i32).max(1), (vis_h as i32).max(1), sw as f64, sh as f64)
    };
    let ox = r.l + (dw - draw_w) / 2;
    let oy = r.t + (dh - draw_h) / 2;
    let sx0 = (sw as f64 - src_w) / 2.0;
    let sy0 = (sh as f64 - src_h) / 2.0;
    for y in 0..draw_h {
        for x in 0..draw_w {
            if !in_round(x, y, draw_w, draw_h, rad) {
                continue;
            }
            let sx = (sx0 + x as f64 * src_w / draw_w as f64) as i32;
            let sy = (sy0 + y as f64 * src_h / draw_h as f64) as i32;
            let sx = sx.clamp(0, sw - 1);
            let sy = sy.clamp(0, sh - 1);
            let si = ((sy as i64 * sw as i64 + sx as i64) * 4) as usize;
            if si + 3 >= src.len() {
                continue;
            }
            dst.px(ox + x, oy + y, [src[si + 2] as i32, src[si + 1] as i32, src[si] as i32], 1.0);
        }
    }
}

/* ---------------- 文案常量 ---------------- */

const COLD_KEYS: [&str; 4] = ["analog", "big", "gauge", "media"];
const COLD_OPTS: [&str; 4] = ["模拟指针", "大字时钟", "仪表盘", "图片 / 视频"];
const BOX_KEYS: [&str; 4] = ["monitor", "clock", "graph", "media"];
const BOX_OPTS: [&str; 4] = ["显示监控", "时钟", "曲线", "图片 / 视频"];
const FPS_OPTS: [&str; 3] = ["15 FPS", "30 FPS", "60 FPS"];

fn idx_of(keys: &[&str], v: &str) -> usize {
    keys.iter().position(|k| *k == v).unwrap_or(0)
}

fn fmt_up(secs: u64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    if d > 0 {
        format!("{} 天 {} 小时 {} 分钟", d, h, m)
    } else if h > 0 {
        format!("{} 小时 {} 分钟", h, m)
    } else {
        format!("{} 分钟", m)
    }
}

fn proc_mem_mb() -> u32 {
    #[repr(C)]
    struct Pmc {
        cb: u32,
        faults: u32,
        peak_ws: usize,
        ws: usize,
        quota_peak_paged: usize,
        quota_paged: usize,
        quota_peak_np: usize,
        quota_np: usize,
        pagefile: usize,
        peak_pagefile: usize,
    }
    extern "system" {
        fn K32GetProcessMemoryInfo(h: isize, c: *mut Pmc, cb: u32) -> i32;
        fn GetCurrentProcess() -> isize;
    }
    let mut c = Pmc {
        cb: std::mem::size_of::<Pmc>() as u32,
        faults: 0,
        peak_ws: 0,
        ws: 0,
        quota_peak_paged: 0,
        quota_paged: 0,
        quota_peak_np: 0,
        quota_np: 0,
        pagefile: 0,
        peak_pagefile: 0,
    };
    let cb = c.cb;
    unsafe {
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, cb);
    }
    (c.ws / 1_048_576) as u32
}

/* ---------------- 页面 ---------------- */

struct Ctx {
    online: bool,
    devices: u32,
    cw: i32,
    ch: i32,
    bw: i32,
    bh: i32,
    frames: u64,
    fps: u32,
    fails: u64,
    up: u64,
    cpu: i32,
    running: bool,
}

#[inline(never)]
fn sidebar(a: &mut App, p: &Pal) {
    let sb = Rect::new(0, 0, s(SIDE_W), s(H));
    a.cv.rect(sb.l, sb.t, sb.w(), sb.h(), p.side, 1.0);
    a.cv.rect(sb.r - s(1), sb.t, s(1), sb.h(), p.line, 1.0);

    let items: [(&str, u8); 4] = [("主页", 0), ("场景", 1), ("设置", 2), ("关于", 3)];
    for (i, (lb, kind)) in items.iter().enumerate() {
        let y = TOP_H + 12 + (i as i32) * 92;
        let r = R(8, y, SIDE_W - 8, y + 84);
        let on = a.page == i as u8;
        let hov = a.hover == Cmd::Nav(i as u8);
        if on {
            rnd(&mut a.cv, r, s(12), mix(p.card, p.acc, 0.16), 1.0);
            a.cv.rect(r.l, r.t + s(16), s(3), r.h() - s(32), p.acc, 1.0);
        } else if hov {
            rnd(&mut a.cv, r, s(12), mix(p.side, p.txt, 0.05), 1.0);
        }
        let ic = if on { p.acc } else { p.dim };
        icon(&mut a.cv, r.cx() - s(11), r.t + s(14), s(22), *kind, ic);
        let ty = r.t + s(46);
        let lab = Rect::new(r.l, ty, r.r, ty + s(24));
        tcx(a, lab, lb, 13, if on { p.txt } else { p.dim }, on);
        a.hits.push((r, Cmd::Nav(i as u8)));
    }
}

#[inline(never)]
fn topbar(a: &mut App, p: &Pal) {
    let tb = Rect::new(0, 0, s(W), s(TOP_H));
    grad_v(&mut a.cv, tb, mix(p.side, p.acc, 0.06), p.side, 1.0);
    a.cv.rect(0, s(TOP_H - 1), s(W), s(1), p.line, 1.0);

    // logo 方块
    let lg = R(24, 14, 54, 44);
    rnd(&mut a.cv, lg, s(9), mix(p.card2, p.acc, 0.30), 1.0);
    icon(&mut a.cv, lg.l + s(6), lg.t + s(6), s(18), 4, p.acc);

    let r1 = R(66, 8, 600, 36);
    tlx(a, r1.l, r1, "VK 双屏控制台", 17, p.txt, true);
    let r2 = R(66, 30, 600, 52);
    tlx(a, r2.l, r2, &format!("v{} · Rust 引擎 · 后台常驼 · 不占 GPU", env!("CARGO_PKG_VERSION")), 12, p.dim2, false);
}

#[inline(never)]
fn statusbar(a: &mut App, p: &Pal, c: &Ctx) {
    let sb = Rect::new(s(SIDE_W), s(H - BOT_H), s(W), s(H));
    a.cv.rect(sb.l, sb.t, sb.w(), sb.h(), mix(p.side, p.bg1, 0.4), 1.0);
    a.cv.rect(sb.l, sb.t, sb.w(), s(1), p.line, 1.0);

    let good = c.online && c.devices >= 2 && c.running;
    let col = if good { p.ok } else if !c.running { p.dim } else { [230, 180, 90] };
    let label = if !c.running {
        "已暂停推流"
    } else if !c.online {
        "正在连接设备…"
    } else if c.devices < 2 {
        "部分设备未连接"
    } else {
        "运行正常"
    };
    let cy = sb.cy();
    dot(&mut a.cv, s(SIDE_W + 26), cy, s(9), col);
    icon(&mut a.cv, s(SIDE_W + 20), cy - s(6), s(12), 6, [10, 14, 20]);
    let lr = Rect::new(s(SIDE_W + 42), sb.t, s(SIDE_W + 150), sb.b);
    tlx(a, lr.l, lr, label, 14, if good { mix(p.ok, p.txt, 0.35) } else { col }, true);

    let seps = [
        (190, format!("运行时长  {}", fmt_up(c.up))),
        (400, format!("渲染帧率  {} FPS", c.fps)),
        (555, format!("CPU 占用  {}%", c.cpu)),
        (680, format!("内存 {} MB", a.mem_mb)),
    ];
    for (x, t) in seps.iter() {
        let r = Rect::new(s(SIDE_W + *x), sb.t, s(SIDE_W + *x + 180), sb.b);
        tlx(a, r.l, r, t, 13, p.dim, false);
    }
    for x in [180, 390, 545, 670] {
        a.cv.rect(s(SIDE_W + x), sb.t + s(20), s(1), s(20), p.line, 1.0);
    }

    // 右侧三个按钮
    let by = sb.cy() - s(19);
    let bw = s(88);
    let bh = s(38);
    let x3 = s(W - 16) - bw;
    let x2 = x3 - s(10) - bw;
    let x1 = x2 - s(10) - bw;
    button(a, Rect::new(x1, by, x1 + bw, by + bh), "重启", 0, Cmd::Restart, p);
    button(a, Rect::new(x2, by, x2 + bw, by + bh), "最小化", 1, Cmd::Min, p);
    button(a, Rect::new(x3, by, x3 + bw, by + bh), "退出", 2, Cmd::Quit, p);
}

#[inline(never)]
fn device_card(
    a: &mut App,
    p: &Pal,
    r: Rect,
    name: &str,
    res: &str,
    online: bool,
    is_cold: bool,
    c: &Ctx,
) {
    card(&mut a.cv, r, p.card, p.line);
    // 标题行
    let head = Rect::new(r.l + s(16), r.t + s(10), r.r - s(16), r.t + s(40));
    icon(&mut a.cv, head.l, head.cy() - s(8), s(16), 4, p.acc);
    let nm = Rect::new(head.l + s(24), head.t, head.l + s(300), head.b);
    tlx(a, nm.l, nm, name, 14, p.txt, true);
    let rs = Rect::new(nm.l + s(24) + s(name.chars().count() as i32) * s(15), head.t, head.r, head.b);
    tlx(a, rs.l, rs, res, 12, p.dim2, false);

    let (dotc, st) = if online { (p.ok, "已连接") } else { (p.dim, "未检测到") };
    let sw = s(70);
    let st_r = Rect::new(head.r - sw, head.t, head.r, head.b);
    dot(&mut a.cv, st_r.r - s(52), st_r.cy(), s(4), dotc);
    tlx(a, st_r.r - s(42), st_r, st, 12, if online { mix(p.ok, p.txt, 0.3) } else { p.dim2 }, false);

    // 预览
    let body = Rect::new(r.l + s(16), r.t + s(46), r.r - s(16), r.b - s(16));
    if is_cold {
        let side = body.h().min(s(196));
        let pr = Rect::new(body.l, body.t + (body.h() - side) / 2, body.l + side, body.t + (body.h() - side) / 2 + side);
        rnd(&mut a.cv, pr.inset(s(1)), s(10), [0, 0, 0], 1.0);
        if c.cw > 0 && c.ch > 0 {
            thumb(a, pr, &a.cold_tmp.clone(), c.cw, c.ch, s(10), true);
        } else {
            let mid = Rect::new(pr.l, pr.cy() - s(10), pr.r, pr.cy() + s(10));
            tcx(a, mid, "等待画面…", 12, p.dim2, false);
        }
        // 右列信息
        let x = pr.r + s(18);
        let big = Rect::new(x, pr.t + s(6), r.r - s(16), pr.t + s(58));
        tlx(a, big.l, big, &format!("{}", c.fps), 42, mix(p.acc, p.txt, 0.35), true);
        let unit = Rect::new(x + s(52), pr.t + s(34), r.r - s(16), pr.t + s(58));
        tlx(a, unit.l, unit, "FPS", 13, p.dim2, false);
        let lines = [
            format!("分辨率  {} × {}", c.cw.max(480), c.ch.max(480)),
            format!("适配  {}", if a.cfg_fit_cold() { "覆盖 Cover" } else { "包含 Contain" }),
            format!("已推  {} 帧", c.frames / c.devices.max(1) as u64),
        ];
        for (i, t) in lines.iter().enumerate() {
            let lr = Rect::new(x, pr.t + s(68) + s(24) * i as i32, r.r - s(16), pr.t + s(68) + s(24) * i as i32 + s(20));
            tlx(a, lr.l, lr, t, 12, p.dim, false);
        }
    } else {
        let pr = Rect::new(body.l, body.t, body.r, body.b);
        rnd(&mut a.cv, pr.inset(s(1)), s(10), [0, 0, 0], 1.0);
        if c.bw > 0 && c.bh > 0 {
            thumb(a, pr, &a.box_tmp.clone(), c.bw, c.bh, s(10), true);
        } else {
            let mid = Rect::new(pr.l, pr.cy() - s(10), pr.r, pr.cy() + s(10));
            tcx(a, mid, "等待画面…", 12, p.dim2, false);
        }
        // 右下角叠一行统计
        let tag = Rect::new(pr.r - s(196), pr.b - s(34), pr.r - s(8), pr.b - s(8));
        rnd(&mut a.cv, tag, s(8), [8, 11, 18], 0.72);
        let tt = format!("{} fps · 失败 {}", c.fps, c.fails);
        tcx(a, tag, &tt, 11, mix(p.txt, p.dim, 0.2), false);
    }
}

#[inline(never)]
fn panel_head(a: &mut App, r: Rect, icon_kind: u8, label: &str, p: &Pal) {
    icon(&mut a.cv, r.l, r.cy() - s(9), s(18), icon_kind, p.acc);
    let lr = Rect::new(r.l + s(26), r.t, r.r, r.b);
    tlx(a, lr.l, lr, label, 15, p.txt, true);
}

#[inline(never)]
fn page_home(a: &mut App, p: &Pal, c: &Ctx) {
    let gap = 14;
    let cwid = (s(W - 16) - s(120) - s(gap)) / 2;
    let ca = Rect::new(s(120), s(TOP_H + 8), s(120) + cwid, s(TOP_H + 8 + 250));
    let cb = Rect::new(ca.r + s(gap), ca.t, s(W - 16), ca.b);
    device_card(a, p, ca, "屏 A · 水冷头屏", "480×480", c.online, true, c);
    device_card(a, p, cb, "屏 B · 机箱屏", "960×360", c.online && c.devices >= 2, false, c);

    let py = ca.b + s(12);
    let pb = s(H - BOT_H - 10);
    let p1 = Rect::new(s(120), py, ca.r, pb);
    let p2 = Rect::new(cb.l, py, s(W - 16), pb);

    /* ---- 场景设置 ---- */
    card(&mut a.cv, p1, p.card, p.line);
    panel_head(a, Rect::new(p1.l + s(20), p1.t + s(12), p1.r - s(20), p1.t + s(40)), 5, "场景设置", p);

    let x0 = p1.l + s(20);
    let inner_r = p1.r - s(20);

    // 冷屏场景
    let r1y = p1.t + s(52);
    let lab1 = Rect::new(x0, r1y, x0 + s(76), r1y + s(56));
    tlx(a, lab1.l, lab1, "冷屏场景", 13, p.dim, false);
    let th1 = Rect::new(x0 + s(76), r1y, x0 + s(76) + s(86), r1y + s(50));
    thumb(a, th1, &a.cold_tmp.clone(), c.cw, c.ch, s(8), true);
    let dd1 = Rect::new(th1.r + s(10), r1y + s(5), th1.r + s(10) + s(116), r1y + s(45));
    let cold_sel = if a.cfg_cold_scene() {
        3
    } else {
        idx_of(&COLD_KEYS, &a.cfg_cold())
    };
    dropdown(a, dd1, COLD_OPTS[cold_sel], 0, COLD_OPTS.to_vec(), cold_sel, p);
    let bt1 = Rect::new(dd1.r + s(10), dd1.t, dd1.r + s(10) + s(78), dd1.b);
    button(a, bt1, "选择…", 1, Cmd::PickCold, p);

    // 机箱屏场景
    let r2y = r1y + s(66);
    let lab2 = Rect::new(x0, r2y, x0 + s(76), r2y + s(56));
    tlx(a, lab2.l, lab2, "机箱屏场景", 13, p.dim, false);
    let th2 = Rect::new(x0 + s(76), r2y, x0 + s(76) + s(86), r2y + s(50));
    thumb(a, th2, &a.box_tmp.clone(), c.bw, c.bh, s(8), true);
    let dd2 = Rect::new(th2.r + s(10), r2y + s(5), th2.r + s(10) + s(116), r2y + s(45));
    let box_sel = if a.cfg_box_scene() {
        3
    } else {
        idx_of(&BOX_KEYS, &a.cfg_box())
    };
    dropdown(a, dd2, BOX_OPTS[box_sel], 1, BOX_OPTS.to_vec(), box_sel, p);
    let bt2 = Rect::new(dd2.r + s(10), dd2.t, dd2.r + s(10) + s(78), dd2.b);
    button(a, bt2, "选择…", 1, Cmd::PickBox, p);

    // 适配方式（两屏分开）
    let ry = r2y + s(66);
    let lr = Rect::new(x0, ry, x0 + s(76), ry + s(26));
    tlx(a, lr.l, lr, "冷屏适配", 13, p.dim, false);
    radio(a, Rect::new(x0 + s(76), ry, x0 + s(76) + s(102), ry + s(26)), a.cfg_fit_cold(), "覆盖 Cover", Cmd::FitCold(true), p);
    radio(a, Rect::new(x0 + s(186), ry, x0 + s(186) + s(110), ry + s(26)), !a.cfg_fit_cold(), "包含 Contain", Cmd::FitCold(false), p);

    let ry2 = ry + s(30);
    let lr2 = Rect::new(x0, ry2, x0 + s(76), ry2 + s(26));
    tlx(a, lr2.l, lr2, "机箱屏适配", 13, p.dim, false);
    radio(a, Rect::new(x0 + s(76), ry2, x0 + s(76) + s(102), ry2 + s(26)), a.cfg_fit_box(), "覆盖 Cover", Cmd::FitBox(true), p);
    radio(a, Rect::new(x0 + s(186), ry2, x0 + s(186) + s(110), ry2 + s(26)), !a.cfg_fit_box(), "包含 Contain", Cmd::FitBox(false), p);

    // 屏幕旋转
    let ry3 = ry2 + s(32);
    let lr3 = Rect::new(x0, ry3, x0 + s(76), ry3 + s(26));
    tlx(a, lr3.l, lr3, "机箱旋转", 13, p.dim, false);
    let rot = a.cfg_rot();
    radio(a, Rect::new(x0 + s(76), ry3, x0 + s(76) + s(58), ry3 + s(26)), rot == "none", "正常", Cmd::Rot(0), p);
    radio(a, Rect::new(x0 + s(140), ry3, x0 + s(140) + s(72), ry3 + s(26)), rot == "cw", "顺时针", Cmd::Rot(1), p);
    radio(a, Rect::new(x0 + s(216), ry3, x0 + s(216) + s(84), ry3 + s(26)), rot == "ccw", "逆时针", Cmd::Rot(2), p);

    let note = Rect::new(x0, p1.b - s(30), inner_r, p1.b - s(10));
    tlx(a, note.l, note, "「选择…」换成本地图片或视频，整屏替换；改完立即生效，1~2 秒后屏上能看到。", 11, p.dim2, false);

    /* ---- 显示选项 ---- */
    card(&mut a.cv, p2, p.card, p.line);
    panel_head(a, Rect::new(p2.l + s(20), p2.t + s(12), p2.r - s(20), p2.t + s(40)), 2, "显示选项", p);
    let x2 = p2.l + s(20);
    let xr = p2.r - s(20);

    // 主题 + 帧率
    let ty = p2.t + s(54);
    let tl = Rect::new(x2, ty, x2 + s(70), ty + s(40));
    tlx(a, tl.l, tl, "主题风格", 13, p.dim, false);
    let theme_names: [&'static str; 5] = [
        crate::theme::get(crate::theme::KEYS[0]).name,
        crate::theme::get(crate::theme::KEYS[1]).name,
        crate::theme::get(crate::theme::KEYS[2]).name,
        crate::theme::get(crate::theme::KEYS[3]).name,
        crate::theme::get(crate::theme::KEYS[4]).name,
    ];
    let tsel = idx_of(&crate::theme::KEYS, &a.cfg_theme());
    let tdd = Rect::new(x2 + s(72), ty, x2 + s(72) + s(126), ty + s(40));
    dropdown(a, tdd, theme_names[tsel], 2, theme_names.to_vec(), tsel, p);

    let fl = Rect::new(tdd.r + s(16), ty, tdd.r + s(16) + s(70), ty + s(40));
    tlx(a, fl.l, fl, "帧率上限", 13, p.dim, false);
    let fsel = match a.cfg_fps() {
        15 => 0,
        60 => 2,
        _ => 1,
    };
    let fdd = Rect::new(fl.l + s(74), ty, xr, ty + s(40));
    dropdown(a, fdd, FPS_OPTS[fsel], 3, FPS_OK(), fsel, p);

    // 开关三连
    let mut ry = ty + s(58);
    let rows: [(Cmd, &str, bool, &str); 3] = [
        (Cmd::AutoStart, "自动启动", a.cfg_auto(), "程序起来后自动开始推流"),
        (Cmd::BootStart, "开机自启", a.boot_on(), "登录 Windows 后自动运行"),
        (Cmd::Temps, "温度显示", a.cfg_temps(), "屏上显示 CPU / GPU 温度"),
    ];
    for (cmd, lb, on, hint) in rows.iter() {
        let lr = Rect::new(x2, ry, x2 + s(70), ry + s(26));
        tlx(a, lr.l, lr, lb, 13, p.txt, false);
        toggle(a, Rect::new(x2 + s(74), ry, x2 + s(74) + s(52), ry + s(26)), *on, *cmd, p);
        let hr = Rect::new(x2 + s(136), ry, xr, ry + s(26));
        tlx(a, hr.l, hr, hint, 11, p.dim2, false);
        ry += s(40);
    }

    // 按钮排
    let by = ry + s(6);
    let bw = s(112);
    let bh = s(38);
    button(a, Rect::new(x2, by, x2 + bw, by + bh), "打开目录", 1, Cmd::OpenDir, p);
    button(a, Rect::new(x2 + bw + s(10), by, x2 + bw * 2 + s(10), by + bh), "打开日志", 1, Cmd::OpenLog, p);
    button(a, Rect::new(x2 + bw * 2 + s(20), by, x2 + bw * 2 + s(20) + s(120), by + bh), "恢复默认", 3, Cmd::Reset, p);

    let web = Rect::new(x2, by + s(50), xr, by + s(70));
    tlx(a, web.l, web, "网页控制台 http://127.0.0.1:8787 （可选，不装浏览器也能用本窗口）", 11, p.dim2, false);
}
