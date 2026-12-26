// 场景模型：一块屏 = 一组可配置图元（数据驱动，不再写死版面）
use crate::assets::Assets;
use crate::canvas::{Col, Canvas};
use crate::clock::Now;
use crate::json::Json;
use crate::stats::{temp_str, Hist, Stats};
use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Fit {
    Fill,
    Contain,
    Cover,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Time,
    Date,
    Clock,
    Ring,
    Bar,
    Graph,
    Text,
    Rect,
    Line,
    Image,
    Video,
}

#[derive(Clone)]
pub struct Item {
    pub kind: Kind,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub r: f64,
    pub stroke: i32,
    pub size: i32,
    pub color: String,
    pub base: String,
    pub metric: String,
    pub text: String,
    pub align: Align,
    pub path: String,
    pub fit: Fit,
    pub alpha: f32,
    pub px: i32,
    pub bold: bool,
    pub pixel: bool,
}

impl Default for Item {
    fn default() -> Item {
        Item {
            kind: Kind::Text,
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            r: 0.0,
            stroke: 1,
            size: 3,
            color: "text".into(),
            base: "ring".into(),
            metric: "cpu".into(),
            text: String::new(),
            align: Align::Left,
            path: String::new(),
            fit: Fit::Cover,
            alpha: 1.0,
            px: 0,
            bold: false,
            pixel: false,
        }
    }
}

#[derive(Clone)]
pub struct Scene {
    pub w: i32,
    pub h: i32,
    pub bg: String,
    pub items: Vec<Item>,
}

impl Scene {
    pub fn from_json(j: &Json, dw: i32, dh: i32) -> Scene {
        let w = j.num_or("w", dw as f64) as i32;
        let h = j.num_or("h", dh as f64) as i32;
        let bg = j.str_or("bg", "bg");
        let mut items = Vec::new();
        if let Some(arr) = j.get("items").and_then(|v| v.as_arr()) {
            for it in arr {
                items.push(item_from(it));
            }
        }
        Scene { w, h, bg, items }
    }

    pub fn to_json(&self) -> Json {
        let mut m: Vec<(String, Json)> = Vec::new();
        m.push(("w".into(), Json::Num(self.w as f64)));
        m.push(("h".into(), Json::Num(self.h as f64)));
        m.push(("bg".into(), Json::Str(self.bg.clone())));
        m.push(("items".into(), Json::Arr(self.items.iter().map(item_to_json).collect())));
        Json::Obj(m)
    }
}

fn item_from(j: &Json) -> Item {
    let mut it = Item::default();
    it.kind = match j.str_or("type", "text").as_str() {
        "time" => Kind::Time,
        "date" => Kind::Date,
        "clock" => Kind::Clock,
        "ring" => Kind::Ring,
        "bar" => Kind::Bar,
        "graph" => Kind::Graph,
        "rect" => Kind::Rect,
        "line" => Kind::Line,
        "image" => Kind::Image,
        "video" => Kind::Video,
        _ => Kind::Text,
    };
    it.x = j.num_or("x", 0.0) as i32;
    it.y = j.num_or("y", 0.0) as i32;
    it.w = j.num_or("w", 0.0) as i32;
    it.h = j.num_or("h", 0.0) as i32;
    it.r = j.num_or("r", 0.0);
    it.stroke = j.num_or("width", 1.0) as i32;
    it.size = j.num_or("size", 3.0) as i32;
    it.color = j.str_or("color", "text");
    it.base = j.str_or("base", "ring");
    it.metric = j.str_or("metric", "cpu");
    it.text = j.str_or("text", "");
    it.align = match j.str_or("align", "left").as_str() {
        "center" => Align::Center,
        "right" => Align::Right,
        _ => Align::Left,
    };
    it.path = j.str_or("path", "");
    it.fit = match j.str_or("fit", "cover").as_str() {
        "fill" => Fit::Fill,
        "contain" => Fit::Contain,
        _ => Fit::Cover,
    };
    it.alpha = j.num_or("alpha", 1.0) as f32;
    it.px = j.num_or("px", 0.0) as i32;
    it.bold = j.get("bold").and_then(|v| v.as_bool()).unwrap_or(false);
    it.pixel = j.get("pixel").and_then(|v| v.as_bool()).unwrap_or(false);
    it
}

