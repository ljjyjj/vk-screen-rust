// VK 双屏引擎（Rust）：场景渲染 / 遥测 / 原生窗口 / 桥接调度
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod assets;
mod canvas;
mod clock;
mod config;
mod gui;
mod json;
mod push;
mod scene;
mod stats;
mod theme;
mod window;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn main() {
    // 单实例：内核互斥量兜底（比端口/窗口名可靠，开机同时双击也不会起来两份）
    if !window::single_instance() {
        window::activate_existing();
        trace_exit("single_instance 说已经有一份在跑，本次退出", 1);
        return;
    }
    if window::activate_existing() {
        trace_exit("8787 已有实例应答，本次退出", 2);
        return;
    }
    window::init_dpi();
    let exe = std::env::current_exe().unwrap();
    let mut dir: PathBuf = exe.parent().unwrap().to_path_buf();
    if !dir.join("push.js").exists() {
        if let Ok(cwd) = std::env::current_dir() {
            if cwd.join("push.js").exists() {
                dir = cwd;
            }
        }
    }
    let cfg_path = dir.join("config.json");
    let log = dir.join("push.log");

    // 崩溃/panic 自记：出事时把异常码、出错地址、调用栈写进 push.log，方便事后定位
    install_crash_handlers(&log);

    let cfg = config::Config::load(&cfg_path);
    cfg.save(&cfg_path);

    let st = Arc::new(Mutex::new(stats::Stats::default()));
    let hist = Arc::new(Mutex::new(stats::Hist::default()));
    let rt = Arc::new(Mutex::new(push::Runtime::default()));
    let sh = Arc::new(gui::Shared {
        cfg: Mutex::new(cfg.clone()),
        cfg_path: cfg_path.clone(),
        stats: st.clone(),
        hist: hist.clone(),
        rt: rt.clone(),
        preview_assets: Mutex::new(assets::Assets::new(dir.clone(), false)),
    });

    // 原生窗口共享状态
    let ui = Arc::new(Mutex::new(window::UiData {
        cfg: cfg.clone(),
        cfg_path: cfg_path.clone(),
        status: "启动中…".into(),
        online: false,
        cold: Vec::new(),
        cw: 0,
        ch: 0,
        boxf: Vec::new(),
        bw: 0,
        bh: 0,
        restart_requested: false,
        frames: 0,
        fps: 0,
        fails: 0,
        devices: 0,
        cpu: 0,
        up: 0,
    }));

    stats::spawn_sampler(st.clone());
    let gui_on = sh.cfg.lock().unwrap().gui;
    if gui_on {
        gui::serve(sh.clone(), 8787);
    }
    push::append_log(&log, &format!("boot vk-screen-rust | gui={}", gui_on));

    // config.json 热加载
    {
        let sh = sh.clone();
        std::thread::spawn(move || {
            let mut last = std::fs::metadata(&sh.cfg_path).and_then(|m| m.modified()).ok();
            loop {
                std::thread::sleep(Duration::from_millis(1500));
                let m = std::fs::metadata(&sh.cfg_path).and_then(|x| x.modified()).ok();
                if m != last {
                    last = m;
                    if let Ok(s) = std::fs::read_to_string(&sh.cfg_path) {
                        let mut c = sh.cfg.lock().unwrap();
                        let mut n = c.clone();
                        n.apply_text(&s);
                        *c = n;
                    }
                }
            }
        });
    }

