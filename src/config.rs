// 配置：主题/帧率/开关 + 两块屏的场景（可选，缺省用内置预设）
use crate::json::Json;

#[derive(Clone)]
pub struct Config {
    pub theme: String,
    pub cold: String,
    pub panel: String,
    pub fps: u32,
    pub unit: String,
    pub show_temps: bool,
    pub gui: bool,
    pub auto_start: bool,
    pub panel_rotate: String,
    pub fit: String,
    pub cold_fit: String,
    pub box_fit: String,
    pub cold_scene: Option<String>,
    pub panel_scene: Option<String>,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            theme: "glacier".into(),
            cold: "analog".into(),
            panel: "monitor".into(),
            fps: 30,
            unit: "C".into(),
            show_temps: true,
            gui: true,
            auto_start: true,
            panel_rotate: "cw".into(),
            fit: "cover".into(),
            cold_fit: "cover".into(),
            box_fit: "cover".into(),
            cold_scene: None,
            panel_scene: None,
        }
    }
}

impl Config {
    pub fn apply_json(&mut self, j: &Json) {
        if let Some(v) = j.get("theme").and_then(|x| x.as_str()) {
            if crate::theme::KEYS.contains(&v) {
                self.theme = v.to_string();
            }
        }
        if let Some(v) = j.get("cold").and_then(|x| x.as_str()) {
            self.cold = v.to_string();
        }
        if let Some(v) = j.get("panel").and_then(|x| x.as_str()) {
            self.panel = v.to_string();
        }
        if let Some(v) = j.get("fps").and_then(|x| x.as_f64()) {
            let f = v as u32;
            if f == 15 || f == 30 || f == 60 {
                self.fps = f;
            }
        }
        if let Some(v) = j.get("unit").and_then(|x| x.as_str()) {
            self.unit = v.to_string();
        }
        if let Some(v) = j.get("showTemps").and_then(|x| x.as_bool()) {
            self.show_temps = v;
        }
        if let Some(v) = j.get("gui").and_then(|x| x.as_bool()) {
            self.gui = v;
        }
        if let Some(v) = j.get("autoStart").and_then(|x| x.as_bool()) {
            self.auto_start = v;
        }
        if let Some(v) = j.get("fit").and_then(|x| x.as_str()) {
            if v == "cover" || v == "contain" {
                self.fit = v.to_string();
            }
        }
        for (key, target) in [("coldFit", true), ("boxFit", false)] {
            if let Some(v) = j.get(key).and_then(|x| x.as_str()) {
                if v == "cover" || v == "contain" {
                    if target {
                        self.cold_fit = v.to_string();
                    } else {
                        self.box_fit = v.to_string();
                    }
                }
            }
        }
        if let Some(v) = j.get("panelRotate").and_then(|x| x.as_str()) {
            if v == "cw" || v == "ccw" || v == "none" {
                self.panel_rotate = v.to_string();
            }
        }
        // 传 null 表示回到内置预设
        if let Some(v) = j.get("coldScene") {
            self.cold_scene = match v {
                Json::Null => None,
                Json::Str(s) => Some(s.clone()),
                other => Some(other.dump()),
            };
        }
        if let Some(v) = j.get("panelScene") {
            self.panel_scene = match v {
                Json::Null => None,
                Json::Str(s) => Some(s.clone()),
                other => Some(other.dump()),
            };
        }
    }

    pub fn apply_text(&mut self, s: &str) {
        if let Some(j) = Json::parse(s) {
            self.apply_json(&j);
        }
    }

    pub fn load(path: &std::path::Path) -> Config {
        let mut cfg = Config::default();
        if let Ok(s) = std::fs::read_to_string(path) {
            cfg.apply_text(&s);
        }
        cfg
    }

    pub fn save(&self, path: &std::path::Path) {
        let mut s = String::new();
        s.push_str("{\n");
        s.push_str(&format!("  \"theme\": \"{}\",\n", self.theme));
        s.push_str(&format!("  \"cold\": \"{}\",\n", self.cold));
        s.push_str(&format!("  \"panel\": \"{}\",\n", self.panel));
        s.push_str(&format!("  \"fps\": {},\n", self.fps));
        s.push_str(&format!("  \"unit\": \"{}\",\n", self.unit));
        s.push_str(&format!("  \"showTemps\": {},\n", self.show_temps));
        s.push_str(&format!("  \"gui\": {},\n", self.gui));
        s.push_str(&format!("  \"autoStart\": {},\n", self.auto_start));
        s.push_str(&format!("  \"coldFit\": \"{}\",\n", self.cold_fit));
        s.push_str(&format!("  \"boxFit\": \"{}\",\n", self.box_fit));
        s.push_str(&format!("  \"panelRotate\": \"{}\",\n", self.panel_rotate));
        match &self.cold_scene {
            Some(sc) => s.push_str(&format!("  \"coldScene\": {},\n", sc)),
            None => s.push_str("  \"coldScene\": null,\n"),
        }
        match &self.panel_scene {
            Some(sc) => s.push_str(&format!("  \"panelScene\": {}\n", sc)),
            None => s.push_str("  \"panelScene\": null\n"),
        }
        s.push_str("}\n");
        // 原子替换：避免热加载线程读到半截 JSON（写 config.json.tmp 成功后同卷改名覆盖）
        save_atomic(path, s.as_bytes());
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\"theme\":\"{}\",\"cold\":\"{}\",\"panel\":\"{}\",\"fps\":{},\"unit\":\"{}\",\"showTemps\":{},\"gui\":{},\"autoStart\":{},\"panelRotate\":\"{}\",\"coldFit\":\"{}\",\"boxFit\":\"{}\",\"coldScene\":{},\"panelScene\":{}}}",
            self.theme,
            self.cold,
            self.panel,
            self.fps,
            self.unit,
            self.show_temps,
            self.gui,
            self.auto_start,
            self.panel_rotate,
            self.cold_fit,
            self.box_fit,
            self.cold_scene.clone().unwrap_or_else(|| "null".into()),
            self.panel_scene.clone().unwrap_or_else(|| "null".into())
        )
    }
}

/// 原子落盘：先写同目录的 `config.json.tmp` 并 flush，再用 `fs::rename`
/// （Windows 下走 MoveFileExW + MOVEFILE_REPLACE_EXISTING，同卷改名是原子的）
/// 覆盖正式文件；失败时清掉残留 .tmp，避免目录里堆积半截文件。
/// 多个线程（窗口线程、8787 控制台）可能同时调，用一把全局锁串行化。
fn save_atomic(path: &std::path::Path, data: &[u8]) {
    use std::io::Write;
    use std::sync::Mutex;
    static LOCK: Mutex<()> = Mutex::new(());
    let _g = match LOCK.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let tmp = path.with_extension("json.tmp");
    let mut ok = false;
    if let Ok(mut f) = std::fs::File::create(&tmp) {
        if f.write_all(data).is_ok() && f.sync_all().is_ok() {
            ok = true;
        }
    }
    if ok {
        if std::fs::rename(&tmp, path).is_ok() {
            return;
        }
    }
    let _ = std::fs::remove_file(&tmp);
}