fn item_to_json(it: &Item) -> Json {
    let mut m: Vec<(String, Json)> = Vec::new();
    let t = match it.kind {
        Kind::Time => "time",
        Kind::Date => "date",
        Kind::Clock => "clock",
        Kind::Ring => "ring",
        Kind::Bar => "bar",
        Kind::Graph => "graph",
        Kind::Text => "text",
        Kind::Rect => "rect",
        Kind::Line => "line",
        Kind::Image => "image",
        Kind::Video => "video",
    };
    m.push(("type".into(), Json::Str(t.into())));
    m.push(("x".into(), Json::Num(it.x as f64)));
    m.push(("y".into(), Json::Num(it.y as f64)));
    if it.w != 0 {
        m.push(("w".into(), Json::Num(it.w as f64)));
    }
    if it.h != 0 {
        m.push(("h".into(), Json::Num(it.h as f64)));
    }
    if it.r != 0.0 {
        m.push(("r".into(), Json::Num(it.r)));
    }
    if it.kind == Kind::Ring {
        m.push(("width".into(), Json::Num(it.stroke as f64)));
        m.push(("metric".into(), Json::Str(it.metric.clone())));
        m.push(("color".into(), Json::Str(it.color.clone())));
        m.push(("base".into(), Json::Str(it.base.clone())));
    } else if it.kind == Kind::Bar {
        m.push(("metric".into(), Json::Str(it.metric.clone())));
        m.push(("color".into(), Json::Str(it.color.clone())));
        m.push(("base".into(), Json::Str(it.base.clone())));
    } else if it.kind == Kind::Text || it.kind == Kind::Time || it.kind == Kind::Date {
        m.push(("text".into(), Json::Str(it.text.clone())));
        m.push(("size".into(), Json::Num(it.size as f64)));
        m.push(("color".into(), Json::Str(it.color.clone())));
        m.push((
            "align".into(),
            Json::Str(
                match it.align {
                    Align::Center => "center",
                    Align::Right => "right",
                    Align::Left => "left",
                }
                .into(),
            ),
        ));
    } else if it.kind == Kind::Clock {
        m.push(("r".into(), Json::Num(it.r)));
    } else if it.kind == Kind::Image || it.kind == Kind::Video {
        m.push(("path".into(), Json::Str(it.path.clone())));
        m.push((
            "fit".into(),
            Json::Str(
                match it.fit {
                    Fit::Fill => "fill",
                    Fit::Contain => "contain",
                    Fit::Cover => "cover",
                }
                .into(),
            ),
        ));
    } else if it.kind == Kind::Rect {
        m.push(("color".into(), Json::Str(it.color.clone())));
        if it.alpha < 1.0 {
            m.push(("alpha".into(), Json::Num(((it.alpha * 1000.0).round() / 1000.0) as f64)));
        }
    }
    if it.px > 0 {
        m.push(("px".into(), Json::Num(it.px as f64)));
    }
    if it.bold {
        m.push(("bold".into(), Json::Bool(true)));
    }
    if it.pixel {
        m.push(("pixel".into(), Json::Bool(true)));
    }
    Json::Obj(m)
}

/* ---------- 颜色 ---------- */

pub fn resolve_color(spec: &str, t: &Theme) -> Col {
    if spec.starts_with('#') && spec.len() >= 7 {
        let r = i32::from_str_radix(&spec[1..3], 16).unwrap_or(255);
        let g = i32::from_str_radix(&spec[3..5], 16).unwrap_or(255);
        let b = i32::from_str_radix(&spec[5..7], 16).unwrap_or(255);
        return [r, g, b];
    }
    match spec {
        "bg" => t.bg,
        "ring" => t.ring,
        "tick" => t.tick,
        "major" => t.major,
        "hand" => t.hand,
        "minute" => t.minute,
        "second" => t.second,
        "dim" => t.dim,
        "cpu" => t.cpu,
        "gpu" => t.gpu,
        "ram" => t.ram,
        "panel" => t.panel,
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        _ => t.text,
    }
}

/* ---------- 指标 ---------- */