    // fps 统计
    {
        let rt = rt.clone();
        std::thread::spawn(move || {
            let mut last = 0u64;
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let mut r = rt.lock().unwrap();
                // frames 是两块屏累加的推送次数，除一下才是单屏帧率
                let d = r.devs.len().max(1) as u64;
                r.fps = (r.frames.saturating_sub(last) / d) as u32;
                last = r.frames;
            }
        });
    }

    // 渲染 + 推流线程。句柄要留着：退出时必须 join 它，
    // 否则主线程直接返回会把正在写 USB 帧的线程连根拔掉（xHCI 可能整机僵死）。
    let render_h = {
        let sh = sh.clone();
        let rt = rt.clone();
        let st = st.clone();
        let hist = hist.clone();
        let ui = ui.clone();
        let dir = dir.clone();
        let log = log.clone();
        std::thread::spawn(move || {
            let mut assets = assets::Assets::new(dir.clone(), true);
            let mut cold = canvas::Canvas::new(480, 480);
            let mut boxc = canvas::Canvas::new(960, 360);
            let mut rotbuf: Vec<u8> = Vec::new();
            let mut tb: (i32, i32, Vec<u8>) = (0, 0, Vec::new());
            let test_bar = std::fs::read_to_string(dir.join("casecfg.json"))
                .ok()
                .map(|s| s.contains("\"testBar\":true") || s.contains("\"testBar\": true"))
                .unwrap_or(false);
            let mut bridge: Option<push::Bridge> = None;
            let mut next_spawn = Instant::now();
            let mut shown_devs = 0usize;
            let mut log_flush = Instant::now();
            let mut beat = Instant::now();
            let mut last_pub = Instant::now();
            let mut empty_since: Option<Instant> = None;
            let mut heal_tries = 0u32;
            let dbg = std::env::var("VKDBG").is_ok();
            let boot_at = Instant::now();

            loop {
                let t_frame = Instant::now();
                let quit_now = { rt.lock().unwrap().quit };
                if quit_now {
                    push::append_log(&log, "quit requested -> graceful shutdown");
                    trace_exit("quit 标志 -> 渲染线程优雅收桥，再请窗口线程收尾", 3);
                    if let Some(mut b) = bridge.take() {
                        b.retire();
                    }
                    // 桥已经 retire 完、帧循环马上退出：立 stopped 标志，
                    // 让窗口线程用「限时等待 + 兜底」确认没有线程在写 USB 帧了，再销毁窗口
                    push::RENDER_STOPPED.store(true, std::sync::atomic::Ordering::SeqCst);
                    // 这里**不能** std::process::exit：那会跳过所有 Drop（USB 管道、GDI+ 句柄、
                    // 文件句柄全部原地不管）。改成请窗口线程结束消息循环 → run() 正常返回 →
                    // 主线程收尾 → 进程自然退出。
                    if !window::request_quit() {
                        push::append_log(&log, "no window handle -> fallback exit(0)");
                        trace_exit("窗口不存在，兜底 process::exit", 6);
                        std::thread::sleep(Duration::from_millis(300));
                        std::process::exit(0);
                    }
                    break;
                }
                let mut restart = {
                    let mut r = rt.lock().unwrap();
                    let x = r.restart;
                    if x {
                        r.restart = false;
                        r.devs.clear();
                        r.ready = false;
                        r.frames = 0;
                    }
                    x
                };
                if let Ok(mut u) = ui.lock() {
                    if u.restart_requested {
                        u.restart_requested = false;
                        restart = true;
                    }
                }
                if restart {
                    push::append_log(&log, "restart requested -> respawn bridge");
                    if let Some(mut b) = bridge.take() {
                        // 优雅关管道等它自己退出，绝不强杀
                        b.retire();
                    }
                    next_spawn = Instant::now() + Duration::from_millis(1200);
                    shown_devs = 0;
                    // 手动重启要重新给满自愈次数，不然被上次的上限卡死
                    heal_tries = 0;
                    empty_since = None;
                }

                if let Some(b) = bridge.as_mut() {
                    if !b.alive() {
                        let code = b.exit_code();
                        push::append_log(&log, &format!("bridge exited: code={:?}", code));
                        if let Some(mut dead) = bridge.take() {
                            dead.retire();
                        }
                        {
                            let mut r = rt.lock().unwrap();
                            r.devs.clear();
                            r.ready = false;
                        }
                        next_spawn = Instant::now() + Duration::from_secs(2);
                        shown_devs = 0;
                    }
                }

                if bridge.is_none() && Instant::now() >= next_spawn {
                    match push::Bridge::spawn(&dir, rt.clone()) {
                        Ok(b) => bridge = Some(b),
                        Err(e) => {
                            push::append_log(&log, &format!("spawn fail {}", e));
                            next_spawn = Instant::now() + Duration::from_secs(3);
                        }
                    }
                }

                let cfg = sh.cfg.lock().unwrap().clone();
                let devs = { rt.lock().unwrap().devs.clone() };
                let ready = { rt.lock().unwrap().ready };

                if ready && devs.len() != shown_devs {
                    shown_devs = devs.len();
                    push::append_log(&log, &format!("ready devs={}", devs.len()));
                }

                // 自愈：桥起来了却一块屏都没枚举到（上一个桥的句柄还没放开），
                // 等 8 秒还没有就换一个新桥重来
                if ready && devs.is_empty() {
                    match empty_since {
                        None => empty_since = Some(Instant::now()),
                        Some(t0) => {
                            if t0.elapsed() > Duration::from_secs(20) {
                                if heal_tries >= 3 {
                                    if heal_tries == 3 {
                                        push::append_log(&log, "no device after 3 tries -> stop respawning, need manual restart");
                                        heal_tries += 1;
                                    }
                                    empty_since = None;
                                } else {
                                    heal_tries += 1;
                                push::append_log(&log, &format!("no device enumerated -> respawn bridge #{}", heal_tries));
                                if let Some(mut b) = bridge.take() {
                                    b.retire();
                                }
                                {
                                    let mut r = rt.lock().unwrap();
                                    r.devs.clear();
                                    r.ready = false;
                                }
                                next_spawn = Instant::now() + Duration::from_millis(1500);
                                shown_devs = 0;
                                empty_since = None;
                                }
                            }
                        }
                    }
                } else {
                    empty_since = None;
                }

                // 每帧都渲染（无设备时也给窗口出预览）
                let n = clock::now();
                let s = st.lock().unwrap().clone();
                hist.lock().unwrap().push(s.cpu, s.gpu_util);
                let h = hist.lock().unwrap().clone();
                let th = theme::get(&cfg.theme);
                let mut csc = sh.cold_scene();
                let mut psc = sh.panel_scene();
                assets.fps = cfg.fps;
                assets.gc_videos();
                // 两块屏各自的全屏（铺满裁切）开关，互不影响
                let cfit = if cfg.cold_fit == "contain" { scene::Fit::Contain } else { scene::Fit::Cover };
                let bfit = if cfg.box_fit == "contain" { scene::Fit::Contain } else { scene::Fit::Cover };
                for it in csc.items.iter_mut() {
                    if matches!(it.kind, scene::Kind::Image | scene::Kind::Video) {
                        it.fit = cfit;
                    }
                }
                for it in psc.items.iter_mut() {
                    if matches!(it.kind, scene::Kind::Image | scene::Kind::Video) {
                        it.fit = bfit;
                    }
                }
                if csc.w != cold.w || csc.h != cold.h {
                    cold = canvas::Canvas::new(csc.w.max(1), csc.h.max(1));
                }
                if psc.w != boxc.w || psc.h != boxc.h {
                    boxc = canvas::Canvas::new(psc.w.max(1), psc.h.max(1));
                }
                scene::render(&mut cold, &csc, &n, &s, &h, &th, &mut assets, cfg.show_temps);
                scene::render(&mut boxc, &psc, &n, &s, &h, &th, &mut assets, cfg.show_temps);

                if dbg {
                    let mut d = format!(
                        "cold {}x{} items={} bg={} | box {}x{} items={} bg={}\ncfg.cold_scene={:?}\ncfg.panel_scene={:?}\nboxsum={}\n",
                        csc.w, csc.h, csc.items.len(), csc.bg,
                        psc.w, psc.h, psc.items.len(), psc.bg,
                        cfg.cold_scene.is_some(), cfg.panel_scene.is_some(),
                        boxc.buf.iter().step_by(997).map(|v| *v as u64).sum::<u64>()
                    );
                    for l in &assets.log {
                        d.push_str(l);
                        d.push('\n');
                    }
                    let _ = std::fs::write(dir.join("dbg.txt"), d);
                }

                // 机箱屏面板是竖装、内容要横屏看：渲染按 960×360 出，推屏前旋转 90°
                if cfg.panel_rotate != "none" {
                    rotbuf = canvas::rot90(&boxc.buf, boxc.w, boxc.h, cfg.panel_rotate == "cw");
                }

                if ready && cfg.auto_start {
                    for d in &devs {
                        let mut ok = false;
                        if d.is_box && test_bar {
                            if tb.0 != d.w || tb.1 != d.h {
                                tb = (d.w, d.h, bars(d.w, d.h));
                            }
                            if let Some(b) = bridge.as_mut() {
                                ok = b.push(d.idx, d.w, d.h, &tb.2).is_ok();
                            }
                        } else {
                            let buf: &[u8] = if d.is_box {
                                if cfg.panel_rotate != "none" && rotbuf.len() == (d.w * d.h * 4) as usize {
                                    &rotbuf
                                } else {
                                    &boxc.buf
                                }
                            } else {
                                &cold.buf
                            };
                            if let Some(b) = bridge.as_mut() {
                                ok = b.push(d.idx, d.w, d.h, buf).is_ok();
                            }
                        }
                        let mut r = rt.lock().unwrap();
                        if ok {
                            r.frames += 1;
                        } else {
                            r.fails += 1;
                        }
                    }
                }

                // 给窗口喂预览（约 5Hz）
                if last_pub.elapsed() >= Duration::from_millis(200) {
                    let (fails, fps, frames) = {
                        let r = rt.lock().unwrap();
                        (r.fails, r.fps, r.frames)
                    };
                    let status = if !cfg.auto_start {
                        "○ 已暂停推流".to_string()
                    } else if ready {
                        format!("● 已连接 {} 块屏 · {} fps · 失败 {}", devs.len(), fps, fails)
                    } else {
                        "○ 正在连接屏…".to_string()
                    };
                    let cpu = st.lock().unwrap().cpu;
                    window::publish(
                        &ui,
                        &cold.buf,
                        cold.w as u32,
                        cold.h as u32,
                        &boxc.buf,
                        boxc.w as u32,
                        boxc.h as u32,
                        &status,
                        ready,
                        window::Pub {
                            frames,
                            fps,
                            fails,
                            devices: devs.len() as u32,
                            cpu,
                            up: boot_at.elapsed().as_secs(),
                        },
                    );
                    last_pub = Instant::now();
                }

                if log_flush.elapsed() > Duration::from_secs(20) && !assets.log.is_empty() {
                    for m in assets.log.drain(..) {
                        push::append_log(&log, &format!("[asset] {}", m));
                    }
                    log_flush = Instant::now();
                }

                // 心跳：每分钟一行。下次如果进程莫名消失，看心跳停在哪一刻就能判断
                // 是渲染线程自己停了，还是被外部（安全软件/系统）直接干掉
                if beat.elapsed() > Duration::from_secs(60) {
                    let (fr, dv) = {
                        let r = rt.lock().unwrap();
                        (r.frames, r.devs.len())
                    };
                    push::append_log(&log, &format!("[beat] frames={} devs={} pid={}", fr, dv, std::process::id()));
                    beat = Instant::now();
                }

                // 严格按设定帧率节拍，避免空转烧 CPU 也避免过度占用 USB 带宽
                let budget = Duration::from_millis((1000u64 / cfg.fps.max(1) as u64).max(1));
                if let Some(rest) = budget.checked_sub(t_frame.elapsed()) {
                    std::thread::sleep(rest);
                }
            }
        })
    };

    // 主线程跑窗口。注意：点「退出」/关窗会走到这里，别直接 return —— 先让渲染线程把桥优雅收掉，
    // 否则进程一没，USB 句柄落在半空，xHCI 有可能整机僵死。
    window::run(ui);
    push::append_log(&log, "window thread ended -> shutting down bridge");
    trace_exit("窗口线程结束（点退出/关窗/被销毁）", 4);
    {
        if let Ok(mut r) = rt.lock() {
            r.quit = true;
        }
    }
    // 等渲染线程自己收尾（它退出前会 retire() 桥：关管道 → 轮询 → 兜底），
    // join 之后再返回，进程结束这一刻 USB 这条线一定是干净的
    let _ = render_h.join();
    trace_exit("渲染线程已 join", 6);
    push::append_log(&log, "render thread joined -> clean exit");
    // 渲染线程在退出前已经 retire() 过桥（关管道 → 轮询 → 兜底 kill），
    // 这里只留一点时间让日志落盘，然后正常返回结束进程（所有 Drop 都会跑到）
    std::thread::sleep(Duration::from_millis(120));
    trace_exit("兜底：主线程正常返回", 5);
    close_crash_fd();
}

