# VK 双屏控制台 · VK-Screen

用 Rust 手写的 **瓦尔基里（Valkyrie）冷头屏 + 机箱长条屏** 驱动与面板工具。

零第三方 Rust 依赖，单 exe，双击即用，不用 GPU 渲染，长期常驻 CPU 占用约 3%~6%。
支持放图片、放视频（本地文件实时解码）、时钟/仪表/曲线等内置版面，两块屏可以分别控制。

![界面截图](https://aka.doubaocdn.com/s/By8mVVxuEG)

---

## 它解决什么问题

瓦尔基里这类带屏水冷（以及同方案的机箱副屏）用的是 **宏晶微 MS9132 / MSDisplay** 方案，
USB 上是私有协议，Windows 只会认成一个 `VID_345F&PID_9132` 的复合设备，
没有公开的显示接口。厂商自带的 Myth.Cool 只能用它自己的版面，看不了自己的视频，
而且常驻占资源、必须开着。

本项目做的事：**自己渲染画面（BGRA32），再通过厂商 SDK 唯一的推送入口 `PushData` 把帧送上屏**，
从而完全接管两块屏显示什么。

## 架构（为什么 Rust 里还要有个 Node）

```
┌─────────────────────────┐        12 字节头 + BGRA 帧        ┌──────────────────────┐
│  vk-screen-rust.exe     │  ───────────────────────────────▶ │  node.exe (32 位)    │
│  · 场景渲染 (CPU 光栅)  │        stdin 管道                 │  · push.js           │
│  · 图片 / 视频解码      │                                   │  · MSDisplayAddon    │
│  · 原生 Win32 控制面板  │  ◀─────────────────────────────── │    .node (厂商 SDK)  │
│  · 硬件指标采集         │        DEV / READY / push ok      │  · PushData() 上屏   │
└─────────────────────────┘                                   └──────────────────────┘
```

**Rust 负责一切计算和界面，Node 只是一个"驱动壳"。** 原因是绕不开的：

- 屏幕协议是私有的，官方只提供 **32 位 N-API 原生插件** `MSDisplayAddon.node`；
- N-API 插件必须在 Node 运行时里加载，Rust 侧直接 `LoadLibrary` 调它要自己搭一整套
  N-API 宿主环境（v8 初始化、模块解析），成本远大于收益；
- 所以最小代价方案是：Rust 渲染 → 管道丢帧 → 32 位 `node.exe` 跑十几行 `push.js` 调 `PushData`。

`push.js` 只做三件事：`DisplayStart` 初始化两块屏、读 `stdin` 的帧、`PushData` 推上去。
它不参与渲染、不参与解码、不占 CPU（实测整机多一个 30MB 左右的 node 进程）。

帧协议：每帧 `[u32 idx][u32 w][u32 h]` + `w*h*4` 字节 BGRA32 像素。

## 目录

| 路径 | 说明 |
|---|---|
| `src/main.rs` | 主循环：解码取帧 → 渲染场景 → 推屏，帧率节拍控制 |
| `src/window.rs` | 原生 Win32 控制面板（全自绘 + GDI+ 文字，无 cmd 黑框、无闪烁） |
| `src/canvas.rs` | 极简软件光栅：矩形/圆/线/弧/点阵字/旋转 |
| `src/scene.rs` | 场景 DSL（JSON）：图元与变量占位符，内置版面预设 |
| `src/assets.rs` | 图片加载、ffmpeg 视频解码线程、GDI+ 文字绘制 |
| `src/push.rs` | Node 桥进程管理与管道协议、优雅停机 |
| `src/config.rs` | 配置读写 |
| `src/gui.rs` | 本地 HTTP 控制台（`127.0.0.1:8787`，附加入口） |
| `push.js` | Node 侧驱动壳，调用厂商 `MSDisplayAddon.node` |
| `app.ico` | 应用图标（PNG→ICO，见下方说明；未入库） |

## 编译

需要 Rust（stable）与 MSVC 工具链：

```powershell
cargo build --release
```

产物 `target\release\vk-screen-rust.exe` 复制到项目根目录即可运行。
`push.js`（需要放在 exe 同目录）。

## 使用

1. 双击 `vk-screen-rust.exe`（或桌面快捷方式）；
2. 左侧选版面、换素材（任意目录的图片 / 视频，不复制、不转码，直接读）；
3. 两块屏各自有「铺满裁切 / 自适应」开关，互不影响；
4. **点 X 只是把窗口收进托盘，推流继续**；再点桌面图标或托盘图标叫回来；
5. 真要退出点右上角「退出」。

附带的 HTTP 控制台（可选）：`http://127.0.0.1:8787`
`/status` 运行状态、`/config` 配置、`/preview/cold.bmp` 预览、`POST /restart` 重连、`POST /quit` 优雅退出、`GET /show` 唤出窗口。

## 场景 DSL

画面用 JSON 描述，支持变量占位符，可以直接改 `config.json`：

```json
{"w":960,"h":360,"bg":"black","items":[
  {"type":"video","x":0,"y":0,"w":960,"h":360,"path":"D:/media/a.mp4","fit":"cover"},
  {"type":"text","x":40,"y":20,"text":"{time}  CPU {cpu}%  {gpu_temp}","color":"white","px":28,"bold":true}
]}
```

图元：`clock / text / time / date / bar / ring / graph / rect / line / image / video`
变量：`{cpu} {ram} {gpu_util} {gpu_temp} {cpu_temp} {gpu_clock} {gpu_power} {mem_used} {mem_total} {disk_free} {disk_pct} {hh} {mm} {ss} {time} {date} {dow}`
`fit`：`cover`（铺满裁切）/ `contain`（整幅自适应）

## 踩过的坑（给后来人）

1. **不能强杀推流进程。** 帧正在写 USB 时 `TerminateProcess`，会让 xHCI 主控卡死在未完成传输上，
   表现为整机冻屏、只能断电（本机实测出现过多次 `Kernel-Power 41`）。一律改用「关管道 → 等它自己退出」。
2. **不要软复位这块屏。** 对复合设备的接口做 `Disable/Enable PnP`，或裸 libusb 写端点，
   会把设备写成「未知 USB 设备（设备描述符无效）」，连冷头一起掉线；唯一可靠的恢复是**彻底断电**。
3. **USB 带宽是真瓶颈。** 两个屏按 60fps 推满约 140MB/s，长时间跑容易把主机控制器拖死；
   默认给 30fps（约 70MB/s），和官方量级一致。
4. **别让同一块屏被重复推送。** 厂商 SDK 会重复上报设备，若按"每上报一次就当一块新屏"处理，
   同一帧会被推两遍，带宽直接翻倍——必须按屏号去重。
5. 视频解码要用「独立线程 + 只取最新帧」的解码方式，否则渲染一慢视频就跟着变慢（速度失真）。

## 第三方与版权

- `MSDisplayAddon.node`（厂商 32 位 N-API 插件）**不在本仓库内**，版权归 瓦尔基里 / Myth.Cool 所有。
  需要在安装了官方软件后自行从安装目录取得，或直接复用官方安装目录。
- `node.exe`（32 位 Node 运行时）同样不在仓库内，请自行下载 32 位 Node 后放到 `node\` 目录。
- 本仓库代码仅用于驱动自己购买的硬件，请勿用于商业分发。

## 仓库内没有的东西

以下文件按版权或体积原因不入库，运行前需自备：

- `MSDisplayAddon.node` —— 厂商 32 位 N-API 插件，从官方 Myth.Cool 安装目录取；
- `node\node.exe` —— 32 位 Node 运行时（实测 v22.24.0）；
- `app.ico` —— 应用图标，任意 256×256 ICO 放到 exe 同目录即可，不提供也能跑；
- `media\` 目录下的示例图片 / 视频。

## 状态

个人自用工具，未做多机型适配（实测机型：瓦尔基里 冷头 480×480 + 机箱屏 960×360，
`VID_345F&PID_9132`）。别的屏幕需要改 `push.js` 里的 `CONFIGS`（VIC 时序参数）。

## License

MIT（仅限本仓库自有代码）