pub fn metric_str(name: &str, st: &Stats, n: &Now) -> Option<String> {
    let v = match name {
        "cpu" => st.cpu.to_string(),
        "ram" => st.ram.to_string(),
        "gpu" | "gpu_util" => st.gpu_util.to_string(),
        "gpu_temp" => temp_str(st.gpu_temp),
        "cpu_temp" => temp_str(st.cpu_temp),
        "gpu_clock" => {
            if st.gpu_clock > 0 {
                format!("{:.2}", st.gpu_clock as f64 / 1000.0)
            } else {
                "--".into()
            }
        }
        "gpu_power" => st.gpu_power.to_string(),
        "mem_used" => format!("{:.1}", st.mem_used_g),
        "mem_total" => format!("{:.0}", st.mem_total_g),
        "gpu_mem_used" => st.gpu_mem_used.to_string(),
        "gpu_mem_total" => st.gpu_mem_total.to_string(),
        "disk_free" => format!("{:.0}", st.disk_free_g),
        "disk_total" => format!("{:.0}", st.disk_total_g),
        "disk_pct" => st.disk_pct.to_string(),
        "ss_pct" => format!("{:.2}", n.s as f64 / 60.0 * 100.0),
        "hh" => format!("{:02}", n.h),
        "mm" => format!("{:02}", n.mi),
        "ss" => format!("{:02}", n.s),
        "hhmm" | "hh:mm" | "HH:MM" | "HH:mm" => n.hhmm(),
        "time" => format!("{:02}:{:02}:{:02}", n.h, n.mi, n.s),
        "date" => n.date_str(),
        "dow" => {
            const WD: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
            WD[(n.wd as usize).min(6)].to_string()
        }
        _ => return None,
    };
    Some(v)
}

pub fn expand(text: &str, st: &Stats, n: &Now) -> String {
    let mut out = String::new();
    let mut buf = String::new();
    let mut inside = false;
    for c in text.chars() {
        match c {
            '{' => {
                inside = true;
                buf.clear();
            }
            '}' if inside => {
                inside = false;
                match metric_str(&buf, st, n) {
                    Some(v) => out.push_str(&v),
                    None => {
                        out.push('{');
                        out.push_str(&buf);
                        out.push('}');
                    }
                }
            }
            _ => {
                if inside {
                    buf.push(c)
                } else {
                    out.push(c)
                }
            }
        }
    }
    if inside {
        out.push('{');
        out.push_str(&buf);
    }
    out
}

/* ---------- 渲染 ---------- */

pub fn render(cv: &mut Canvas, sc: &Scene, n: &Now, st: &Stats, h: &Hist, t: &Theme, assets: &mut Assets, show_temps: bool) {
    let bg = resolve_color(&sc.bg, t);
    cv.clear(bg);
    for it in &sc.items {
        let col = resolve_color(&it.color, t);
        let base = resolve_color(&it.base, t);
        match it.kind {
            Kind::Time => {
                let s = if it.text.is_empty() { n.hhmm() } else { expand(&it.text, st, n) };
                draw_text(cv, it, &s, col, assets);
            }
            Kind::Date => {
                let s = if it.text.is_empty() { n.date_str() } else { expand(&it.text, st, n) };
                draw_text(cv, it, &s, col, assets);
            }
            Kind::Text => {
                let s = expand(&it.text, st, n);
                draw_text(cv, it, &s, col, assets);
            }
            Kind::Rect => cv.rect(it.x, it.y, it.w, it.h, col, it.alpha),
            Kind::Line => cv.line(it.x, it.y, it.w, it.h, it.stroke, col, it.alpha),
            Kind::Bar => {
                cv.rect(it.x, it.y, it.w, it.h, base, 1.0);
                let pct = metric_str(&it.metric, st, n).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
                let fw = ((it.w as f64 * pct / 100.0).round() as i32).clamp(0, it.w);
                if fw > 0 {
                    cv.rect(it.x, it.y, fw, it.h, col, 1.0);
                }
            }
            Kind::Ring => {
                let pct = metric_str(&it.metric, st, n).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
                cv.ring(it.x as f64, it.y as f64, it.r, it.stroke, pct, col, Some(base));
            }
            Kind::Graph => draw_graph(cv, it, t, h),
            Kind::Clock => draw_clock(cv, it, n, t),
            Kind::Image => assets.draw_image(cv, &it.path, it.x, it.y, it.w, it.h, it.fit),
            Kind::Video => assets.draw_video(cv, &it.path, it.x, it.y, it.w, it.h, it.fit),
        }
        let _ = show_temps;
    }
}

