#[inline(never)]
fn page_scene(a: &mut App, p: &Pal, c: &Ctx) {
    let gap = 14;
    let cwid = (s(W - 16) - s(120) - s(gap)) / 2;
    let ca = Rect::new(s(120), s(TOP_H + 8), s(120) + cwid, s(H - BOT_H - 10));
    let cb = Rect::new(ca.r + s(gap), ca.t, s(W - 16), ca.b);

    for (i, r) in [ca, cb].iter().enumerate() {
        card(&mut a.cv, *r, p.card, p.line);
        let is_cold = i == 0;
        let head = Rect::new(r.l + s(20), r.t + s(14), r.r - s(20), r.t + s(44));
        panel_head(
            a,
            head,
            4,
            if is_cold { "水冷头屏 · 480 × 480" } else { "机箱屏 · 960 × 360（横屏出图，推屏前旋转）" },
            p,
        );

        // 大预览
        let body = Rect::new(r.l + s(20), r.t + s(54), r.r - s(20), r.t + s(54) + s(300));
        rnd(&mut a.cv, body.inset(s(1)), s(10), [0, 0, 0], 1.0);
        if is_cold {
            thumb_borrowed(a, body, true, c.cw, c.ch, s(10));
        } else {
            thumb_borrowed(a, body, false, c.bw, c.bh, s(10));
        }

        // 预设
        let keys: [&'static str; 4] = if is_cold { COLD_KEYS } else { BOX_KEYS };
        let opts: [&'static str; 4] = if is_cold { COLD_OPTS } else { BOX_OPTS };
        let cur = if is_cold { a.cfg_cold() } else { a.cfg_box() };
        let scene_set = if is_cold { a.cfg_cold_scene() } else { a.cfg_box_scene() };
        let mut yy = body.b + s(16);
        let lr = Rect::new(r.l + s(20), yy, r.r - s(20), yy + s(22));
        tlx(a, lr.l, lr, "内置版面", 13, p.dim, false);
        yy += s(28);
        let cw2 = (r.w() - s(40) - s(3 * 8)) / 4;
        for (j, o) in opts.iter().enumerate() {
            let cr = Rect::new(r.l + s(20) + (cw2 + s(8)) * j as i32, yy, r.l + s(20) + (cw2 + s(8)) * j as i32 + cw2, yy + s(44));
            let on = !scene_set && cur == keys[j];
            let cmd = if is_cold { Cmd::ColdMode(keys[j]) } else { Cmd::BoxMode(keys[j]) };
            let hov = a.hover == cmd;
            let fill = if on {
                mix(p.card, p.acc, 0.20)
            } else if hov {
                p.card2
            } else {
                mix(p.card, p.side, 0.5)
            };
            cardr(&mut a.cv, cr, fill, if on { p.acc } else { p.line }, s(9));
            tcx(a, cr, o, 13, if on { mix(p.acc, p.txt, 0.5) } else { p.txt }, on);
            a.hits.push((cr, cmd));
        }
        yy += s(58);

        // 适配 / 旋转 / 选文件
        let fit_on = if is_cold { a.cfg_fit_cold() } else { a.cfg_fit_box() };
        let fcmd1 = if is_cold { Cmd::FitCold(true) } else { Cmd::FitBox(true) };
        let fcmd2 = if is_cold { Cmd::FitCold(false) } else { Cmd::FitBox(false) };
        radio(a, Rect::new(r.l + s(20), yy, r.l + s(130), yy + s(26)), fit_on, "铺满裁切", fcmd1, p);
        radio(a, Rect::new(r.l + s(140), yy, r.l + s(250), yy + s(26)), !fit_on, "自适应显示", fcmd2, p);
        if !is_cold {
            let rot = a.cfg_rot();
            radio(a, Rect::new(r.l + s(262), yy, r.l + s(346), yy + s(26)), rot == "cw", "顺时针", Cmd::Rot(1), p);
            radio(a, Rect::new(r.l + s(358), yy, r.l + s(442), yy + s(26)), rot == "ccw", "逆时针", Cmd::Rot(2), p);
        }
        yy += s(40);
        let bw = s(150);
        button(
            a,
            Rect::new(r.l + s(20), yy, r.l + s(20) + bw, yy + s(40)),
            "选择图片 / 视频…",
            0,
            if is_cold { Cmd::PickCold } else { Cmd::PickBox },
            p,
        );
        let cur_txt = if scene_set {
            "当前：自定义文件".to_string()
        } else {
            format!("当前：内置 · {}", opts[idx_of(&keys, &cur)])
        };
        let cr = Rect::new(r.l + s(20) + bw + s(14), yy, r.r - s(20), yy + s(40));
        tlx(a, cr.l, cr, &cur_txt, 12, p.dim, false);

        // 底部说明：把"现在到底在放什么"写清楚
        let mut ny = yy + s(56);
        let tips = if is_cold {
            [
                "· 480 × 480 出图，正对着看就是正方形，不用旋转",
                "· 点上面的「模拟指针 / 大字时钟 / 仪表盘」会清掉自定义文件，回到内置版面",
                "· 选视频会循环播放，帧率跟「帧率上限」走",
            ]
        } else {
            [
                "· 按横屏 960 × 360 出图，推屏前自动旋转，装的方向反了就在这里切顺/逆时针",
                "· 「铺满裁切」= 画面填满不留黑边；「自适应显示」= 整幅画面都在，可能留黑边",
                "· 曲线 / 时钟 / 监控这些内置版面不依赖任何素材文件",
            ]
        };
        for t in tips.iter() {
            let lr = Rect::new(r.l + s(20), ny, r.r - s(20), ny + s(20));
            tlx(a, lr.l, lr, t, 11, p.dim2, false);
            ny += s(22);
        }
    }
}

#[inline(never)]
fn page_setup(a: &mut App, p: &Pal, c: &Ctx) {
    let r = Rect::new(s(120), s(TOP_H + 8), s(W - 16), s(H - BOT_H - 10));
    card(&mut a.cv, r, p.card, p.line);
    panel_head(a, Rect::new(r.l + s(22), r.t + s(16), r.r - s(22), r.t + s(46)), 2, "设置", p);
    let x = r.l + s(24);
    let xr = r.r - s(24);

    // 主题
    let mut y = r.t + s(64);
    section_title(a, Rect::new(x, y, xr, y + s(22)), "主题配色", p);
    y += s(28);
    let names: [&'static str; 5] = [
        crate::theme::get(crate::theme::KEYS[0]).name,
        crate::theme::get(crate::theme::KEYS[1]).name,
        crate::theme::get(crate::theme::KEYS[2]).name,
        crate::theme::get(crate::theme::KEYS[3]).name,
        crate::theme::get(crate::theme::KEYS[4]).name,
    ];
    let tw = s(150);
    for i in 0..5 {
        let tr = Rect::new(x + (tw + s(12)) * i as i32, y, x + (tw + s(12)) * i as i32 + tw, y + s(52));
        let on = a.cfg_theme() == crate::theme::KEYS[i];
        let hov = a.hover == Cmd::Theme(i);
        cardr(&mut a.cv, tr, if on { mix(p.card, p.acc, 0.16) } else if hov { p.card2 } else { mix(p.card, p.side, 0.5) }, if on { p.acc } else { p.line }, s(10));
        let th = crate::theme::get(crate::theme::KEYS[i]);
        rnd(&mut a.cv, Rect::new(tr.l + s(10), tr.cy() - s(12), tr.l + s(34), tr.cy() + s(12)), s(6), th.bg, 1.0);
        rnd(&mut a.cv, Rect::new(tr.l + s(10), tr.cy() - s(12), tr.l + s(34), tr.cy() - s(4)), s(4), th.major, 1.0);
        let lr = Rect::new(tr.l + s(42), tr.t, tr.r - s(8), tr.b);
        tlx(a, lr.l, lr, names[i], 13, p.txt, on);
        a.hits.push((tr, Cmd::Theme(i)));
    }
    y += s(74);

    // 帧率
    section_title(a, Rect::new(x, y, xr, y + s(22)), "帧率上限", p);
    y += s(28);
    for (i, f) in [15u32, 30, 60].iter().enumerate() {
        let cr = Rect::new(x + (s(110) + s(10)) * i as i32, y, x + (s(110) + s(10)) * i as i32 + s(110), y + s(40));
        let on = a.cfg_fps() == *f;
        button(a, cr, FPS_OPTS[i], if on { 0 } else { 1 }, Cmd::Fps(*f), p);
    }
    y += s(66);

    // 开关
    section_title(a, Rect::new(x, y, xr, y + s(22)), "启动与显示", p);
    y += s(30);
    let rows2: [(Cmd, &str, bool, &str); 3] = [
        (Cmd::AutoStart, "自动启动", a.cfg_auto(), "程序起来后自动开始推流；关掉就是起来先不推"),
        (Cmd::BootStart, "开机自启", a.boot_on(), "写 HKCU\\...\\Run，登录后自动运行"),
        (Cmd::Temps, "温度显示", a.cfg_temps(), "屏上是否显示 CPU / GPU 温度"),
    ];
    for (cmd, lb, on, hint) in rows2.iter() {
        let lr = Rect::new(x, y, x + s(90), y + s(30));
        tlx(a, lr.l, lr, lb, 14, p.txt, false);
        toggle(a, Rect::new(x + s(100), y + s(2), x + s(160), y + s(28)), *on, *cmd, p);
        let hr = Rect::new(x + s(180), y, x + s(700), y + s(30));
        tlx(a, hr.l, hr, hint, 12, p.dim2, false);
        y += s(38);
    }
    y += s(8);

    // 维护
    section_title(a, Rect::new(x, y, xr, y + s(22)), "维护", p);
    y += s(30);
    let bw = s(126);
    button(a, Rect::new(x, y, x + bw, y + s(40)), "重启推流", 0, Cmd::Restart, p);
    button(a, Rect::new(x + bw + s(10), y, x + bw * 2 + s(10), y + s(40)), "打开目录", 1, Cmd::OpenDir, p);
    button(a, Rect::new(x + bw * 2 + s(20), y, x + bw * 3 + s(20), y + s(40)), "打开日志", 1, Cmd::OpenLog, p);
    button(a, Rect::new(x + bw * 3 + s(30), y, x + bw * 3 + s(30) + s(126), y + s(40)), "恢复默认", 3, Cmd::Reset, p);
    y += s(56);
    button(a, Rect::new(x, y, x + s(190), y + s(40)), "打开网页控制台", 1, Cmd::OpenWeb, p);
    let hr = Rect::new(x + s(200), y, xr, y + s(40));
    tlx(a, hr.l, hr, "可选入口，端口 8787；本窗口不依赖它", 12, p.dim2, false);

    let foot = Rect::new(x, r.b - s(34), xr, r.b - s(14));
    tlx(a, foot.l, foot, &format!("引擎状态：{} · 已推 {} 帧 · 失败 {} · 设备 {} 块", if c.running { "推流中" } else { "已暂停" }, c.frames, c.fails, c.devices), 12, p.dim2, false);
}

fn section_title(a: &mut App, r: Rect, t: &str, p: &Pal) {
    let cy = r.cy();
    line(&mut a.cv, r.l, cy, r.l + s(3), cy, s(2), p.acc);
    let lr = Rect::new(r.l + s(12), r.t, r.r, r.b);
    tlx(a, lr.l, lr, t, 13, mix(p.dim, p.txt, 0.35), true);
}

#[inline(never)]
fn page_about(a: &mut App, p: &Pal, c: &Ctx) {
    let r = Rect::new(s(120), s(TOP_H + 8), s(W - 16), s(H - BOT_H - 10));
    card(&mut a.cv, r, p.card, p.line);
    panel_head(a, Rect::new(r.l + s(22), r.t + s(16), r.r - s(22), r.t + s(46)), 3, "关于", p);

    let x = r.l + s(24);
    let xr = r.r - s(24);
    let mut y = r.t + s(64);

    // 大标题
    let t1 = Rect::new(x, y, xr, y + s(40));
    tlx(a, t1.l, t1, "VK 双屏引擎", 28, p.txt, true);
    y += s(44);
    let t2 = Rect::new(x, y, xr, y + s(22));
    tlx(a, t2.l, t2, "Rust 渲染核心 + 32 位 Node 桥（厂商 MSDisplayAddon / 宏晶微 MS9132）", 13, p.dim, false);
    y += s(40);

    let info: [(&str, String); 5] = [
        ("版本", format!("v{}", env!("CARGO_PKG_VERSION"))),
        ("架构", "Windows x64 · 原生窗口 · 无 WebView · 无 GPU 占用".into()),
        ("设备", format!("识别 {} 块屏（水冷头 480×480 / 机箱屏 960×360）", c.devices)),
        ("运行", format!("{} · 已推 {} 帧 · 失败 {}", fmt_up(c.up), c.frames, c.fails)),
        ("仓库", "github.com/ljjyjj/vk-screen-rust".into()),
    ];
    for (k, v) in info.iter() {
        let kr = Rect::new(x, y, x + s(80), y + s(26));
        tlx(a, kr.l, kr, k, 13, p.dim2, false);
        let vr = Rect::new(x + s(90), y, xr, y + s(26));
        tlx(a, vr.l, vr, v, 13, p.txt, false);
        y += s(30);
    }
    y += s(10);

    section_title(a, Rect::new(x, y, xr, y + s(22)), "文件位置", p);
    y += s(28);
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let lines = [
        format!("程序目录  {}", dir.to_string_lossy()),
        "日志  push.log（含 [EXIT] / [PANIC] / [FATAL] / [WND] 探针，崩了先看它）".to_string(),
        "配置  config.json（改完自动热加载）".to_string(),
        "自启  start.vbs + 计划任务 / 注册表 Run".to_string(),
    ];
    for t in lines.iter() {
        let lr = Rect::new(x, y, xr, y + s(24));
        tlx(a, lr.l, lr, t, 12, p.dim, false);
        y += s(26);
    }
    y += s(10);

    let bw = s(170);
    button(a, Rect::new(x, y, x + bw, y + s(40)), "打开项目主页", 1, Cmd::OpenRepo, p);
    button(a, Rect::new(x + bw + s(10), y, x + bw * 2 + s(10), y + s(40)), "打开程序目录", 1, Cmd::OpenDir, p);
    button(a, Rect::new(x + bw * 2 + s(20), y, x + bw * 2 + s(20) + bw, y + s(40)), "打开日志", 1, Cmd::OpenLog, p);
}

/* ---------------- Config 读取助手（都走 ui 里的 cfg） ---------------- */

impl App {
    fn cfg(&self) -> Config {
        self.ui.lock().map(|u| u.cfg.clone()).unwrap_or_default()
    }
    fn cfg_theme(&self) -> String {
        self.cfg().theme
    }
    fn cfg_cold(&self) -> String {
        self.cfg().cold
    }
    fn cfg_box(&self) -> String {
        self.cfg().panel
    }
    fn cfg_cold_scene(&self) -> bool {
        self.cfg().cold_scene.is_some()
    }
    fn cfg_box_scene(&self) -> bool {
        self.cfg().panel_scene.is_some()
    }
    fn cfg_fit_cold(&self) -> bool {
        self.cfg().cold_fit != "contain"
    }
    fn cfg_fit_box(&self) -> bool {
        self.cfg().box_fit != "contain"
    }
    fn cfg_rot(&self) -> String {
        self.cfg().panel_rotate
    }
    fn cfg_fps(&self) -> u32 {
        self.cfg().fps
    }
    fn cfg_temps(&self) -> bool {
        self.cfg().show_temps
    }
    fn cfg_auto(&self) -> bool {
        self.cfg().auto_start
    }
    fn boot_on(&self) -> bool {
        self.boot.unwrap_or(false)
    }
}

/* ---------------- 绘制主流程 ---------------- */

/// 预览缓冲的"借出-归还"守卫。
/// 以前是 paint() 里手动 swap 出去、画完再 swap 回来；只要中间有一条提前 return（或者哪天
/// 有人加了个 `?`），缓冲就永远留在 App 里，渲染线程接着往 UiData 里的空 Vec 写。
/// 现在交给 Drop：无论从哪儿离开 paint，缓冲都一定还回去。
struct BufSwap {
    ui: Arc<Mutex<UiData>>,
    cold: *mut Vec<u8>,
    boxf: *mut Vec<u8>,
}

impl BufSwap {
    fn take(ui: &Arc<Mutex<UiData>>, cold: *mut Vec<u8>, boxf: *mut Vec<u8>) -> BufSwap {
        if let Ok(mut u) = ui.lock() {
            unsafe {
                std::mem::swap(&mut u.cold, &mut *cold);
                std::mem::swap(&mut u.boxf, &mut *boxf);
            }
        }
        BufSwap { ui: ui.clone(), cold, boxf }
    }
}

impl Drop for BufSwap {
    fn drop(&mut self) {
        if let Ok(mut u) = self.ui.lock() {
            unsafe {
                std::mem::swap(&mut u.cold, &mut *self.cold);
                std::mem::swap(&mut u.boxf, &mut *self.boxf);
            }
        }
    }
}

fn paint(hwnd: Hwnd, hdc: Hdc) {
    let a = match app_mut(hwnd) {
        Some(v) => v,
        None => return,
    };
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
    a.drops.clear();

    // 预览缓冲借出来（不拷贝 2MB），由 _swap 的 Drop 负责还回去
    let cold_p = &mut a.cold_tmp as *mut Vec<u8>;
    let box_p = &mut a.box_tmp as *mut Vec<u8>;
    let _swap = BufSwap::take(&a.ui, cold_p, box_p);

    let (cfg, status, online, cw0, ch0, bw0, bh0, frames, fps, fails, devices, cpu, up) = {
        let u = match a.ui.lock() {
            Ok(v) => v,
            Err(_) => return,
        };
        (
            u.cfg.clone(),
            u.status.clone(),
            u.online,
            u.cw as i32,
            u.ch as i32,
            u.bw as i32,
            u.bh as i32,
            u.frames,
            u.fps,
            u.fails,
            u.devices as u32,
            u.cpu,
            u.up,
        )
    };
    let _ = &status;
    // 尺寸与缓冲长度必须自洽：对不上就当作"还没有画面"，绝不让绘制按错误的 w/h 去读缓冲
    let (cw, ch) = if cw0 > 0 && ch0 > 0 && (cw0 as usize).saturating_mul(ch0 as usize).saturating_mul(4) == a.cold_tmp.len() {
        (cw0, ch0)
    } else {
        (0, 0)
    };
    let (bw, bh) = if bw0 > 0 && bh0 > 0 && (bw0 as usize).saturating_mul(bh0 as usize).saturating_mul(4) == a.box_tmp.len() {
        (bw0, bh0)
    } else {
        (0, 0)
    };
    let p = pal(&cfg.theme);
    let c = Ctx {
        online,
        devices,
        cw,
        ch,
        bw,
        bh,
        frames,
        fps,
        fails,
        up,
        cpu,
        running: cfg.auto_start,
    };

    // 进程内存（一秒取一次就够）
    let now = Instant::now();
    match a.mem_at {
        Some(t) if now.duration_since(t).as_millis() < 1000 => {}
        _ => {
            a.mem_mb = proc_mem_mb();
            a.mem_at = Some(now);
        }
    }
    if a.boot.is_none() {
        a.boot = Some(boot_enabled());
    }

    // 背景
    grad_v(&mut a.cv, Rect::new(0, 0, pw, ph), p.bg1, p.bg2, 1.0);
    a.cv.rect(0, 0, pw, s(160), mix(p.acc, p.bg1, 0.94), 1.0);

    sidebar(a, &p);
    topbar(a, &p);
    match a.page {
        0 => page_home(a, &p, &c),
        1 => page_scene(a, &p, &c),
        2 => page_setup(a, &p, &c),
        _ => page_about(a, &p, &c),
    }
    statusbar(a, &p, &c);
    drop_overlay(a, &p); // 下拉列表永远在最上层

    // 一次贴到窗口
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

fn FPS_OK() -> Vec<&'static str> {
    FPS_OPTS.to_vec()
}

/* ---------------- 文件选择 / 场景 JSON ---------------- */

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

/// mode: 0 图片 1 视频 2 全都要
fn pick_file(hwnd: Hwnd, mode: u8) -> Option<String> {
    let mut buf = [0u16; 1024];
    let (filter, title) = match mode {
        0 => (
            wide("图片 (*.png;*.jpg;*.jpeg;*.bmp;*.gif)\0*.png;*.jpg;*.jpeg;*.bmp;*.gif\0所有文件\0*.*\0"),
            "选择图片文件",
        ),
        1 => (
            wide("视频 (*.mp4;*.mkv;*.webm)\0*.mp4;*.mkv;*.webm\0所有文件\0*.*\0"),
            "选择视频文件",
        ),
        _ => (
            wide("图片 / 视频\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.mp4;*.mkv;*.webm\0所有文件\0*.*\0"),
            "选择图片或视频",
        ),
    };
    let title = wide(title);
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

fn is_video(p: &str) -> bool {
    let l = p.to_lowercase();
    [".mp4", ".mkv", ".webm", ".mov", ".avi"].iter().any(|e| l.ends_with(e))
}

/* ---------------- 开机自启 ---------------- */

const RUN_KEY: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";

fn boot_enabled() -> bool {
    let out = std::process::Command::new("reg")
        .args(["query", RUN_KEY, "/v", "VK-Screen"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match out {
        Ok(o) => o.status.success() && String::from_utf8_lossy(&o.stdout).contains("VK-Screen"),
        Err(_) => false,
    }
}

fn set_boot(on: bool) -> bool {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let out = if on {
        let cmd = format!("wscript.exe \"{}\"", dir.join("start.vbs").to_string_lossy());
        std::process::Command::new("reg")
            .args(["add", RUN_KEY, "/v", "VK-Screen", "/t", "REG_SZ", "/d", &cmd, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    } else {
        std::process::Command::new("reg")
            .args(["delete", RUN_KEY, "/v", "VK-Screen", "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    };
    matches!(out, Ok(o) if o.status.success())
}

/* ---------------- 命中 & 点击 ---------------- */

fn hit_test(a: &App, x: i32, y: i32) -> Cmd {
    // 后面 push 的在上层（下拉列表），所以倒着找
    for (r, cmd) in a.hits.iter().rev() {
        if r.has(x, y) {
            return *cmd;
        }
    }
    Cmd::None
}

fn save_cfg(a: &App) {
    if let Ok(u) = a.ui.lock() {
        u.cfg.save(&u.cfg_path);
    }
}

fn on_click(hwnd: Hwnd, px: i32, py: i32) {
    let a = match app_mut(hwnd) {
        Some(v) => v,
        None => return,
    };
    let hit = hit_test(a, px, py);
    wlog(&format!("click {px},{py} -> {hit:?}"));

    // 下拉展开时：只有点到自身选项才生效，点别处只收起
    if a.open_drop != 255 {
        let same = match hit {
            Cmd::Pick(id, _) => id == a.open_drop,
            Cmd::Drop(id) => id == a.open_drop,
            _ => false,
        };
        if !same {
            a.open_drop = 255;
            unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
            return;
        }
    }

    let dir = match a.ui.lock() {
        Ok(u) => u.cfg_path.parent().unwrap_or(std::path::Path::new(".")).to_path_buf(),
        Err(_) => PathBuf::from("."),
    };

    match hit {
        Cmd::None => {}
        Cmd::Nav(i) => {
            a.page = i;
            a.open_drop = 255;
        }
        Cmd::Drop(id) => {
            a.open_drop = if a.open_drop == id { 255 } else { id };
        }
        Cmd::Pick(id, idx) => {
            a.open_drop = 255;
            let i = idx as usize;
            match id {
                0 => {
                    let k = COLD_KEYS[i.min(3)];
                    if let Ok(mut u) = a.ui.lock() {
                        u.cfg.cold = k.to_string();
                        if k != "media" {
                            u.cfg.cold_scene = None;
                        }
                    }
                    save_cfg(a);
                }
                1 => {
                    let k = BOX_KEYS[i.min(3)];
                    if let Ok(mut u) = a.ui.lock() {
                        u.cfg.panel = k.to_string();
                        if k != "media" {
                            u.cfg.panel_scene = None;
                        }
                    }
                    save_cfg(a);
                }
                2 => {
                    if let Ok(mut u) = a.ui.lock() {
                        u.cfg.theme = crate::theme::KEYS[i.min(4)].to_string();
                    }
                    save_cfg(a);
                }
                _ => {
                    let f = [15u32, 30, 60][i.min(2)];
                    if let Ok(mut u) = a.ui.lock() {
                        u.cfg.fps = f;
                    }
                    save_cfg(a);
                }
            }
        }
        Cmd::Theme(i) => {
            if let Ok(mut u) = a.ui.lock() {
                u.cfg.theme = crate::theme::KEYS[i.min(4)].to_string();
            }
            save_cfg(a);
        }
        Cmd::Fps(f) => {
            if let Ok(mut u) = a.ui.lock() {
                u.cfg.fps = f;
            }
            save_cfg(a);
        }
        Cmd::ColdMode(k) => {
            if let Ok(mut u) = a.ui.lock() {
                u.cfg.cold = k.to_string();
                u.cfg.cold_scene = None;
            }
            save_cfg(a);
        }
        Cmd::BoxMode(k) => {
            if let Ok(mut u) = a.ui.lock() {
                u.cfg.panel = k.to_string();
                u.cfg.panel_scene = None;
            }
            save_cfg(a);
        }
        Cmd::FitCold(cover) => {
            if let Ok(mut u) = a.ui.lock() {
                u.cfg.cold_fit = if cover { "cover".into() } else { "contain".into() };
            }
            save_cfg(a);
        }
        Cmd::FitBox(cover) => {
            if let Ok(mut u) = a.ui.lock() {
                u.cfg.box_fit = if cover { "cover".into() } else { "contain".into() };
            }
            save_cfg(a);
        }
        Cmd::Rot(k) => {
            if let Ok(mut u) = a.ui.lock() {
                u.cfg.panel_rotate = match k {
                    0 => "none".into(),
                    2 => "ccw".into(),
                    _ => "cw".into(),
                };
            }
            save_cfg(a);
        }
        Cmd::Temps => {
            if let Ok(mut u) = a.ui.lock() {
                u.cfg.show_temps = !u.cfg.show_temps;
            }
            save_cfg(a);
        }
        Cmd::AutoStart => {
            if let Ok(mut u) = a.ui.lock() {
                u.cfg.auto_start = !u.cfg.auto_start;
            }
            save_cfg(a);
        }
        Cmd::BootStart => {
            let want = !a.boot_on();
            let ok = set_boot(want);
            a.boot = Some(if ok { want } else { boot_enabled() });
        }
        Cmd::PickCold | Cmd::PickBox => {
            let cold = hit == Cmd::PickCold;
            if let Some(path) = pick_file(hwnd, 2) {
                let js = scene_json(if is_video(&path) { "video" } else { "image" }, cold, &path);
                if let Ok(mut u) = a.ui.lock() {
                    if cold {
                        u.cfg.cold_scene = Some(js);
                        u.cfg.cold = "media".into();
                    } else {
                        u.cfg.panel_scene = Some(js);
                        u.cfg.panel = "media".into();
                    }
                }
                save_cfg(a);
            }
        }
        Cmd::Restart => {
            if let Ok(mut u) = a.ui.lock() {
                u.restart_requested = true;
            }
        }
        Cmd::Min => unsafe {
            ShowWindow(hwnd, 6);
        },
        Cmd::Quit => unsafe {
            wlog("点「退出」-> tray_remove + DestroyWindow");
            tray_remove(a);
            DestroyWindow(hwnd);
        },
        Cmd::OpenDir => unsafe {
            let op = wide("open");
            let p = wide(&dir.to_string_lossy());
            ShellExecuteW(hwnd, op.as_ptr(), p.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
        },
        Cmd::OpenLog => unsafe {
            let op = wide("open");
            let p = wide(&dir.join("push.log").to_string_lossy());
            ShellExecuteW(hwnd, op.as_ptr(), p.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
        },
        Cmd::OpenWeb => unsafe {
            let op = wide("open");
            let p = wide("http://127.0.0.1:8787");
            ShellExecuteW(hwnd, op.as_ptr(), p.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
        },
        Cmd::OpenRepo => unsafe {
            let op = wide("open");
            let p = wide("https://github.com/ljjyjj/vk-screen-rust");
            ShellExecuteW(hwnd, op.as_ptr(), p.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
        },
        Cmd::Reset => {
            let def = Config::default();
            if let Ok(mut u) = a.ui.lock() {
                let theme = u.cfg.theme.clone();
                let fps = u.cfg.fps;
                u.cfg = def;
                u.cfg.theme = theme;
                u.cfg.fps = fps;
            }
            save_cfg(a);
        }
    }
    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
}

/* ---------- 托盘 ---------- */
const WM_TRAY: u32 = 0x8001;
/// 别的线程请窗口线程把主窗拉回前台
const WM_SHOWREQ: u32 = 0x8002;
/// 别的线程请窗口线程结束消息循环（优雅退出，让 Drop 都跑到）
const WM_REQQUIT: u32 = 0x8003;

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
            let a = match app_mut(hwnd) {
                Some(v) => v,
                None => return 0,
            };
            let x = (l & 0xffff) as u16 as i16 as i32;
            let y = ((l >> 16) & 0xffff) as u16 as i16 as i32;
            let h = hit_test(a, x, y);
            if h != a.hover {
                a.hover = h;
                unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
            }
            0
        }
        0x0202 => {
            let x = (l & 0xffff) as u16 as i16 as i32;
            let y = ((l >> 16) & 0xffff) as u16 as i16 as i32;
            on_click(hwnd, x, y);
            0
        }
        WM_REQQUIT => {
            wlog("收到退出请求 -> PostQuitMessage（走正常返回路径，不 process::exit）");
            unsafe { PostQuitMessage(0) };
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
        WM_SHOWREQ => {
            unsafe {
                ShowWindow(hwnd, 9);
                SetForegroundWindow(hwnd);
            }
            0
        }
        // 点 X：只收起窗口进托盘，推流继续
        0x0010 => {
            wlog("WM_CLOSE -> 收起窗口到托盘（推流继续）");
            unsafe {
                ShowWindow(hwnd, 0);
            }
            if let Some(a) = app_mut(hwnd) {
                tray_add(a);
            }
            0
        }
        0x0002 => {
            // 窗口销毁：先把实例指针从 USERDATA 摘掉、原子 HWND 清零（这两步在同一段里完成，
            // 之后任何线程 request_quit() 都投不出消息），最后才释放 App（GDI+ 句柄随之收掉）。
            let old = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut App;
            HWND.store(0, Ordering::SeqCst);
            if !old.is_null() {
                unsafe { drop(Box::from_raw(old)) };
            }
            wlog("WM_DESTROY -> 清 USERDATA/HWND，释放 App，PostQuitMessage");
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
        let fit = ((sh - 120.0) / H as f64).min((sw - 60.0) / W as f64) as f32;
        if sc > fit {
            sc = fit;
        }
        if sc < 0.85 {
            sc = 0.85;
        }
        let pw = (W as f32 * sc) as i32;
        let ph = (H as f32 * sc) as i32;

        let ico_path = wide(&dir.join("app.ico").to_string_lossy());
        let hicon = LoadImageW(0, ico_path.as_ptr(), 1, 0, 0, 0x10 | 0x40);

        let a = Box::new(App {
            ui,
            hits: Vec::new(),
            drops: Vec::new(),
            cv: Canvas::new(pw, ph),
            assets: Assets::new(dir.clone(), false),
            scale: sc,
            pw,
            ph,
            hover: Cmd::None,
            hwnd: 0,
            hicon,
            page: 0,
            open_drop: 255,
            cold_tmp: Vec::new(),
            box_tmp: Vec::new(),
            mem_mb: 0,
            mem_at: None,
            boot: None,
        });
        let aptr = Box::into_raw(a);
        set_scale(sc);

        let inst = GetModuleHandleW(std::ptr::null());
        let cls_name = wide("VKPanelWnd5");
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

        // 客户区必须正好等于 pw×ph（布局按逻辑坐标 × SCALE 算），
        // 所以窗口尺寸要加上边框——以前直接用客户区尺寸建窗，右边一截是被裁掉的
        let style: u32 = 0x00CA_0000 | 0x1000_0000; // overlapped|caption|sysmenu|minbox|clipchildren
        let mut wr = Rect::new(0, 0, pw, ph);
        AdjustWindowRectEx(&mut wr, style, 0, 0);
        let (ww, wh) = (wr.w(), wr.h());

        let t = wide(&title());
        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            t.as_ptr(),
            style,
            (sw as i32 - ww) / 2,
            ((sh as i32 - wh) / 2).max(20),
            ww,
            wh,
            0,
            0,
            inst,
            std::ptr::null_mut(),
        );
        if hwnd == 0 {
            wlog("CreateWindowExW 失败：窗口没建起来，直接结束窗口线程");
            return;
        }
        // 实例指针交给窗口自己保管：此后只有本线程处理该窗口的消息时才拿得到，没有全局可变量
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, aptr as isize);
        (*aptr).hwnd = hwnd;
        HWND.store(hwnd, Ordering::SeqCst);

        // 深色标题栏（Win10 1809+ / Win11）
        let dark: i32 = 1;
        DwmSetWindowAttribute(hwnd, 20, &dark as *const i32 as *const c_void, 4);
        let border: u32 = 0x0020_1A12; // BGR，跟窗口底色接近
        DwmSetWindowAttribute(hwnd, 34, &border as *const u32 as *const c_void, 4);

        if hicon != 0 {
            SendMessageW(hwnd, 0x0080, 1, hicon);
            SendMessageW(hwnd, 0x0080, 0, hicon);
        }
        ShowWindow(hwnd, 5);
        UpdateWindow(hwnd);
        SetTimer(hwnd, 1, 200, 0);
        let mut m = Msg { hwnd: 0, message: 0, w: 0, l: 0, time: 0, x: 0, y: 0, priv_: 0 };
        while GetMessageW(&mut m, 0, 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        // 消息循环结束（退出/关窗）：先确认渲染线程真的停手了（它 retire 完桥会立 stopped 标志），
        // 最多等 2 秒，超时就继续往下走（宁可收尾略早也不能卡死在退出流程里），
        // 然后再显式销毁窗口，把 App（含 GDI+ 对象）在窗口线程自己的栈上安全收掉
        let t_wait = std::time::Instant::now();
        while !crate::push::RENDER_STOPPED.load(Ordering::SeqCst)
            && t_wait.elapsed() < std::time::Duration::from_millis(2000)
        {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        wlog(if crate::push::RENDER_STOPPED.load(Ordering::SeqCst) {
            "消息循环结束 -> 渲染线程已停手 -> DestroyWindow 收尾"
        } else {
            "消息循环结束 -> 等渲染线程超时（2s）-> 照常 DestroyWindow 收尾"
        });
        unsafe { DestroyWindow(hwnd) };
    }
}
