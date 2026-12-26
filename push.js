// push.js —— 32 位 Node 桥接：接收 Rust 送来的 BGRA 帧，调 MSDisplayAddon.PushData 上屏
const path = require('path');
const fs = require('fs');
const DIR = __dirname;
const LOGP = path.join(DIR, 'push.log');
function log(m) { try { fs.appendFileSync(LOGP, new Date().toISOString() + ' [js] ' + m + '\n'); } catch (e) { } }

let CASE = { boxMs: 150, coldMs: 70, boxW: 360, boxH: 960 };
try { const c = JSON.parse(fs.readFileSync(path.join(DIR, 'casecfg.json'), 'utf8')); Object.assign(CASE, c); log('casecfg ' + JSON.stringify(CASE)); } catch (e) { }
const BOX_MS = CASE.boxMs, COLD_MS = CASE.coldMs;

const CONFIGS = [
  { sn_code: 'MCVKA120480*0480S262402054', vic: 143, polarity: 7, htotal: 600, vtotal: 490, hactive: 480, vactive: 480, pixclk: 1764, vfreq: 6000, hoffset: 100, voffset: 8, hsyncwidth: 50, vsyncwidth: 4 },
  { sn_code: 'MCVKC030360*0960S252108195', vic: 160, polarity: 7, htotal: 544, vtotal: 996, hactive: 360, vactive: 960, pixclk: 3263, vfreq: 6000, hoffset: 102, voffset: 33, hsyncwidth: 40, vsyncwidth: 10 },
];

if (CASE.boxTiming) { Object.assign(CONFIGS[1], CASE.boxTiming); }

let mod;
try { mod = require(path.join(DIR, 'MSDisplayAddon.node')); }
catch (e) { log('addon load fail ' + e.message); process.exit(1); }

let devs = [];
mod.Start((ev) => {
  let d = ev;
  if (typeof ev === 'string') { try { d = JSON.parse(ev); } catch (e) { return; } }
  if (!d || typeof d !== 'object') return;
  if (d.type === 0) { if (!devs.find(x => x.handle === d.handle)) devs.push(d); }
  else if (d.type === 1) { devs = devs.filter(x => x.handle !== d.handle); }
});

try { log('DisplayStart=' + mod.DisplayStart(CONFIGS)); }
catch (e) { log('DisplayStart err ' + e.message); }

setTimeout(async () => {
  let i = 0;
  for (const d of devs) {
    try {
      const r = mod.DisplayReadFlash(d.handle);
      const sn = String(r && r.then ? await r : r).replace(/\0/g, '');
      const isBox = sn.indexOf('0960') >= 0;
      d.w = isBox ? CASE.boxW : 480; d.h = isBox ? CASE.boxH : 480; d.idx = i++; d.isBox = isBox;
      mod.DisplayAddVideoParam(d.handle, d.w, d.h, 60);
      const p = mod.DisplaySetVideoParam(d.handle);
      let pv = '(sync)';
      try { pv = (p && p.then) ? await p : p; } catch (e) { pv = 'EXC ' + e.message; }
      let sp = 'n/a';
      try { sp = mod.DisplaySendPicture(d.w, d.h, d.handle); } catch (e) { sp = 'EXC ' + e.message; }
      process.stdout.write('DEV ' + d.idx + ' ' + d.w + ' ' + d.h + ' ' + (isBox ? 1 : 0) + '\n');
      log('ready idx=' + d.idx + ' h=' + d.handle + ' sn=' + sn + ' setvideo=' + pv + ' sendpic=' + sp + ' wh=' + d.w + 'x' + d.h);
    } catch (e) { log('setup fail ' + d.handle + ' ' + e.message); }
  }
  process.stdout.write('READY\n');
}, 4000);

// 流式收帧：12 字节头 [idx][w][h] + w*h*4 BGRA
let mode = 'hdr';
const hdr = Buffer.alloc(12);
let hdrFill = 0, frameFill = 0, cur = null, pushed = 0, dropped = 0;
const pools = new Map();
function bufFor(n) { let b = pools.get(n); if (!b) { b = Buffer.alloc(n); pools.set(n, b); } return b; }

process.stdin.on('data', (ch) => {
  let o = 0;
  while (o < ch.length) {
    if (mode === 'hdr') {
      const take = Math.min(12 - hdrFill, ch.length - o);
      ch.copy(hdr, hdrFill, o, o + take); hdrFill += take; o += take;
      if (hdrFill === 12) {
        const idx = hdr.readUInt32LE(0), w = hdr.readUInt32LE(4), h = hdr.readUInt32LE(8);
        if (w > 0 && h > 0 && w * h * 4 < 16 * 1024 * 1024) {
          cur = { idx, w, h, need: w * h * 4 };
          cur.buf = bufFor(cur.need);
          frameFill = 0; mode = 'frame';
        }
        hdrFill = 0;
      }
    } else {
      const take = Math.min(cur.need - frameFill, ch.length - o);
      ch.copy(cur.buf, frameFill, o, o + take); frameFill += take; o += take;
      if (frameFill === cur.need) {
        const d = devs.find(x => x.idx === cur.idx);
        const now = Date.now();
        if (d && now - (d.last || 0) >= (d.isBox ? BOX_MS : COLD_MS)) {
          d.last = now;
          try {
            const r = mod.PushData(cur.buf, cur.w, cur.h, d.handle);
            pushed++; d.pushed = (d.pushed || 0) + 1;
            if (d.pushed <= 3) log('push ok idx=' + d.idx + ' ret=' + r + ' len=' + cur.buf.length + ' wh=' + cur.w + 'x' + cur.h + ' h=' + d.handle);
          } catch (e) { dropped++; d.dropped = (d.dropped || 0) + 1; if ((d.dropped || 0) <= 3) log('push err idx=' + d.idx + ' ' + e.message); }
        }
        else if (!d) dropped++;
        mode = 'hdr';
      }
    }
  }
});

process.stdin.on('end', () => { log('stdin closed, pushed=' + pushed + ' dropped=' + dropped); process.exit(0); });
process.on('uncaughtException', (e) => log('uncaught ' + e.message));
setInterval(() => { log('stat pushed=' + pushed + ' dropped=' + dropped + ' devs=' + devs.length + ' | ' + devs.map(d => d.idx + ':' + (d.pushed || 0) + '/' + (d.dropped || 0)).join(' ')); }, 60000);