fn draw_text(cv: &mut Canvas, it: &Item, s: &str, col: Col, assets: &mut Assets) {
    if it.pixel {
        let w = cv.tw(s, it.size, 1);
        let x = match it.align {
            Align::Center => it.x - w / 2,
            Align::Right => it.x - w,
            Align::Left => it.x,
        };
        cv.text(x, it.y, s, it.size, col, 1);
    } else {
        let px = if it.px > 0 { it.px } else { (it.size * 7).max(7) };
        assets.draw_text(cv, it.x, it.y, s, px, col, it.align, it.bold);
    }
}

fn draw_graph(cv: &mut Canvas, it: &Item, t: &Theme, h: &Hist) {
    let (gx, gy, gw, gh) = (it.x, it.y, it.w, it.h);
    if gw <= 0 || gh <= 0 {
        return;
    }
    cv.rect(gx, gy, gw, gh, t.panel, 1.0);
    for i in 1..5 {
        cv.rect(gx, gy + gh * i / 5, gw, 1, t.ring, 1.0);
    }
    cv.rect(gx, gy, gw, 1, t.ring, 1.0);
    cv.rect(gx, gy + gh - 1, gw, 1, t.ring, 1.0);
    let mut plot = |arr: &Vec<i32>, c: Col, cv: &mut Canvas| {
        for i in 1..arr.len() {
            let x0 = gx as f64 + ((i - 1) as f64 / 59.0) * gw as f64;
            let x1 = gx as f64 + (i as f64 / 59.0) * gw as f64;
            let y0 = gy as f64 + gh as f64 - 2.0 - (arr[i - 1] as f64 / 100.0) * (gh as f64 - 6.0);
            let y1 = gy as f64 + gh as f64 - 2.0 - (arr[i] as f64 / 100.0) * (gh as f64 - 6.0);
            cv.line(x0 as i32, y0 as i32, x1 as i32, y1 as i32, 2, c, 1.0);
        }
    };
    plot(&h.cpu, t.cpu, cv);
    plot(&h.gpu, t.gpu, cv);
}

fn draw_clock(cv: &mut Canvas, it: &Item, n: &Now, t: &Theme) {
    use std::f64::consts::PI;
    let cx = it.x as f64;
    let cy = it.y as f64;
    let r = if it.r > 0.0 { it.r } else { 150.0 };
    let major = resolve_color(&it.color, t);
    let ring = resolve_color(&it.base, t);
    for i in 0..60 {
        let a = (i as f64 / 60.0) * PI * 2.0 - PI / 2.0;
        let is_major = i % 5 == 0;
        let r1 = r - if is_major { 22.0 } else { 12.0 };
        let r2 = r - 4.0;
        cv.line(
            (cx + a.cos() * r1) as i32,
            (cy + a.sin() * r1) as i32,
            (cx + a.cos() * r2) as i32,
            (cy + a.sin() * r2) as i32,
            if is_major { 3 } else { 1 },
            if is_major { major } else { t.tick },
            1.0,
        );
    }
    cv.circle(cx, cy, r + 8.0, 3, ring, 1.0);
    cv.circle(cx, cy, r, 2, ring, 1.0);
    for i in 1..=12 {
        let a = (i as f64 / 12.0) * PI * 2.0 - PI / 2.0;
        let x = cx + a.cos() * (r - 46.0);
        let y = cy + a.sin() * (r - 46.0) - 9.0;
        cv.tc(x as i32, y as i32, &i.to_string(), 3, major, 1);
    }
    let s = n.secs_f();
    let m = n.mi as f64 + s / 60.0;
    let hh = (n.h as f64 % 12.0) + m / 60.0;
    let ang = |v: f64| (v / 60.0) * PI * 2.0 - PI / 2.0;
    let mut hand = |a: f64, len: f64, wid: i32, c: Col, tail: f64, cv: &mut Canvas| {
        cv.line(
            (cx - a.cos() * tail) as i32,
            (cy - a.sin() * tail) as i32,
            (cx + a.cos() * len) as i32,
            (cy + a.sin() * len) as i32,
            wid,
            c,
            1.0,
        );
    };
    hand(ang(hh * 5.0), r - 76.0, 9, t.hand, 0.0, cv);
    hand(ang(m), r - 34.0, 6, t.minute, 0.0, cv);
    hand(ang(s), r - 22.0, 2, t.second, 24.0, cv);
    cv.disc(cx, cy, 11.0, t.text, 1.0);
    cv.circle(cx, cy, 15.0, 2, ring, 1.0);
    cv.disc(cx, cy, 5.0, t.second, 1.0);
}

