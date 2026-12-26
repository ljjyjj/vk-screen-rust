// 本地时间 + 格式化
#[repr(C)]
#[derive(Default)]
pub struct SystemTime {
    pub year: u16,
    pub month: u16,
    pub dow: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub ms: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(t: *mut SystemTime);
}

#[derive(Clone, Copy, Default)]
pub struct Now {
    pub y: u16,
    pub mo: u16,
    pub d: u16,
    pub wd: u16,
    pub h: u16,
    pub mi: u16,
    pub s: u16,
    pub ms: u16,
}

pub fn now() -> Now {
    let mut st = SystemTime::default();
    unsafe { GetLocalTime(&mut st) };
    Now { y: st.year, mo: st.month, d: st.day, wd: st.dow, h: st.hour, mi: st.minute, s: st.second, ms: st.ms }
}

impl Now {
    pub fn secs_f(&self) -> f64 {
        self.s as f64 + self.ms as f64 / 1000.0
    }
    pub fn hhmm(&self) -> String {
        format!("{:02}:{:02}", self.h, self.mi)
    }
    pub fn date_str(&self) -> String {
        const WD: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
        let w = WD[(self.wd as usize).min(6)];
        format!("{:04}-{:02}-{:02} {}", self.y, self.mo, self.d, w)
    }
}
