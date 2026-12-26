// 主题配色
use crate::canvas::{c, Col};

#[derive(Clone)]
pub struct Theme {
    pub key: &'static str,
    pub name: &'static str,
    pub bg: Col,
    pub ring: Col,
    pub tick: Col,
    pub major: Col,
    pub hand: Col,
    pub minute: Col,
    pub second: Col,
    pub text: Col,
    pub dim: Col,
    pub cpu: Col,
    pub gpu: Col,
    pub ram: Col,
    pub panel: Col,
}

pub const KEYS: [&str; 5] = ["glacier", "aurora", "lava", "cyber", "mono"];

pub fn get(name: &str) -> Theme {
    match name {
        "aurora" => Theme {
            key: "aurora",
            name: "极光青",
            bg: c(6, 16, 16),
            ring: c(26, 70, 64),
            tick: c(50, 110, 100),
            major: c(110, 240, 200),
            hand: c(230, 255, 246),
            minute: c(200, 240, 225),
            second: c(120, 255, 180),
            text: c(235, 255, 248),
            dim: c(120, 200, 180),
            cpu: c(70, 220, 200),
            gpu: c(150, 240, 120),
            ram: c(120, 180, 255),
            panel: c(14, 26, 26),
        },
        "lava" => Theme {
            key: "lava",
            name: "熔岩橙",
            bg: c(14, 8, 8),
            ring: c(80, 32, 24),
            tick: c(120, 60, 40),
            major: c(255, 150, 80),
            hand: c(255, 242, 232),
            minute: c(255, 210, 180),
            second: c(255, 120, 60),
            text: c(255, 246, 240),
            dim: c(210, 150, 120),
            cpu: c(255, 140, 70),
            gpu: c(255, 200, 80),
            ram: c(230, 110, 110),
            panel: c(26, 14, 12),
        },
        "cyber" => Theme {
            key: "cyber",
            name: "赛博紫",
            bg: c(10, 6, 20),
            ring: c(50, 24, 80),
            tick: c(90, 50, 130),
            major: c(200, 120, 255),
            hand: c(245, 235, 255),
            minute: c(220, 190, 255),
            second: c(255, 80, 200),
            text: c(248, 240, 255),
            dim: c(180, 140, 230),
            cpu: c(190, 120, 255),
            gpu: c(90, 220, 255),
            ram: c(255, 120, 200),
            panel: c(22, 14, 34),
        },
        "mono" => Theme {
            key: "mono",
            name: "极简黑白",
            bg: c(6, 6, 6),
            ring: c(50, 50, 50),
            tick: c(80, 80, 80),
            major: c(220, 220, 220),
            hand: c(250, 250, 250),
            minute: c(200, 200, 200),
            second: c(150, 150, 150),
            text: c(245, 245, 245),
            dim: c(160, 160, 160),
            cpu: c(230, 230, 230),
            gpu: c(190, 190, 190),
            ram: c(140, 140, 140),
            panel: c(18, 18, 18),
        },
        _ => Theme {
            key: "glacier",
            name: "冰川蓝",
            bg: c(8, 11, 17),
            ring: c(30, 58, 96),
            tick: c(60, 84, 112),
            major: c(120, 190, 255),
            hand: c(235, 242, 250),
            minute: c(210, 226, 244),
            second: c(255, 86, 86),
            text: c(240, 246, 255),
            dim: c(120, 168, 210),
            cpu: c(60, 150, 240),
            gpu: c(80, 220, 165),
            ram: c(180, 140, 240),
            panel: c(18, 24, 34),
        },
    }
}

/// 给控制台页面用的精简 JSON
pub fn json() -> String {
    let mut s = String::from("{");
    for (i, k) in KEYS.iter().enumerate() {
        let t = get(k);
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "\"{}\":{{\"name\":\"{}\",\"bg\":[{},{},{}],\"major\":[{},{},{}]}}",
            t.key, t.name, t.bg[0], t.bg[1], t.bg[2], t.major[0], t.major[1], t.major[2]
        ));
    }
    s.push('}');
    s
}