/// 正常退出时把崩溃日志句柄关掉；异常路径里不关（进程马上就没了，交给系统回收）。
/// 先立"已关闭"标志再换出句柄：探针那边先读标志，就不会出现
/// "读到旧句柄 → 探针 WriteFile 时句柄已被 CloseHandle、数值又被系统复用" 的脏写。
fn close_crash_fd() {
    extern "system" {
        fn CloseHandle(h: isize) -> i32;
    }
    CRASH_OFF.store(true, std::sync::atomic::Ordering::SeqCst);
    std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
    let h = CRASH_FD.swap(0, std::sync::atomic::Ordering::SeqCst);
    if h != 0 {
        unsafe {
            CloseHandle(h);
        }
    }
}

/* ---------------- 崩溃自记 ---------------- */

#[link(name = "kernel32")]
extern "system" {
    fn SetUnhandledExceptionFilter(f: usize) -> usize;
    fn RtlCaptureStackBackTrace(skip: u32, frames: u32, buf: *mut *mut std::ffi::c_void, hash: *mut u32) -> u16;
    fn WriteFile(h: isize, buf: *const std::ffi::c_void, n: u32, written: *mut u32, ov: *mut std::ffi::c_void) -> i32;
}

/// 崩溃时专用的日志句柄：启动时就打开好，异常处理里只做 WriteFile。
/// 异常里绝不能碰 Rust 的堆（malloc）——如果崩在堆锁内部，再分配就是二次崩溃，
/// 现场会被"探针自己"吃掉，看起来就变成"什么都没有就没了"。
static CRASH_FD: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// 正常退出已经关过句柄 → 探针从此不再写（防止句柄值被系统复用后写到别的内核对象上）
static CRASH_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static mut CRASH_BUF: [u8; 768] = [0; 768];

