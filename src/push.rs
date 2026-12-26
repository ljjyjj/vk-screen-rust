// Node 桥接进程管理：Rust 渲染好 BGRA 帧 → 管道 → 32 位 node 调 PushData 上屏
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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
}

pub struct Bridge {
    pub child: Child,
    pub stdin: Option<ChildStdin>,
    runtime: Arc<Mutex<Runtime>>,
}

impl Bridge {
    pub fn spawn(exe_dir: &Path, runtime: Arc<Mutex<Runtime>>) -> std::io::Result<Bridge> {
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

        {
            let rt = runtime.clone();
            let log = exe_dir.join("push.log");
            std::thread::spawn(move || {
                let r = BufReader::new(stdout);
                for line in r.lines().flatten() {
                    let line = line.trim().to_string();
                    let mut rt = rt.lock().unwrap();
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
                            match rt.devs.iter_mut().find(|x| x.idx == d.idx) {
                                Some(slot) => *slot = d,
                                None => rt.devs.push(d),
                            }
                        }
                    } else if line == "READY" {
                        rt.ready = true;
                    }
                    drop(rt);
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
        Ok(Bridge { child, stdin: Some(stdin), runtime })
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
    use std::fs::OpenOptions;
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} {}", crate::clock::now().date_str(), msg);
    }
}