/* ---------- 内置预设场景 ---------- */

fn it(kind: Kind, x: i32, y: i32) -> Item {
    let mut i = Item::default();
    i.kind = kind;
    i.x = x;
    i.y = y;
    i.pixel = true;
    i
}

pub fn preset_cold(style: &str) -> Scene {
    let mut items: Vec<Item> = Vec::new();
    match style {
        "big" => {
            let mut a = it(Kind::Time, 240, 70);
            a.size = 12;
            a.align = Align::Center;
            items.push(a);
            let mut b = it(Kind::Text, 240, 240);
            b.text = "{ss} S".into();
            b.size = 5;
            b.align = Align::Center;
            b.color = "major".into();
            items.push(b);
            let mut c = it(Kind::Ring, 240, 240);
            c.r = 150.0;
            c.stroke = 3;
            c.metric = "ss_pct".into();
            c.color = "second".into();
            c.base = "ring".into();
            items.push(c);
            let mut d = it(Kind::Text, 240, 330);
            d.text = "CPU {cpu}%  {cpu_temp}".into();
            d.size = 3;
            d.align = Align::Center;
            d.color = "cpu".into();
            items.push(d);
            let mut e = it(Kind::Text, 240, 380);
            e.text = "GPU {gpu_util}%  {gpu_temp}".into();
            e.size = 3;
            e.align = Align::Center;
            e.color = "gpu".into();
            items.push(e);
            let mut f = it(Kind::Text, 240, 440);
            f.text = "RAM {ram}%".into();
            f.size = 2;
            f.align = Align::Center;
            f.color = "ram".into();
            items.push(f);
        }
        "gauge" => {
            let mut a = it(Kind::Ring, 240, 240);
            a.r = 200.0;
            a.stroke = 10;
            a.metric = "cpu".into();
            a.color = "cpu".into();
            items.push(a);
            let mut b = it(Kind::Ring, 240, 240);
            b.r = 176.0;
            b.stroke = 10;
            b.metric = "gpu_util".into();
            b.color = "gpu".into();
            items.push(b);
            let mut c = it(Kind::Time, 240, 100);
            c.size = 7;
            c.align = Align::Center;
            items.push(c);
            let mut d = it(Kind::Text, 240, 200);
            d.text = "{cpu}%".into();
            d.size = 8;
            d.align = Align::Center;
            d.color = "cpu".into();
            items.push(d);
            let mut e = it(Kind::Text, 240, 268);
            e.text = "CPU".into();
            e.size = 3;
            e.align = Align::Center;
            e.color = "dim".into();
            items.push(e);
            let mut f = it(Kind::Text, 240, 310);
            f.text = "{gpu_util}%".into();
            f.size = 8;
            f.align = Align::Center;
            f.color = "gpu".into();
            items.push(f);
            let mut g = it(Kind::Text, 240, 378);
            g.text = "GPU".into();
            g.size = 3;
            g.align = Align::Center;
            g.color = "dim".into();
            items.push(g);
            let mut hh = it(Kind::Text, 240, 420);
            hh.text = "{cpu_temp} / {gpu_temp}".into();
            hh.size = 3;
            hh.align = Align::Center;
            hh.color = "dim".into();
            items.push(hh);
        }
        _ => {
            let mut a = it(Kind::Clock, 240, 196);
            a.r = 172.0;
            items.push(a);
            let mut b = it(Kind::Time, 240, 400);
            b.size = 5;
            b.align = Align::Center;
            items.push(b);
            let mut c = it(Kind::Text, 240, 448);
            c.text = "GPU {gpu_temp}  CPU {cpu_temp}".into();
            c.size = 2;
            c.align = Align::Center;
            c.color = "dim".into();
            items.push(c);
        }
    }
    Scene { w: 480, h: 480, bg: "bg".into(), items }
}