unsafe fn buf_push(buf: &mut [u8], pos: &mut usize, s: &[u8]) {
    let n = s.len().min(buf.len().saturating_sub(*pos));
    buf[*pos..*pos + n].copy_from_slice(&s[..n]);
    *pos += n;
}

unsafe fn buf_hex(buf: &mut [u8], pos: &mut usize, v: usize, digits: usize) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut i = digits;
    while i > 0 {
        i -= 1;
        let d = ((v >> (i * 4)) & 0xF) as usize;
        buf_push(buf, pos, &[HEX[d]]);
    }
}

#[repr(C)]
struct ExceptionRecord {
    code: u32,
    flags: u32,
    record: *mut std::ffi::c_void,
    address: *mut std::ffi::c_void,
    n_params: u32,
    _pad: u32,
    info: [u64; 15],
}

#[repr(C)]
struct ExceptionPointers {
    record: *mut ExceptionRecord,
    context: *mut std::ffi::c_void,
}

/// 记录"进程从哪条路径退出的"。排查无声退出时这是唯一靠得住的东西：
/// 每条退出路径都留一行 + 路径编号，事后看 push.log 就知道走的是哪一条。
fn trace_exit(why: &str, path: u32) {
    crash_log(&format!("[EXIT] path={} pid={} {}\n", path, std::process::id(), why));
}

