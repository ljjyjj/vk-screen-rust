// 本地控制台：127.0.0.1:8787（可在 config.json 里把 gui 设为 false 关掉）
use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::clock::now;
use crate::config::Config;
use crate::json::Json;
use crate::push::Runtime;
use crate::scene::{self, Scene};
use crate::stats::{Hist, Stats};
use crate::theme;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct Shared {
    pub cfg: Mutex<Config>,
    pub cfg_path: PathBuf,
    pub stats: Arc<Mutex<Stats>>,
    pub hist: Arc<Mutex<Hist>>,
    pub rt: Arc<Mutex<Runtime>>,
    pub preview_assets: Mutex<Assets>,
}

impl Shared {
    pub fn cold_scene(&self) -> Scene {
        let cfg = self.cfg.lock().unwrap();
        match &cfg.cold_scene {
            Some(s) => scene_from(s, 480, 480).unwrap_or_else(|| scene::preset_cold(&cfg.cold)),
            None => scene::preset_cold(&cfg.cold),
        }
    }
    pub fn panel_scene(&self) -> Scene {
        let cfg = self.cfg.lock().unwrap();
        match &cfg.panel_scene {
            Some(s) => scene_from(s, 960, 360).unwrap_or_else(|| scene::preset_panel(&cfg.panel)),
            None => scene::preset_panel(&cfg.panel),
        }
    }
}

/// 兼容两种存法：存的是 JSON 文本，或存的是被再包一层的 JSON 字符串
fn scene_from(s: &str, w: i32, h: i32) -> Option<Scene> {
    let mut j = Json::parse(s)?;
    if let Some(inner) = j.as_str() {
        j = Json::parse(&inner.to_string())?;
    }
    Some(Scene::from_json(&j, w, h))
}