pub fn preset_panel(style: &str) -> Scene {
    let mut items: Vec<Item> = Vec::new();
    match style {
        "clock" => {
            let mut a = mitem(Kind::Time, 480, 54);
            a.text = "{time}".into();
            a.px = 128;
            a.bold = true;
            a.align = Align::Center;
            items.push(a);
            let mut d = mitem(Kind::Date, 480, 214);
            d.px = 22;
            d.align = Align::Center;
            d.color = "dim".into();
            items.push(d);
            let mut s = mitem(Kind::Text, 480, 268);
            s.text = "CPU {cpu}%    GPU {gpu_util}%    内存 {ram}%".into();
            s.px = 22;
            s.align = Align::Center;
            s.color = "dim".into();
            items.push(s);
            let mut tt = mitem(Kind::Text, 480, 310);
            tt.text = "{cpu_temp}   {gpu_temp}   {gpu_clock}G   {gpu_power}W".into();
            tt.px = 18;
            tt.align = Align::Center;
            tt.color = "ring".into();
            items.push(tt);
        }
        "graph" => {
            let mut a = mitem(Kind::Time, 34, 22);
            a.text = "{time}".into();
            a.px = 34;
            a.bold = true;
            items.push(a);
            let mut d = mitem(Kind::Date, 34, 64);
            d.px = 16;
            d.color = "dim".into();
            items.push(d);
            let mut g = mitem(Kind::Graph, 30, 96);
            g.w = 560;
            g.h = 236;
            items.push(g);
            let rows = [("CPU", "cpu", "{cpu}%", "cpu", 96), ("GPU", "gpu_util", "{gpu_util}%", "gpu", 176), ("内存", "ram", "{ram}%", "ram", 256)];
            for (label, metric, tok, cc, y) in rows {
                let mut l = mitem(Kind::Text, 620, y);
                l.text = label.into();
                l.px = 20;
                l.color = cc.into();
                items.push(l);
                let mut v = mitem(Kind::Text, 930, y);
                v.text = tok.into();
                v.px = 20;
                v.align = Align::Right;
                v.color = cc.into();
                items.push(v);
                let mut bar = mitem(Kind::Bar, 620, y + 32);
                bar.w = 310;
                bar.h = 12;
                bar.metric = metric.into();
                bar.color = cc.into();
                items.push(bar);
            }
            let mut info = mitem(Kind::Text, 620, 322);
            info.text = "{cpu_temp}  {gpu_temp}  {gpu_clock}G".into();
            info.px = 15;
            info.color = "dim".into();
            items.push(info);
        }
        "media" => return preset_panel_media(),
        _ => {
            let mut a = mitem(Kind::Time, 40, 28);
            a.text = "{time}".into();
            a.px = 78;
            a.bold = true;
            items.push(a);
            let mut d = mitem(Kind::Date, 40, 128);
            d.px = 20;
            d.color = "dim".into();
            items.push(d);
            let mut line = mitem(Kind::Rect, 40, 166);
            line.w = 430;
            line.h = 1;
            line.color = "ring".into();
            items.push(line);
            let mut info = mitem(Kind::Text, 40, 184);
            info.text = "{cpu_temp}   {gpu_temp}   {gpu_clock}G   {gpu_power}W".into();
            info.px = 18;
            info.color = "dim".into();
            items.push(info);
            let mut g = mitem(Kind::Graph, 40, 232);
            g.w = 420;
            g.h = 96;
            items.push(g);
            let rows = [("CPU", "cpu", "{cpu}%", "cpu", 34), ("GPU", "gpu_util", "{gpu_util}%", "gpu", 132), ("内存", "ram", "{ram}%", "ram", 230)];
            for (label, metric, tok, cc, y) in rows {
                let mut l = mitem(Kind::Text, 520, y);
                l.text = label.into();
                l.px = 21;
                l.color = cc.into();
                items.push(l);
                let mut v = mitem(Kind::Text, 920, y);
                v.text = tok.into();
                v.px = 21;
                v.align = Align::Right;
                v.color = cc.into();
                items.push(v);
                let mut bar = mitem(Kind::Bar, 520, y + 34);
                bar.w = 400;
                bar.h = 14;
                bar.metric = metric.into();
                bar.color = cc.into();
                items.push(bar);
            }
            let mut mem = mitem(Kind::Text, 520, 314);
            mem.text = "显存 {gpu_mem_used}/{gpu_mem_total}MB".into();
            mem.px = 15;
            mem.color = "dim".into();
            items.push(mem);
        }
    }
    Scene { w: 960, h: 360, bg: "bg".into(), items }
}
pub fn presets() -> Json {
    let styles_cold = ["analog", "big", "gauge"];
    let styles_panel = ["monitor", "clock", "graph"];
    let mut m: Vec<(String, Json)> = Vec::new();
    for s in styles_cold {
        m.push((format!("cold:{}", s), preset_cold(s).to_json()));
    }
    for s in styles_panel {
        m.push((format!("panel:{}", s), preset_panel(s).to_json()));
    }
    m.push(("cold:media".into(), preset_cold_media().to_json()));
    m.push(("panel:media".into(), preset_panel_media().to_json()));
    Json::Obj(m)
}

