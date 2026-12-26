// 软件光栅画布：BGRA32，直出 USB 屏
pub type Col = [i32; 3];

pub const fn c(r: i32, g: i32, b: i32) -> Col {
    [r, g, b]
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub buf: Vec<u8>,
    /// 单调递增的实例号。堆地址会被复用（反复 new 同样尺寸的 Canvas 时几乎必然复用），
    /// 所以“缓存是不是指向同一块画布”只能用实例号判断，不能用 buf.as_ptr()。
    pub id: u64,
}

fn glyph(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
        '3' => [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        ':' => [0, 0b00100, 0b00100, 0, 0b00100, 0b00100, 0],
        '.' => [0, 0, 0, 0, 0, 0b01100, 0b01100],
        '-' => [0, 0, 0, 0b11111, 0, 0, 0],
        '+' => [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0],
        '%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        _ => [0; 7],
    }
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let w = w.max(1);
        let h = h.max(1);
        // 尺寸一律用 i64 算再转 usize：i32 相乘溢出后强转 usize 会变成天文数字，
        // 直接 vec![0; 天文数字] 就是一次“必崩”的分配
        let n = (w as i64).saturating_mul(h as i64).saturating_mul(4);
        Canvas { w, h, buf: vec![0u8; n as usize], id }
    }

    pub fn clear(&mut self, col: Col) {
        let b = &mut self.buf;
        let mut i = 0;
        while i + 3 < b.len() {
            b[i] = col[2] as u8;
            b[i + 1] = col[1] as u8;
            b[i + 2] = col[0] as u8;
            b[i + 3] = 255;
            i += 4;
        }
    }

    #[inline]
    pub fn px(&mut self, x: i32, y: i32, col: Col, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        if a >= 1.0 {
            self.buf[i] = col[2] as u8;
            self.buf[i + 1] = col[1] as u8;
            self.buf[i + 2] = col[0] as u8;
            self.buf[i + 3] = 255;
            return;
        }
        let inv = 1.0 - a;
        for k in 0..3usize {
            let v = self.buf[i + k] as f32 * inv + col[2 - k] as f32 * a;
            self.buf[i + k] = v as u8;
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, col: Col, a: f32) {
        let mut yy = y;
        while yy < y + h {
            let mut xx = x;
            while xx < x + w {
                self.px(xx, yy, col, a);
                xx += 1;
            }
            yy += 1;
        }
    }

    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, wid: i32, col: Col, a: f32) {
        let (mut x0, mut y0) = (x0, y0);
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;
        let half = if wid <= 1 { 0 } else { (wid - 1) / 2 };
        loop {
            if wid <= 1 {
                self.px(x0, y0, col, a);
            } else {
                let mut oy = -half;
                while oy <= half {
                    let mut ox = -half;
                    while ox <= half {
                        self.px(x0 + ox, y0 + oy, col, a);
                        ox += 1;
                    }
                    oy += 1;
                }
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x0 += sx;
            }
            if e2 < dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn arc(&mut self, cx: f64, cy: f64, r: f64, from: f64, to: f64, wid: i32, col: Col, a: f32) {
        let steps = ((r * (to - from).abs() / 2.0) as i32).max(20);
        let mut prev: Option<(f64, f64)> = None;
        for i in 0..=steps {
            let t = from + (to - from) * (i as f64 / steps as f64);
            let x = cx + t.cos() * r;
            let y = cy + t.sin() * r;
            if let Some((px_, py_)) = prev {
                self.line(px_ as i32, py_ as i32, x as i32, y as i32, wid, col, a);
            }
            prev = Some((x, y));
        }
    }

    pub fn circle(&mut self, cx: f64, cy: f64, r: f64, wid: i32, col: Col, a: f32) {
        self.arc(cx, cy, r, 0.0, std::f64::consts::PI * 2.0, wid, col, a);
    }

    pub fn disc(&mut self, cx: f64, cy: f64, r: f64, col: Col, a: f32) {
        let ri = r as i32;
        let mut y = -ri;
        while y <= ri {
            let span = (r * r - (y as f64) * (y as f64)).max(0.0).sqrt() as i32;
            let mut x = -span;
            while x <= span {
                self.px(cx as i32 + x, cy as i32 + y, col, a);
                x += 1;
            }
            y += 1;
        }
    }

    pub fn ring(&mut self, cx: f64, cy: f64, r: f64, wid: i32, pct: f64, col: Col, base: Option<Col>) {
        if let Some(b) = base {
            self.circle(cx, cy, r, wid, b, 1.0);
        }
        let from = -std::f64::consts::PI / 2.0;
        let p = (pct / 100.0).clamp(0.0, 1.0);
        let to = from + std::f64::consts::PI * 2.0 * p;
        self.arc(cx, cy, r, from, to, wid, col, 1.0);
    }

    pub fn text(&mut self, x: i32, y: i32, s: &str, scale: i32, col: Col, spacing: i32) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            let g = glyph(ch.to_ascii_uppercase());
            for row in 0..7 {
                let bits = g[row];
                for col_i in 0..5 {
                    if bits & (1 << (4 - col_i)) != 0 {
                        self.rect(cx + col_i * scale, y + row as i32 * scale, scale, scale, col, 1.0);
                    }
                }
            }
            cx += (5 + spacing) * scale;
        }
        cx
    }

    pub fn tw(&self, s: &str, scale: i32, spacing: i32) -> i32 {
        s.chars().count() as i32 * (5 + spacing) * scale
    }

    pub fn tc(&mut self, cx: i32, y: i32, s: &str, scale: i32, col: Col, spacing: i32) {
        let w = self.tw(s, scale, spacing);
        self.text(cx - w / 2, y, s, scale, col, spacing);
    }

    /// 24 位 BMP（浏览器 <img> 直接能显示，省掉 PNG 压缩）
    pub fn to_bmp(&self) -> Vec<u8> {
        let row_raw = self.w * 3;
        let pad = (4 - row_raw % 4) % 4;
        let row = row_raw + pad;
        let data_size = row * self.h;
        let file_size = 54 + data_size;
        let mut out = Vec::with_capacity(file_size as usize);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&(file_size as u32).to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&self.w.to_le_bytes());
        out.extend_from_slice(&self.h.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&24u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data_size as u32).to_le_bytes());
        out.extend_from_slice(&2835u32.to_le_bytes());
        out.extend_from_slice(&2835u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for y in (0..self.h).rev() {
            let mut x = 0;
            while x < self.w {
                let i = ((y * self.w + x) * 4) as usize;
                out.push(self.buf[i]);
                out.push(self.buf[i + 1]);
                out.push(self.buf[i + 2]);
                x += 1;
            }
            for _ in 0..pad {
                out.push(0);
            }
        }
        out
    }
}

/// 把 w×h 的 BGRA 缓冲旋转 90°，返回 h×w 的新缓冲（cw=true 顺时针）
pub fn rot90(src: &[u8], w: i32, h: i32, cw: bool) -> Vec<u8> {
    let mut out = vec![0u8; src.len()];
    if w <= 0 || h <= 0 || src.len() < (w * h * 4) as usize {
        return out;
    }
    for y in 0..h {
        for x in 0..w {
            let si = ((y * w + x) * 4) as usize;
            let (dx, dy) = if cw { (h - 1 - y, x) } else { (y, w - 1 - x) };
            let di = ((dy * h + dx) * 4) as usize;
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    out
}
