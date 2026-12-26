// Node 桥接进程管理：Rust 渲染好 BGRA 帧 → 管道 → 32 位 node 调 PushData 上屏
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 渲染线程是否已经彻底收工（帧循环退出 + 桥 retire 完成）。
/// 退出时窗口线程按这个标志做「限时等待」，比盲等一段固定时间可靠：
/// 等它就等于确认"此刻已经没有线程在写 USB 帧"，然后才销毁窗口释放 App。
pub static RENDER_STOPPED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[derive(Clone)]
pub struct Dev {
    pub idx: u32,
    pub w: i32,
    pub h: i32,
    pub is_box: bool,
}

#[derive(Default)]
pub struct Runtime {
    pub devs: Vec<Dev>,
    pub ready: bool,
    pub frames: u64,
    pub fails: u64,
    pub fps: u32,
    pub restart: bool,
    pub quit: bool,
    /// 当前桥的世代号：只有本世代桥的输出才允许写 devs / ready。
    /// 桥被替换后，旧桥上那些"晚到"的 DEV/READY 行会被直接丢弃，不会污染新桥状态。
    pub cur_gen: u64,
}

pub struct Bridge {
    pub child: Child,
    pub stdin: Option<ChildStdin>,
    runtime: Arc<Mutex<Runtime>>,
    /// 本桥的世代号
    pub gen: u64,
}

/// 只接受"当世代"桥的输出。返回 true 表示这一行被采纳（可以照抄进日志）。
fn apply_line(rt: &Arc<Mutex<Runtime>>, gen: u64, line: &str) -> bool {
    if let Ok(mut r) = rt.lock() {
        if r.cur_gen != gen {
            return false;
        }
        if let Some(rest) = line.strip_prefix("DEV ") {
            let p: Vec<&str> = rest.split_whitespace().collect();
            if p.len() >= 4 {
                // 桥会重复上报同一块屏，按 idx 去重覆盖，绝不能让 devs 越堆越多
                let d = Dev {
                    idx: p[0].parse().unwrap_or(0),
                    w: p[1].parse().unwrap_or(480),
                    h: p[2].parse().unwrap_or(480),
                    is_box: p[3] == "1",
                };
                match r.devs.iter_mut().find(|x| x.idx == d.idx) {
                    Some(slot) => *slot = d,
                    None => r.devs.push(d),
                }
            }
        } else if line == "READY" {
            r.ready = true;
        }
        return true;
    }
    false
}

impl Bridge {
    pub fn spawn(exe_dir: &Path, runtime: Arc<Mutex<Runtime>>) -> std::io::Result<Bridge> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_GEN: AtomicU64 = AtomicU64::new(1);
        let gen = NEXT_GEN.fetch_add(1, Ordering::SeqCst);

        let node = exe_dir.join("node").join("node.exe");
        let script = exe_dir.join("push.js");
        let mut child = Command::new(node)
            .arg(script)
            .current_dir(exe_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();

        // 登记世代：从这一刻起，上一代桥的输出线程说什么都不算数了
        if let Ok(mut rt) = runtime.lock() {
            rt.cur_gen = gen;
            rt.ready = false;
        }

        {
            let rt = runtime.clone();
            let log = exe_dir.join("push.log");
            std::thread::spawn(move || {
                let r = BufReader::new(stdout);
                for line in r.lines().flatten() {
                    let line = line.trim().to_string();
                    if !apply_line(&rt, gen, &line) {
                        continue; // 旧世代的残留输出，丢弃
                    }
                    append_log(&log, &format!("[out] {}", line));
                }
            });
        }
        {
            let log = exe_dir.join("push.log");
            let mut err = stderr;
            std::thread::spawn(move || {
                let mut s = String::new();
                let _ = err.read_to_string(&mut s);
                append_log(&log, &format!("[err] {}", s));
            });
        }
        Ok(Bridge { child, stdin: Some(stdin), runtime, gen })
    }

    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn ready(&self) -> bool {
        self.runtime.lock().unwrap().ready
    }

    pub fn push(&mut self, idx: u32, w: i32, h: i32, buf: &[u8]) -> std::io::Result<()> {
        let mut hdr = [0u8; 12];
        hdr[0..4].copy_from_slice(&idx.to_le_bytes());
        hdr[4..8].copy_from_slice(&(w as u32).to_le_bytes());
        hdr[8..12].copy_from_slice(&(h as u32).to_le_bytes());
        self.stdin.as_mut().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "closed"))?.write_all(&hdr)?;
        self.stdin.as_mut().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "closed"))?.write_all(buf)?;
        Ok(self.stdin.as_mut().map(|s| s.flush()).transpose()?.unwrap_or(()))
    }

    /// 优雅停机：先关掉管道让 node 桥把当前这一帧写完自己退出。
    /// 返回 true 表示它确实自己退了；false 表示超时还在（调用方自己决定要不要收拾）。
    pub fn shutdown(&mut self, wait_ms: u64) -> bool {
        self.stdin = None;
        let t0 = std::time::Instant::now();
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return true,
                _ => {}
            }
            if t0.elapsed().as_millis() as u64 >= wait_ms {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// 桥进程的退出码（还在跑就是 None）
    pub fn exit_code(&mut self) -> Option<i32> {
        match self.child.try_wait() {
            Ok(Some(st)) => Some(st.code().unwrap_or(-1)),
            _ => None,
        }
    }

    /// 停桥：先优雅，超时再收尸，绝不留着旧桥继续抢设备
    pub fn retire(&mut self) {
        let graceful = self.shutdown(2500);
        let code = self.exit_code();
        if !graceful {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        append_log(
            &log_hint(),
            &format!(
                "bridge retired: graceful={} code={:?} (None=被信号/强杀)",
                graceful, code
            ),
        );
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        append_log(&log_hint(), "bridge killed (force)");
    }
}

/// 统一往 exe 目录的 push.log 写（子进程生命周期用，不依赖外面传路径）
fn log_hint() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("push.log")
}

pub fn append_log(path: &Path, msg: &str) {
    use std::io::Write;
    use std::sync::Mutex;
    // 桥 stdout 线程、渲染线程、窗口线程都会写同一份 push.log：
    // 1) 进程内用一把锁串行化，避免同一行被两段拼接；
    // 2) 先拼成完整一行再一次 write_all，落到系统层就是单次 WriteFile（O_APPEND 语义）。
    static LOCK: Mutex<()> = Mutex::new(());
    let _g = match LOCK.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let line = format!("{} {}\n", crate::clock::now().date_str(), msg);
        let _ = f.write_all(line.as_bytes());
    }
}