fn mitem(kind: Kind, x: i32, y: i32) -> Item {
    let mut i = Item::default();
    i.kind = kind;
    i.x = x;
    i.y = y;
    i
}

/// 媒体示例：视频循环当底 + 系统字体时间
pub fn preset_cold_media() -> Scene {
    let mut items: Vec<Item> = Vec::new();
    let mut v = mitem(Kind::Video, 0, 0);
    v.w = 480;
    v.h = 480;
    v.path = "media/loop.mp4".into();
    items.push(v);
    let mut shade = mitem(Kind::Rect, 0, 260);
    shade.w = 480;
    shade.h = 220;
    shade.color = "black".into();
    shade.alpha = 0.35;
    items.push(shade);
    let mut t = mitem(Kind::Text, 240, 290);
    t.text = "{hh}:{mm}".into();
    t.px = 72;
    t.align = Align::Center;
    t.color = "white".into();
    t.bold = true;
    items.push(t);
    let mut s = mitem(Kind::Text, 240, 400);
    s.text = "CPU {cpu}%  {cpu_temp}   GPU {gpu_util}%  {gpu_temp}".into();
    s.px = 22;
    s.align = Align::Center;
    s.color = "white".into();
    items.push(s);
    Scene { w: 480, h: 480, bg: "black".into(), items }
}

/// 媒体示例：左侧图片 + 右侧数值（机箱屏横屏 960×360）
pub fn preset_panel_media() -> Scene {
    let mut items: Vec<Item> = Vec::new();
    let mut img = mitem(Kind::Image, 0, 0);
    img.w = 430;
    img.h = 360;
    img.path = "media/bg.png".into();
    img.fit = Fit::Cover;
    items.push(img);
    let mut shade = mitem(Kind::Rect, 0, 0);
    shade.w = 430;
    shade.h = 360;
    shade.color = "black".into();
    shade.alpha = 0.18;
    items.push(shade);
    let mut t = mitem(Kind::Time, 470, 24);
    t.text = "{time}".into();
    t.px = 62;
    t.bold = true;
    items.push(t);
    let mut d = mitem(Kind::Date, 470, 106);
    d.px = 19;
    d.color = "dim".into();
    items.push(d);
    let rows = [
        ("CPU", "cpu", "{cpu}%", "cpu", 152),
        ("GPU", "gpu_util", "{gpu_util}%", "gpu", 224),
        ("内存", "ram", "{ram}%", "ram", 296),
    ];
    for (label, metric, val, cc, y) in rows {
        let mut a = mitem(Kind::Text, 470, y);
        a.text = label.into();
        a.px = 19;
        a.color = cc.into();
        items.push(a);
        let mut b = mitem(Kind::Text, 930, y);
        b.text = val.into();
        b.px = 19;
        b.align = Align::Right;
        b.color = cc.into();
        items.push(b);
        let mut bar = mitem(Kind::Bar, 470, y + 28);
        bar.w = 460;
        bar.h = 10;
        bar.metric = metric.into();
        bar.color = cc.into();
        items.push(bar);
    }
    Scene { w: 960, h: 360, bg: "bg".into(), items }
}
