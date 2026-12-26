// 原生 Win32 控制面板：自绘 UI（Canvas 光栅 + GDI+ 文字），双缓冲、无闪烁、零依赖
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::assets::Assets;
use crate::canvas::{self, Canvas, Col};
use crate::config::Config;
use crate::scene::Align;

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

const TITLE: &str = "VK 双屏控制台";

/// 把已经收起的窗口叫回来（由 /show 请求触发，跳进程可靠）
pub fn show_main() {
    unsafe {
        if APP.is_null() {
            return;
        }
        let a = app();
        if a.hwnd != 0 {
            ShowWindow(a.hwnd, 9);
            SetForegroundWindow(a.hwnd);
        }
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
            let t = wide(TITLE);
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

#[derive(Clone, Copy, PartialEq)]
enum Cmd {
    Theme(usize),
    Fps(u32),
    ColdP(&'static str),
    PanelP(&'static str),
    FitCold,
    FitBox,
    PickColdImg,
    PickColdVid,
    PickBoxImg,
    PickBoxVid,
    Restart,
    OpenDir,
    Reset,
    Rot,
    Hide,
    Quit,
    None,
}

const W: i32 = 1100;
const H: i32 = 720;

/* ---------- 颜色 ---------- */
fn cbg1() -> Col {
    [8, 11, 17]
}
fn cbg2() -> Col {
    [14, 20, 31]
}
fn cpanel() -> Col {
    [14, 19, 28]
}
fn ccard() -> Col {
    [23, 29, 40]
}
fn ccardhover() -> Col {
    [34, 42, 56]
}
fn cborder() -> Col {
    [42, 51, 67]
}
fn ctext() -> Col {
    [233, 239, 247]
}
fn cdim() -> Col {
    [136, 150, 170]
}
fn cok() -> Col {
    [104, 222, 148]
}

fn mix(a: Col, b: Col, t: f32) -> Col {
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as i32,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as i32,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as i32,
    ]
}

struct App {
    ui: Arc<Mutex<UiData>>,
    hits: Vec<( Rect, Cmd)>,
    cv: Canvas,
    assets: Assets,
    scale: f32,
    pw: i32,
    ph: i32,
    hover: Cmd,
    hwnd: Hwnd,
    hicon: Hs,
}

static mut APP: *mut App = std::ptr::null_mut();
fn app() -> &'static mut App {
    unsafe { &mut *APP }
}

static mut SCALE: f32 = 1.0;
fn s(v: i32) -> i32 {
    unsafe { (v as f32 * SCALE).round() as i32 }
}

fn rnd(cv: &mut Canvas, r: Rect, rad: i32, col: Col, a: f32) {
    let rad = rad.max(0);
    let (x, y, w, h) = (r.l, r.t, r.r - r.l, r.b - r.t);
    if w <= 0 || h <= 0 {
        return;
    }
    if rad == 0 || w <= 2 * rad || h <= 2 * rad {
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

fn grad(cv: &mut Canvas, r: Rect, c1: Col, c2: Col, a: f32) {
    let h = (r.b - r.t).max(1);
    for i in 0..h {
        let t = i as f32 / (h as f32 - 1.0).max(1.0);
        cv.rect(r.l, r.t + i, r.r - r.l, 1, mix(c1, c2, t), a);
    }
}

fn card(cv: &mut Canvas, r: Rect, fillc: Col, borderc: Col) {
    rnd(cv, r, s(14), borderc, 1.0);
    rnd(
        cv,
        Rect::new(r.l + s(1), r.t + s(1), r.r - s(1), r.b - s(1)),
        s(13),
        fillc,
        1.0,
    );
}

fn txt(a: &mut App, x: i32, y: i32, t: &str, px: i32, col: Col, align: Align, bold: bool) {
    let sc = a.scale;
    let px = (px as f32 * sc).round() as i32;
    a.assets.draw_text(&mut a.cv, x, y, t, px, col, align, bold);
}

fn blit(dst: &mut Canvas, src: &[u8], sw: i32, sh: i32, r: Rect) {
    let (dw, dh) = (r.r - r.l, r.b - r.t);
    if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 || src.len() < (sw * sh * 4) as usize {
        return;
    }
    for y in 0..dh {
        let sy = ((y as f64 * sh as f64 / dh as f64) as i32).min(sh - 1);
        for x in 0..dw {
            let sx = ((x as f64 * sw as f64 / dw as f64) as i32).min(sw - 1);
            let si = ((sy * sw + sx) * 4) as usize;
            let b = src[si] as f32 / 255.0;
            let g = src[si + 1] as f32 / 255.0;
            let rr = src[si + 2] as f32 / 255.0;
            dst.px(
                r.l + x,
                r.t + y,
                [(rr * 255.0) as i32, (g * 255.0) as i32, (b * 255.0) as i32],
                1.0,
            );
        }
    }
}

fn accent(a: &App) -> Col {
    let k = {
        let u = a.ui.lock().unwrap();
        u.cfg.theme.clone()
    };
    crate::theme::get(&k).major
}

fn chip(a: &mut App, r: Rect, t: &str, on: bool, cmd: Cmd, acc: Col) {
    let hovered = a.hover == cmd;
    let fillc = if on {
        mix(ccard(), acc, 0.22)
    } else if hovered {
        ccardhover()
    } else {
        ccard()
    };
    let borderc = if on {
        mix(acc, cborderc_bg(), 0.15)
    } else if hovered {
        mix(cborder(), ctext(), 0.18)
    } else {
        cborder()
    };
    card(&mut a.cv, r, fillc, borderc);
    let px = if (r.r - r.l) < s(140) { 17 } else { 18 };
    let cy = r.t + (r.b - r.t) / 2 - s(px) / 2 - s(1);
    txt(
        a,
        (r.l + r.r) / 2,
        cy,
        t,
        px,
        if on { mix(acc, ctext(), 0.55) } else { ctext() },
        Align::Center,
        on,
    );
    a.hits.push((r, cmd));
}

fn cborderc_bg() -> Col {
    [10, 14, 21]
}

fn label(a: &mut App, x: i32, y: i32, t: &str, acc: Col) {
    a.cv.rect(x, y + s(3), s(3), s(14), acc, 1.0);
    txt(a, x + s(12), y, t, 15, cdim(), Align::Left, false);
}

fn hex_label(a: &mut App, x: i32, y: i32, t: &str) {
    txt(a, x, y, t, 13, mix(cdim(), cbg1(), 0.45), Align::Left, false);
}

fn paint(hwnd: Hwnd, hdc: Hdc) {
    let a = app();
    let mut pr = Rect::new(0, 0, 0, 0);
    unsafe { GetClientRect(hwnd, &mut pr) };
    let pw = pr.r.max(1);
    let ph = pr.b.max(1);
    a.pw = pw;
    a.ph = ph;
    if a.cv.w != pw || a.cv.h != ph {
        a.cv = Canvas::new(pw, ph);
    }
    a.hits.clear();

    let (cfg, status, online, cw, ch, bw, bh, coldbuf, boxbuf) = {
        let u = a.ui.lock().unwrap();
        (u.cfg.clone(), u.status.clone(), u.online, u.cw, u.ch, u.bw, u.bh, u.cold.clone(), u.boxf.clone())
    };
    let acc = crate::theme::get(&cfg.theme).major;

    /* 背景：竖向渐变 + 顶部一层淡淡的光 */
    grad(&mut a.cv, Rect::new(0, 0, pw, ph), cbg1(), cbg2(), 1.0);
    a.cv.rect(0, 0, pw, s(120), mix(acc, cbg1(), 0.93), 1.0);

    /* 顶栏 */
    grad(&mut a.cv, Rect::new(0, 0, pw, s(78)), mix(cpanel(), acc, 0.06), cpanel(), 1.0);
    a.cv.rect(0, s(77), pw, s(1), mix(cborder(), acc, 0.35), 1.0);
    a.cv.rect(0, s(76), pw, s(2), acc, 0.35);

    /* logo 方块 */
    let lg = Rect::new(s(24), s(18), s(66), s(60));
    rnd(&mut a.cv, lg, s(11), mix(ccard(), acc, 0.30), 1.0);
    a.cv.rect(lg.l + s(7), lg.t + s(7), s(13), s(13), acc, 1.0);
    a.cv.rect(lg.l + s(7), lg.t + s(25), s(28), s(10), mix(acc, ctext(), 0.35), 1.0);
    txt(a, s(80), s(16), TITLE, 26, ctext(), Align::Left, true);
    txt(a, s(82), s(48), "Rust 引擎 · 原生窗口 · 不占 GPU · 后台常驻", 13, cdim(), Align::Left, false);

    /* 状态胶囊 */
    let stw = s(300);
    let sp_ = Rect::new(s(1076) - stw - s(148), s(22), s(1076) - s(148), s(56));
    rnd(&mut a.cv, sp_, s(16), mix(ccard(), if online { cok() } else { cdim() }, 0.16), 1.0);
    rnd(&mut a.cv, sp_, s(16), if online { mix(cok(), cbg1(), 0.55) } else { cborder() }, 1.0);
    a.cv.disc(sp_.l as f64 + s(18) as f64, (sp_.t + (sp_.b - sp_.t) / 2) as f64, s(4) as f64, if online { cok() } else { cdim() }, 1.0);
    let short = status.clone();
    txt(a, sp_.l + s(30), sp_.t + s(9), &short, 13, if online { mix(cok(), ctext(), 0.5) } else { cdim() }, Align::Left, false);

    /* 右上两个按钮：隐藏到后台 / 退出 */
    let hid = Rect::new(s(1076) - s(140), s(22), s(1076) - s(74), s(56));
    let hovh = a.hover == Cmd::Hide;
    card(&mut a.cv, hid, if hovh { ccardhover() } else { ccard() }, cborder());
    txt(a, (hid.l + hid.r) / 2, hid.t + s(7), "隐藏", 15, ctext(), Align::Center, false);
    a.hits.push((hid, Cmd::Hide));

    let q = Rect::new(s(1076) - s(66), s(22), s(1076), s(56));
    let hovq = a.hover == Cmd::Quit;
    card(&mut a.cv, q, if hovq { mix(ccard(), [200, 70, 80], 0.35) } else { ccard() }, if hovq { [200, 80, 90] } else { cborder() });
    txt(a, (q.l + q.r) / 2, q.t + s(7), "退出", 15, ctext(), Align::Center, false);
    a.hits.push((q, Cmd::Quit));

    /* ---- 左栏 ---- */
    label(a, s(24), s(94), "主题配色", acc);
    let names = ["冰川蓝", "极光青", "熔岩橙", "赛博紫", "极简白"];
    for i in 0..5 {
        let x = s(24 + i as i32 * 108);
        let r = Rect::new(x, s(116), x + s(100), s(160));
        let on = cfg.theme == crate::theme::KEYS[i];
        let hov = a.hover == Cmd::Theme(i);
        card(
            &mut a.cv,
            r,
            if on {
                mix(ccard(), acc, 0.20)
            } else if hov {
                ccardhover()
            } else {
                ccard()
            },
            if on { acc } else { cborder() },
        );
        let th = crate::theme::get(crate::theme::KEYS[i]);
        rnd(&mut a.cv, Rect::new(r.l + s(9), r.t + s(11), r.l + s(33), r.t + s(35)), s(6), th.bg, 1.0);
        rnd(&mut a.cv, Rect::new(r.l + s(9), r.t + s(11), r.l + s(33), r.t + s(19)), s(3), th.major, 1.0);
        txt(a, r.l + s(39), r.t + s(10), names[i], 15, ctext(), Align::Left, false);
        a.hits.push((r, Cmd::Theme(i)));
    }

    label(a, s(24), s(176), "帧率（每块屏独立推送）", acc);
    for (i, f) in [15u32, 30, 60].iter().enumerate() {
        let x = s(24 + i as i32 * 96);
        let r = Rect::new(x, s(198), x + s(84), s(240));
        chip(a, r, &format!("{} fps", f), cfg.fps == *f, Cmd::Fps(*f), acc);
    }

    label(a, s(24), s(256), "冷头 480×480 版面", acc);
    let colds: [(&'static str, &str); 4] = [("analog", "指针"), ("big", "大字"), ("gauge", "仪表"), ("media", "视频")];
    for (i, (k, lb)) in colds.iter().enumerate() {
        let x = s(24 + i as i32 * 134);
        let r = Rect::new(x, s(278), x + s(122), s(322));
        chip(a, r, lb, cfg.cold_scene.is_none() && cfg.cold == *k, Cmd::ColdP(k), acc);
    }

    label(
        a,
        s(24),
        s(338),
        &format!(
            "机箱屏 960×360 版面（推屏前旋转 90°·{}）",
            if cfg.panel_rotate == "ccw" { "逆时针" } else { "顺时针" }
        ),
        acc,
    );
    let panels: [(&'static str, &str); 4] = [("monitor", "监控"), ("clock", "时钟"), ("graph", "曲线"), ("media", "图片")];
    for (i, (k, lb)) in panels.iter().enumerate() {
        let x = s(24 + i as i32 * 134);
        let r = Rect::new(x, s(360), x + s(122), s(404));
        chip(a, r, lb, cfg.panel_scene.is_none() && cfg.panel == *k, Cmd::PanelP(k), acc);
    }

    label(a, s(24), s(420), "换成自己的素材（图片 / 视频整屏替换）", acc);
    let cold_on = cfg.cold_fit != "contain";
    let box_on = cfg.box_fit != "contain";
    let picks: [(Cmd, String, i32, i32, bool); 6] = [
        (Cmd::PickColdImg, "冷头 · 换图片".into(), 0, 0, false),
        (Cmd::PickColdVid, "冷头 · 换视频".into(), 1, 0, false),
        (
            Cmd::FitCold,
            if cold_on { "冷头：铺满裁切".into() } else { "冷头：自适应".into() },
            2,
            0,
            cold_on,
        ),
        (Cmd::PickBoxImg, "机箱屏 · 换图片".into(), 0, 1, false),
        (Cmd::PickBoxVid, "机箱屏 · 换视频".into(), 1, 1, false),
        (
            Cmd::FitBox,
            if box_on { "机箱屏：铺满裁切".into() } else { "机箱屏：自适应".into() },
            2,
            1,
            box_on,
        ),
    ];
    for (cmd, lb, cx, cy, on) in picks {
        let x = s(24 + cx * 178);
        let y = s(442 + cy * 56);
        let r = Rect::new(x, y, x + s(170), y + s(46));
        chip(a, r, &lb, on, cmd, acc);
    }

    let acts: [(Cmd, &str, i32); 4] = [
        (Cmd::Restart, "重启推流", 0),
        (Cmd::OpenDir, "打开目录", 1),
        (Cmd::Reset, "恢复默认", 2),
        (Cmd::Rot, "翻转方向", 3),
    ];
    for (cmd, lb, i) in acts {
        let x = s(24 + i * 138);
        let r = Rect::new(x, s(556), x + s(128), s(600));
        chip(a, r, lb, false, cmd, acc);
    }

    hex_label(
        a,
        s(24),
        s(614),
        "点 X 只是收起窗口，推流照旧；再点桌面图标就能叫回来。要真退出按右上角「退出」。",
    );
    hex_label(
        a,
        s(24),
        s(638),
        "改完立即生效，屏上 1~2 秒刷新；素材直接用任意目录里的文件，不复制、不转码。",
    );

    /* ---- 右栏：预览 ---- */
    let cp = Rect::new(s(596), s(88), s(1076), s(300));
    card(&mut a.cv, cp, mix(cpanel(), ccard(), 0.5), cborder());
    txt(a, cp.l + s(18), cp.t + s(12), "冷头实时预览", 15, ctext(), Align::Left, true);
    txt(a, cp.l + s(130), cp.t + s(14), "480 × 480", 12, cdim(), Align::Left, false);
    let cr = Rect::new(cp.l + s(18), cp.t + s(38), cp.l + s(178), cp.t + s(198));
    rnd(&mut a.cv, cr, s(8), canvas::c(0, 0, 0), 1.0);
    blit(&mut a.cv, &coldbuf, cw as i32, ch as i32, Rect::new(cr.l + s(1), cr.t + s(1), cr.r - s(1), cr.b - s(1)));
    let x0 = cr.r + s(24);
    txt(a, x0, cp.t + s(44), &format!("{} fps", cfg.fps), 22, mix(acc, ctext(), 0.35), Align::Left, true);
    txt(a, x0, cp.t + s(76), "每块屏独立推送", 13, cdim(), Align::Left, false);
    txt(
        a,
        x0,
        cp.t + s(108),
        if cold_on { "画面：铺满裁切" } else { "画面：自适应" },
        15,
        ctext(),
        Align::Left,
        false,
    );
    txt(
        a,
        x0,
        cp.t + s(134),
        if cfg.panel_rotate == "ccw" { "机箱屏旋转：逆时针" } else { "机箱屏旋转：顺时针" },
        15,
        cdim(),
        Align::Left,
        false,
    );
    if !online {
        txt(a, x0, cp.t + s(166), "等待设备…", 13, cdim(), Align::Left, false);
    }

    let bp = Rect::new(s(596), s(310), s(1076), s(520));
    card(&mut a.cv, bp, mix(cpanel(), ccard(), 0.5), cborder());
    txt(a, bp.l + s(18), bp.t + s(12), "机箱屏实时预览", 15, ctext(), Align::Left, true);
    txt(a, bp.l + s(150), bp.t + s(14), "960 × 360", 12, cdim(), Align::Left, false);
    let br = Rect::new(bp.l + s(18), bp.t + s(38), bp.r - s(18), bp.b - s(14));
    rnd(&mut a.cv, br, s(8), canvas::c(0, 0, 0), 1.0);
    blit(&mut a.cv, &boxbuf, bw as i32, bh as i32, Rect::new(br.l + s(1), br.t + s(1), br.r - s(1), br.b - s(1)));

    let hp = Rect::new(s(596), s(530), s(1076), s(648));
    card(&mut a.cv, hp, mix(mix(cpanel(), acc, 0.10), ccard(), 0.5), mix(cborder(), acc, 0.25));
    txt(a, hp.l + s(18), hp.t + s(12), "怎么改", 15, mix(accent(a), ctext(), 0.4), Align::Left, true);
    let tips = [
        "· 左边点版面直接换，换图 / 换视频用下面按钮",
        "· 机箱屏按横屏 960×360 出图，推屏前自动旋转 90°",
        "· 要加字段、改字号位置，直接跟我说一句",
    ];
    for (i, t) in tips.iter().enumerate() {
        txt(a, hp.l + s(18), hp.t + s(38) + s(20) * i as i32, t, 13, cdim(), Align::Left, false);
    }

    /* 一次贴到窗口 */
    let bi = BitmapInfo {
        hdr: BmiHeader {
            size: std::mem::size_of::<BmiHeader>() as u32,
            w: pw,
            h: -ph,
            planes: 1,
            bits: 32,
            comp: 0,
            size_image: (pw * ph * 4) as u32,
            xppm: 0,
            yppm: 0,
            used: 0,
            important: 0,
        },
        colors: [0],
    };
    unsafe {
        StretchDIBits(hdc, 0, 0, pw, ph, 0, 0, pw, ph, a.cv.buf.as_ptr() as *const c_void, &bi, 0, 0x00CC_0020);
    }
}

fn json_escape(p: &str) -> String {
    p.replace('\\', "\\\\").replace('"', "\\\"")
}

fn scene_json(kind: &str, cold: bool, path: &str) -> String {
    let p = json_escape(path);
    if cold {
        format!(
            "{{\"w\":480,\"h\":480,\"bg\":\"black\",\"items\":[{{\"type\":\"{k}\",\"x\":0,\"y\":0,\"w\":480,\"h\":480,\"path\":\"{p}\",\"fit\":\"cover\"}},{{\"type\":\"rect\",\"x\":0,\"y\":260,\"w\":480,\"h\":220,\"color\":\"black\",\"alpha\":0.38}},{{\"type\":\"text\",\"x\":240,\"y\":292,\"text\":\"{{hh}}:{{mm}}\",\"color\":\"white\",\"align\":\"center\",\"px\":72,\"bold\":true}},{{\"type\":\"text\",\"x\":240,\"y\":404,\"text\":\"CPU {{cpu}}%  {{cpu_temp}}   GPU {{gpu_util}}%  {{gpu_temp}}\",\"color\":\"white\",\"align\":\"center\",\"px\":22}}]}}",
            k = kind,
            p = p
        )
    } else {
        format!(
            "{{\"w\":960,\"h\":360,\"bg\":\"bg\",\"items\":[{{\"type\":\"{k}\",\"x\":0,\"y\":0,\"w\":430,\"h\":360,\"path\":\"{p}\",\"fit\":\"cover\"}},{{\"type\":\"rect\",\"x\":360,\"y\":0,\"w\":600,\"h\":360,\"color\":\"black\",\"alpha\":0.55}},{{\"type\":\"text\",\"x\":470,\"y\":26,\"text\":\"{{time}}\",\"color\":\"white\",\"align\":\"left\",\"px\":64,\"bold\":true}},{{\"type\":\"text\",\"x\":470,\"y\":112,\"text\":\"{{date}}\",\"color\":\"dim\",\"align\":\"left\",\"px\":20}},{{\"type\":\"text\",\"x\":470,\"y\":170,\"text\":\"CPU {{cpu}}%\",\"color\":\"cpu\",\"align\":\"left\",\"px\":22}},{{\"type\":\"text\",\"x\":470,\"y\":216,\"text\":\"GPU {{gpu_util}}%\",\"color\":\"gpu\",\"align\":\"left\",\"px\":22}},{{\"type\":\"text\",\"x\":470,\"y\":262,\"text\":\"内存 {{ram}}%\",\"color\":\"ram\",\"align\":\"left\",\"px\":22}},{{\"type\":\"text\",\"x\":470,\"y\":308,\"text\":\"{{cpu_temp}}   {{gpu_temp}}\",\"color\":\"dim\",\"align\":\"left\",\"px\":18}}]}}",
            k = kind,
            p = p
        )
    }
}

fn pick_file(hwnd: Hwnd, video: bool) -> Option<String> {
    let mut buf = [0u16; 1024];
    let filter: Vec<u16> = if video {
        wide("视频 (*.mp4;*.mkv;*.webm)\0*.mp4;*.mkv;*.webm\0所有文件\0*.*\0")
    } else {
        wide("图片 (*.png;*.jpg;*.jpeg;*.bmp;*.gif)\0*.png;*.jpg;*.jpeg;*.bmp;*.gif\0所有文件\0*.*\0")
    };
    let title = wide(if video { "选择视频文件" } else { "选择图片文件" });
    let mut ofn = OpenFileNameW {
        size: std::mem::size_of::<OpenFileNameW>() as u32,
        owner: hwnd,
        inst: 0,
        filter: filter.as_ptr(),
        cust_filter: std::ptr::null_mut(),
        max_cust: 0,
        filter_index: 1,
        file: buf.as_mut_ptr(),
        max_file: buf.len() as u32,
        file_title: std::ptr::null_mut(),
        max_title: 0,
        init_dir: std::ptr::null(),
        title: title.as_ptr(),
        flags: 0x0000_1800 | 0x0008_0000,
        file_offset: 0,
        file_ext: 0,
        def_ext: std::ptr::null(),
        cust_data: 0,
        hook: 0,
        template: std::ptr::null(),
        reserved: std::ptr::null_mut(),
        reserved2: 0,
        flags_ex: 0,
    };
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let n = buf.iter().position(|c| *c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buf[..n]))
}

fn hit_test(a: &App, x: i32, y: i32) -> Cmd {
    for (r, c) in a.hits.iter() {
        if r.has(x, y) {
            return *c;
        }
    }
    Cmd::None
}

fn on_click(hwnd: Hwnd, px: i32, py: i32) {
    let a = app();
    let hit = hit_test(a, px, py);
    if hit == Cmd::None {
        return;
    }
    let dir = {
        let u = a.ui.lock().unwrap();
        u.cfg_path.parent().unwrap().to_path_buf()
    };
    match hit {
        Cmd::Hide => unsafe {
            ShowWindow(hwnd, 0);
        },
        Cmd::Quit => unsafe {
            tray_remove(a);
            DestroyWindow(hwnd);
        },
        Cmd::OpenDir => unsafe {
            let op = wide("open");
            let p = wide(&dir.to_string_lossy());
            ShellExecuteW(hwnd, op.as_ptr(), p.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
        },
        Cmd::Restart => {
            a.ui.lock().unwrap().restart_requested = true;
        }
        Cmd::PickColdImg | Cmd::PickColdVid | Cmd::PickBoxImg | Cmd::PickBoxVid => {
            let video = hit == Cmd::PickColdVid || hit == Cmd::PickBoxVid;
            let cold = hit == Cmd::PickColdImg || hit == Cmd::PickColdVid;
            if let Some(path) = pick_file(hwnd, video) {
                let js = scene_json(if video { "video" } else { "image" }, cold, &path);
                let mut u = a.ui.lock().unwrap();
                if cold {
                    u.cfg.cold_scene = Some(js);
                } else {
                    u.cfg.panel_scene = Some(js);
                }
                u.cfg.save(&u.cfg_path);
            }
        }
        _ => {
            let mut u = a.ui.lock().unwrap();
            match hit {
                Cmd::Theme(i) => u.cfg.theme = crate::theme::KEYS[i].to_string(),
                Cmd::Fps(f) => u.cfg.fps = f,
                Cmd::ColdP(k) => {
                    u.cfg.cold = k.to_string();
                    u.cfg.cold_scene = None;
                }
                Cmd::PanelP(k) => {
                    u.cfg.panel = k.to_string();
                    u.cfg.panel_scene = None;
                }
                Cmd::FitCold => {
                    u.cfg.cold_fit = if u.cfg.cold_fit == "cover" { "contain".into() } else { "cover".into() };
                }
                Cmd::FitBox => {
                    u.cfg.box_fit = if u.cfg.box_fit == "cover" { "contain".into() } else { "cover".into() };
                }
                Cmd::Rot => {
                    u.cfg.panel_rotate = if u.cfg.panel_rotate == "ccw" { "cw".into() } else { "ccw".into() };
                }
                Cmd::Reset => {
                    u.cfg.cold = "analog".into();
                    u.cfg.panel = "monitor".into();
                    u.cfg.cold_scene = None;
                    u.cfg.panel_scene = None;
                }
                _ => {}
            }
            u.cfg.save(&u.cfg_path);
        }
    }
}

/* ---------- 托盘 ---------- */
const WM_TRAY: u32 = 0x8001;

fn tray_add(a: &App) {
    if a.hicon == 0 {
        return;
    }
    let mut nid = NotifyIconDataW {
        cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
        hwnd: a.hwnd,
        uid: 1,
        flags: 0x1 | 0x2 | 0x4,
        callback: WM_TRAY,
        hicon: a.hicon,
        tip: [0; 128],
        state: 0,
        state_mask: 0,
        info: [0; 256],
        timeout_or_version: 0,
        info_title: [0; 64],
        info_flags: 0,
        guid: [0; 16],
        balloon_icon: 0,
    };
    let tip = wide("VK 双屏控制台 · 双击打开");
    for i in 0..tip.len().min(127) {
        nid.tip[i] = tip[i];
    }
    unsafe {
        Shell_NotifyIconW(0, &mut nid);
    }
}

fn tray_remove(a: &App) {
    let mut nid = NotifyIconDataW {
        cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
        hwnd: a.hwnd,
        uid: 1,
        flags: 0,
        callback: 0,
        hicon: 0,
        tip: [0; 128],
        state: 0,
        state_mask: 0,
        info: [0; 256],
        timeout_or_version: 0,
        info_title: [0; 64],
        info_flags: 0,
        guid: [0; 16],
        balloon_icon: 0,
    };
    unsafe {
        Shell_NotifyIconW(2, &mut nid);
    }
}

extern "system" fn wndproc(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        0x000F => {
            let mut ps = PaintStruct { hdc: 0, f_erase: 0, rc: Rect::new(0, 0, 0, 0), f_inc: 0, rg: [0; 4] };
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            paint(hwnd, hdc);
            unsafe { EndPaint(hwnd, &ps) };
            0
        }
        0x0014 => 1,
        0x0113 => {
            unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
            0
        }
        0x0200 => {
            let a = app();
            let x = (l & 0xffff) as i32;
            let y = ((l >> 16) & 0xffff) as i32;
            let h = hit_test(a, x, y);
            if h != a.hover {
                a.hover = h;
                unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
            }
            0
        }
        0x0202 => {
            let x = (l & 0xffff) as i32;
            let y = ((l >> 16) & 0xffff) as i32;
            on_click(hwnd, x, y);
            0
        }
        WM_TRAY => {
            let ev = l as u32 & 0xffff;
            if ev == 0x0202 || ev == 0x0203 {
                unsafe {
                    ShowWindow(hwnd, 9);
                    SetForegroundWindow(hwnd);
                }
            }
            0
        }
        // 点 X：只收起窗口进托盘，推流继续
        0x0010 => {
            unsafe {
                ShowWindow(hwnd, 0);
            }
            let a = app();
            tray_add(a);
            0
        }
        0x0002 => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

pub fn run(ui: Arc<Mutex<UiData>>) {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    unsafe {
        let dpi = GetDpiForSystem() as f64;
        let mut sc = if dpi > 0.0 { dpi / 96.0 } else { 1.0 } as f32;
        let sw = GetSystemMetrics(0) as f64;
        let sh = GetSystemMetrics(1) as f64;
        let fit = ((sh - 140.0) / H as f64).min((sw - 80.0) / W as f64) as f32;
        if sc > fit {
            sc = fit;
        }
        if sc < 1.0 {
            sc = 1.0;
        }
        let pw = (W as f32 * sc) as i32;
        let ph = (H as f32 * sc) as i32;

        let ico_path = wide(&dir.join("app.ico").to_string_lossy());
        let hicon = LoadImageW(0, ico_path.as_ptr(), 1, 0, 0, 0x10 | 0x40);

        let a = Box::new(App {
            ui,
            hits: Vec::new(),
            cv: Canvas::new(pw, ph),
            assets: Assets::new(dir.clone(), false),
            scale: sc,
            pw,
            ph,
            hover: Cmd::None,
            hwnd: 0,
            hicon,
        });
        APP = Box::into_raw(a);
        SCALE = sc;

        let inst = GetModuleHandleW(std::ptr::null());
        let cls_name = wide("VKPanelWnd4");
        let wc = WndClassW {
            style: 3,
            wndproc: wndproc as usize,
            cls_extra: 0,
            wnd_extra: 0,
            hinst: inst,
            icon: hicon,
            cursor: LoadCursorW(0, 32512 as *const u16),
            bkgnd: 0,
            menu: std::ptr::null(),
            name: cls_name.as_ptr(),
        };
        RegisterClassW(&wc);
        let title = wide(TITLE);
        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            title.as_ptr(),
            0x00CA_0000 | 0x1000_0000,
            (sw as i32 - pw) / 2,
            ((sh as i32 - ph) / 2).max(20),
            pw,
            ph,
            0,
            0,
            inst,
            std::ptr::null_mut(),
        );
        app().hwnd = hwnd;
        if hicon != 0 {
            SendMessageW(hwnd, 0x0080, 1, hicon); // WM_SETICON big
            SendMessageW(hwnd, 0x0080, 0, hicon); // WM_SETICON small
        }
        ShowWindow(hwnd, 5);
        UpdateWindow(hwnd);
        SetTimer(hwnd, 1, 300, 0);
        let mut m = Msg { hwnd: 0, message: 0, w: 0, l: 0, time: 0, x: 0, y: 0, priv_: 0 };
        while GetMessageW(&mut m, 0, 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