fn crash_log(msg: &str) {
    use std::io::Write;
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let p = dir.join("push.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = f.write_all(msg.as_bytes());
    }
}

extern "system" fn on_fatal(info: *mut ExceptionPointers) -> i32 {
    unsafe {
        let buf = &mut *std::ptr::addr_of_mut!(CRASH_BUF);
        let mut p = 0usize;
        buf_push(buf, &mut p, b"[FATAL] unhandled exception code=0x");
        if !info.is_null() && !(*info).record.is_null() {
            let r = &*(*info).record;
            let base = exe_base();
            let rva = (r.address as usize).wrapping_sub(base);
            buf_hex(buf, &mut p, r.code as usize, 8);
            buf_push(buf, &mut p, b" rva=0x");
            buf_hex(buf, &mut p, rva, 8);
            if r.n_params >= 2 {
                buf_push(buf, &mut p, b" write_addr=0x");
                buf_hex(buf, &mut p, r.info[1] as usize, 16);
            }
            // 栈帧只记前 12 层：配合 add `-C link-arg=/MAP` 生成的 .map 才能翻回函数名
            let mut frames = [std::ptr::null_mut::<std::ffi::c_void>(); 12];
            let n = RtlCaptureStackBackTrace(2, 12, frames.as_mut_ptr(), std::ptr::null_mut());
            buf_push(buf, &mut p, b"\n  stack:");
            for i in 0..n as usize {
                buf_push(buf, &mut p, b" 0x");
                buf_hex(buf, &mut p, (frames[i] as usize).wrapping_sub(base), 16);
            }
        } else {
            buf_push(buf, &mut p, b"<no record>");
        }
        buf_push(buf, &mut p, b"\n");
        let h = if CRASH_OFF.load(std::sync::atomic::Ordering::Relaxed) {
            0
        } else {
            CRASH_FD.load(std::sync::atomic::Ordering::Relaxed)
        };
        if h != 0 {
            let mut written: u32 = 0;
            WriteFile(h, buf.as_ptr() as *const std::ffi::c_void, p as u32, &mut written, std::ptr::null_mut());
        }
    }
    0 // EXCEPTION_CONTINUE_SEARCH：交给系统照常处理（照常生成 dump）
}