const HTML: &str = r#"<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><title>VK 双屏控制台</title>
<style>
:root{--bg:#0b0e14;--card:#121826;--line:#1e2940;--tx:#e8eef8;--dim:#8aa0bd;--acc:#3c96f0}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--tx);font:14px/1.5 -apple-system,"Segoe UI","Microsoft YaHei",sans-serif}
header{padding:16px 24px;border-bottom:1px solid var(--line);display:flex;align-items:center;gap:12px}
h1{font-size:16px;margin:0;font-weight:600;letter-spacing:.5px}
.pill{font-size:12px;color:var(--dim);border:1px solid var(--line);padding:2px 10px;border-radius:20px}
.rust{font-size:11px;color:#3c96f0;border:1px solid #24405f;padding:2px 8px;border-radius:20px}
main{display:grid;grid-template-columns:minmax(420px,1fr) auto;gap:18px;padding:18px 24px 40px;align-items:start}
.card{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:14px;margin-bottom:16px}
.card h2{font-size:12px;color:var(--dim);margin:0 0 10px;font-weight:600;letter-spacing:.6px}
textarea{width:100%;height:190px;background:#0a0f18;color:#cfe2f7;border:1px solid var(--line);border-radius:10px;padding:10px;font:12px/1.45 Consolas,monospace;resize:vertical}
.swatches{display:grid;grid-template-columns:repeat(5,1fr);gap:8px}
.sw{height:42px;border-radius:10px;border:2px solid transparent;cursor:pointer;position:relative;overflow:hidden}
.sw.on{border-color:#fff;box-shadow:0 0 0 2px rgba(60,150,240,.5)}
.sw span{position:absolute;bottom:2px;left:0;right:0;text-align:center;font-size:10px;color:#fff;text-shadow:0 1px 2px #000}
.row{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin-top:10px}
.chip{border:1px solid var(--line);border-radius:8px;padding:5px 11px;cursor:pointer;background:#0f1521;font-size:12px}
.chip.on{border-color:var(--acc);background:#122033;color:#fff}
button.act{background:var(--acc);color:#fff;border:0;border-radius:9px;padding:8px 16px;cursor:pointer;font-size:13px}
.previews{display:flex;gap:16px;align-items:flex-start;position:sticky;top:18px}
.dev{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:12px;text-align:center}
.dev h3{margin:0 0 8px;font-size:11px;color:var(--dim);font-weight:600}
.dev img{border-radius:8px;display:block;background:#000;image-rendering:pixelated}
.dev.cold img{width:300px}
.dev.box img{width:190px}
.foot{color:var(--dim);font-size:12px;margin-top:8px}
.keys{color:#6f86a6;font-size:11px;margin-top:6px;line-height:1.6}
code{background:#0a0f18;padding:1px 4px;border-radius:4px;color:#9ecbff}
</style></head><body>
<header><h1>VK 双屏控制台</h1><span class="rust">RUST</span><span class="pill" id="status">连接中…</span></header>
<main>
  <div>
    <div class="card"><h2>主题配色</h2><div class="swatches" id="themes"></div>
      <div class="row" id="fpsRow"></div>
      <div class="foot">帧率越高越顺，但 USB 带宽和 CPU 也涨</div>
    </div>
    <div class="card"><h2>冷头 480×480 场景</h2>
      <div class="row" id="coldPresets"></div>
      <textarea id="coldJson" spellcheck="false"></textarea>
      <div class="row"><button class="act" onclick="applyScene('cold')">应用冷头场景</button><span class="chip" onclick="resetScene('cold')">恢复内置预设</span></div>
      <div class="keys">图元：<code>clock</code> <code>text</code> <code>time</code> <code>date</code> <code>bar</code> <code>ring</code> <code>graph</code> <code>rect</code> <code>line</code> <code>image</code> <code>video</code></div>
    </div>
    <div class="card"><h2>机箱屏 360×960 场景</h2>
      <div class="row" id="panelPresets"></div>
      <textarea id="panelJson" spellcheck="false"></textarea>
      <div class="row"><button class="act" onclick="applyScene('panel')">应用机箱屏场景</button><span class="chip" onclick="resetScene('panel')">恢复内置预设</span></div>
      <div class="keys">变量：<code>{cpu}</code> <code>{ram}</code> <code>{gpu_util}</code> <code>{gpu_temp}</code> <code>{cpu_temp}</code> <code>{gpu_clock}</code> <code>{gpu_power}</code> <code>{mem_used}</code> <code>{gpu_mem_used}</code> <code>{disk_free}</code> <code>{hh}</code> <code>{mm}</code> <code>{ss}</code> <code>{time}</code> <code>{date}</code></div>
    </div>
  </div>
  <div class="previews">
    <div class="dev cold"><h3>冷头实时预览</h3><img id="pCold" src="/preview/cold.bmp"></div>
    <div class="dev box"><h3>机箱屏实时预览</h3><img id="pBox" src="/preview/box.bmp"></div>
  </div>
</main>
<script>
let cfg={}, presets={};
const THEMES_NAMES={glacier:'冰川蓝',aurora:'极光青',lava:'熔岩橙',cyber:'赛博紫',mono:'极简黑白'};
const THEMES_COLORS={glacier:['#080b11','#78beff'],aurora:['#061010','#6ef0c8'],lava:['#0e0808','#ff9650'],cyber:['#0a0614','#c878ff'],mono:['#060606','#dcdcdc']};
function drawThemes(){
  document.getElementById('themes').innerHTML=Object.keys(THEMES_NAMES).map(k=>
    '<div class="sw '+(cfg.theme===k?'on':'')+'" style="background:linear-gradient(160deg,'+THEMES_COLORS[k][0]+','+THEMES_COLORS[k][1]+')" onclick="setTheme(\''+k+'\')"><span>'+THEMES_NAMES[k]+'</span></div>').join('');
  document.getElementById('fpsRow').innerHTML=[15,30,60].map(f=>'<span class="chip '+(cfg.fps===f?'on':'')+'" onclick="setFps('+f+')">'+f+' fps</span>').join('');
}
function drawPresets(){
  const ck=Object.keys(presets).filter(k=>k.startsWith('cold:')).map(k=>[k.slice(5),presets[k]]);
  const pk=Object.keys(presets).filter(k=>k.startsWith('panel:'));
  document.getElementById('coldPresets').innerHTML=ck.map(p=>'<span class="chip" onclick="loadPreset(\'coldJson\',\''+p[0]+'\')">'+p[0]+'</span>').join('');
  document.getElementById('panelPresets').innerHTML=pk.map(k=>'<span class="chip" onclick="loadPreset(\'panelJson\',\''+k.slice(6)+'\')">'+k.slice(6)+'</span>').join('');
}
function loadPreset(box,style){
  const pre=box==='coldJson'?'cold:':'panel:';
  document.getElementById(box).value=JSON.stringify(presets[pre+style],null,2);
}
function fillJson(){ document.getElementById('coldJson').value=cfg.coldScene?JSON.stringify(cfg.coldScene,null,2):'(当前用内置预设：'+cfg.cold+')'; document.getElementById('panelJson').value=cfg.panelScene?JSON.stringify(cfg.panelScene,null,2):'(当前用内置预设：'+cfg.panel+')'; }
function post(patch){ fetch('/config',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(patch)}).then(()=>fetch('/config').then(r=>r.json()).then(c=>{cfg=c;drawThemes();fillJson();tick()})) }
function setTheme(k){post({theme:k})}
function setFps(f){post({fps:f})}
function applyScene(which){
  const box=which==='cold'?'coldJson':'panelJson';
  let v; try{ v=JSON.parse(document.getElementById(box).value) }catch(e){ alert('JSON 有语法错误：'+e.message); return }
  post(which==='cold'?{coldScene:v}:{panelScene:v});
}
function resetScene(which){ post(which==='cold'?{coldScene:null}:{panelScene:null}) }
function tick(){ const t=Date.now(); document.getElementById('pCold').src='/preview/cold.bmp?t='+t; document.getElementById('pBox').src='/preview/box.bmp?t='+t; setTimeout(tick,1000) }
function stat(){fetch('/status').then(r=>r.json()).then(s=>{document.getElementById('status').textContent=s.devices+' 块屏在线 · '+s.fps_actual+' fps · CPU '+s.cpu+'%'}).catch(()=>{})}
Promise.all([fetch('/config').then(r=>r.json()),fetch('/presets').then(r=>r.json())]).then(([c,p])=>{cfg=c;presets=p;drawThemes();drawPresets();fillJson();});
stat(); setInterval(stat,2000); tick();
</script></body></html>"#;

fn status_json(sh: &Shared) -> String {
    let rt = sh.rt.lock().unwrap();
    let st = sh.stats.lock().unwrap();
    format!(
        "{{\"devices\":{},\"fps_actual\":\"{}\",\"frames\":{},\"fails\":{},\"cpu\":{},\"ready\":{}}}",
        rt.devs.len(),
        rt.fps,
        rt.frames,
        rt.fails,
        st.cpu,
        rt.ready
    )
}

fn preview(sh: &Shared, is_box: bool) -> Vec<u8> {
    let st = sh.stats.lock().unwrap().clone();
    let h = sh.hist.lock().unwrap().clone();
    let th = theme::get(&sh.cfg.lock().unwrap().theme);
    let n = now();
    let sc = if is_box { sh.panel_scene() } else { sh.cold_scene() };
    let mut cv = Canvas::new(sc.w.max(1), sc.h.max(1));
    let mut assets = sh.preview_assets.lock().unwrap();
    scene::render(&mut cv, &sc, &n, &st, &h, &th, &mut assets, true);
    cv.to_bmp()
}

/// 请求体上限：本机控制台的 JSON 都是几百字节，1 MB 已经绰绰有余
const MAX_BODY: usize = 1024 * 1024;

fn handle(mut s: TcpStream, sh: Arc<Shared>) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    loop {
        match s.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = find_head_end(&buf) {
                    let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                    let mut lines = head.lines();
                    let first = lines.next().unwrap_or("");
                    let mut it = first.split_whitespace();
                    let method = it.next().unwrap_or("GET").to_string();
                    let path = it.next().unwrap_or("/").split('?').next().unwrap_or("/").to_string();
                    let mut clen = 0usize;
                    for l in lines {
                        let ll = l.to_ascii_lowercase();
                        if let Some(v) = ll.strip_prefix("content-length:") {
                            // 上限保护：本机控制台所有请求体都是几百字节的 JSON，
                            // 声明超过 MAX_BODY 的一律按 0 处理，免得被误传/恶意值拖进长循环或超大分配
                            clen = v.trim().parse::<usize>().unwrap_or(0).min(MAX_BODY);
                        }
                    }
                    let body_start = pos + 4;
                    while buf.len() < body_start + clen {
                        match s.read(&mut tmp) {
                            Ok(0) => break,
                            Ok(n) => buf.extend_from_slice(&tmp[..n]),
                            Err(_) => break,
                        }
                    }
                    // 只取 Content-Length 声明的这一段：keep-alive / 粘包时，后面还挂着下一个请求的字节
                    let end = body_start + clen.min(buf.len().saturating_sub(body_start));
                    let body = String::from_utf8_lossy(&buf[body_start..end]).to_string();
                    respond(&mut s, &sh, &method, &path, &body);
                    return;
                }
            }
            Err(_) => return,
        }
    }
}

fn find_head_end(b: &[u8]) -> Option<usize> {
    b.windows(4).position(|w| w == b"\r\n\r\n")
}

fn respond(s: &mut TcpStream, sh: &Shared, method: &str, path: &str, body: &str) {
    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            send(s, "200 OK", "text/html; charset=utf-8", HTML.as_bytes());
        }
        ("GET", "/status") => {
            let j = status_json(sh);
            send(s, "200 OK", "application/json", j.as_bytes());
        }
        ("GET", "/config") => {
            let j = sh.cfg.lock().unwrap().to_json();
            send(s, "200 OK", "application/json", j.as_bytes());
        }
        ("GET", "/presets") => {
            let j = scene::presets().dump();
            send(s, "200 OK", "application/json", j.as_bytes());
        }
        ("POST", "/config") => {
            {
                let mut cfg = sh.cfg.lock().unwrap();
                cfg.apply_text(body);
                cfg.save(&sh.cfg_path);
            }
            send(s, "200 OK", "text/plain", b"ok");
        }
        ("GET", "/show") => {
            crate::window::show_main();
            send(s, "200 OK", "text/plain", b"shown");
        }
        ("POST", "/quit") => {
            sh.rt.lock().unwrap().quit = true;
            send(s, "200 OK", "text/plain", b"bye");
        }
        ("POST", "/restart") => {
            sh.rt.lock().unwrap().restart = true;
            send(s, "200 OK", "text/plain", b"ok");
        }
        ("GET", p) if p.starts_with("/preview/") => {
            let is_box = p.contains("box");
            let bmp = preview(sh, is_box);
            send(s, "200 OK", "image/bmp", &bmp);
        }
        _ => send(s, "404 Not Found", "text/plain", b"nf"),
    }
}

fn send(s: &mut TcpStream, code: &str, ctype: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        code,
        ctype,
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
    let _ = s.flush();
}

pub fn serve(sh: Arc<Shared>, port: u16) {
    std::thread::spawn(move || {
        let listener = match TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => l,
            Err(_) => return,
        };
        for c in listener.incoming() {
            if let Ok(stream) = c {
                let sh2 = sh.clone();
                std::thread::spawn(move || handle(stream, sh2));
            }
        }
    });
}
