// 硬件遥测：CPU / 内存 / GPU（nvidia-smi）
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const HIST: usize = 60;

#[derive(Clone, Default)]
pub struct Stats {
    pub cpu: i32,
    pub ram: i32,
    pub gpu_temp: i32,
    pub gpu_util: i32,
    pub gpu_clock: i32,
    pub gpu_power: i32,
    pub cpu_temp: i32,
    pub mem_used_g: f64,
    pub mem_total_g: f64,
    pub gpu_mem_used: i32,
    pub gpu_mem_total: i32,
    pub disk_free_g: f64,
    pub disk_total_g: f64,
    pub disk_pct: i32,
}

#[derive(Default, Clone)]
pub struct Hist {
    pub cpu: Vec<i32>,
    pub gpu: Vec<i32>,
    pub last: Option<Instant>,
}

impl Hist {
    pub fn push(&mut self, cpu: i32, gpu: i32) {
        let now = Instant::now();
        if let Some(l) = self.last {
            if now.duration_since(l) < Duration::from_millis(1000) {
                return;
            }
        }
        self.last = Some(now);
        self.cpu.push(cpu);
        if self.cpu.len() > HIST {
            self.cpu.remove(0);
        }
        self.gpu.push(gpu);
        if self.gpu.len() > HIST {
            self.gpu.remove(0);
        }
    }
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn v(&self) -> u64 {
        ((self.high as u64) << 32) | self.low as u64
    }
}

#[repr(C)]
#[derive(Default)]
struct MemoryStatusEx {
    length: u32,
    memory_load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page: u64,
    avail_page: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended: u64,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GlobalMemoryStatusEx(lp: *mut MemoryStatusEx) -> i32;
}

fn cpu_times() -> (u64, u64) {
    let mut idle = FileTime::default();
    let mut kern = FileTime::default();
    let mut user = FileTime::default();
    unsafe { GetSystemTimes(&mut idle, &mut kern, &mut user) };
    (idle.v(), kern.v() + user.v())
}

fn disk() -> (f64, f64, i32) {
    #[repr(C)]
    struct U64x3 {
        free: u64,
        total: u64,
        avail: u64,
    }
    extern "system" {
        fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, avail: *mut u64) -> i32;
    }
    let path: Vec<u16> = "C:\\".encode_utf16().chain(std::iter::once(0)).collect();
    let (mut fr, mut to, mut av) = (0u64, 0u64, 0u64);
    let _ = U64x3 { free: 0, total: 0, avail: 0 };
    unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut fr, &mut to, &mut av) };
    let total = to as f64 / 1_073_741_824.0;
    let free = fr as f64 / 1_073_741_824.0;
    let pct = if to > 0 { (100.0 * (1.0 - fr as f64 / to as f64)) as i32 } else { 0 };
    (free, total, pct)
}

fn mem() -> (f64, f64, i32) {
    let mut m = MemoryStatusEx::default();
    m.length = std::mem::size_of::<MemoryStatusEx>() as u32;
    unsafe { GlobalMemoryStatusEx(&mut m) };
    let total = m.total_phys as f64 / 1_073_741_824.0;
    let free = m.avail_phys as f64 / 1_073_741_824.0;
    let pct = if m.total_phys > 0 {
        (100.0 * (1.0 - m.avail_phys as f64 / m.total_phys as f64)) as i32
    } else {
        0
    };
    (total - free, total, pct)
}

fn sample_gpu(stats: &Arc<Mutex<Stats>>) {
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let smi = format!("{}\\System32\\nvidia-smi.exe", sysroot);
    let out = Command::new(smi)
        .args(["--query-gpu=temperature.gpu,utilization.gpu,clocks.sm,power.draw,memory.used,memory.total", "--format=csv,noheader,nounits"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout);
        let parts: Vec<&str> = s.trim().split(',').map(|x| x.trim()).collect();
        if parts.len() >= 4 {
            let mut st = stats.lock().unwrap();
            if let Ok(v) = parts[0].parse::<f64>() { st.gpu_temp = v as i32; }
            if let Ok(v) = parts[1].parse::<f64>() { st.gpu_util = v as i32; }
            if let Ok(v) = parts[2].parse::<f64>() { st.gpu_clock = v as i32; }
            if let Ok(v) = parts[3].parse::<f64>() { st.gpu_power = v.round() as i32; }
            if parts.len() >= 6 {
                if let Ok(v) = parts[4].parse::<f64>() { st.gpu_mem_used = v as i32; }
                if let Ok(v) = parts[5].parse::<f64>() { st.gpu_mem_total = v as i32; }
            }
        }
    }
}

pub fn spawn_sampler(stats: Arc<Mutex<Stats>>) {
    std::thread::spawn(move || {
        let mut last = cpu_times();
        let mut n: u32 = 0;
        loop {
            std::thread::sleep(Duration::from_millis(if n % 2 == 0 { 1000 } else { 1000 }));
            n += 1;
            let cur = cpu_times();
            let d_idle = cur.0.saturating_sub(last.0) as f64;
            let d_all = cur.1.saturating_sub(last.1) as f64;
            last = cur;
            let (used, total, pct) = mem();
            let (dfree, dtotal, dpct) = disk();
            {
                let mut st = stats.lock().unwrap();
                if d_all > 0.0 {
                    st.cpu = (100.0 * (1.0 - d_idle / d_all)).round() as i32;
                }
                st.ram = pct;
                st.mem_used_g = used;
                st.mem_total_g = total;
                st.disk_free_g = dfree;
                st.disk_total_g = dtotal;
                st.disk_pct = dpct;
            }
            if n % 2 == 0 {
                sample_gpu(&stats);
            }
        }
    });
}

pub fn temp_str(t: i32) -> String {
    if t > 0 {
        format!("{}C", t)
    } else {
        "--".to_string()
    }
}