fn exe_base() -> usize {
    extern "system" {
        fn GetModuleHandleW(n: *const u16) -> isize;
    }
    unsafe { GetModuleHandleW(std::ptr::null()) as usize }
}

fn install_crash_handlers(log: &PathBuf) {
    // 先把日志句柄开好，异常处理里只做裸 WriteFile（不分配、不格式化）
    {
        use std::os::windows::io::IntoRawHandle;
        if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            CRASH_FD.store(f.into_raw_handle() as isize, std::sync::atomic::Ordering::SeqCst);
        }
    }
    std::panic::set_hook(Box::new(|info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "?".into());
        crash_log(&format!("[PANIC] {} @ {}\n", info, loc));
    }));
    unsafe {
        SetUnhandledExceptionFilter(on_fatal as usize);
    }
}

/* 机箱屏硬件自检图：四条竖彩条，一眼能看出有没有画面、方向对不对 */
fn bars(w: i32, h: i32) -> Vec<u8> {
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    let cols = [
        (255u8, 0u8, 0u8),
        (0, 255, 0),
        (0, 0, 255),
        (255, 255, 255),
    ];
    let mut v = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let c = cols[(x * 4 / w).min(3)];
            let i = (y * w + x) * 4;
            v[i] = c.2;
            v[i + 1] = c.1;
            v[i + 2] = c.0;
            v[i + 3] = 255;
        }
    }
    v
}
