# VK 双屏控制台 · VK-Screen

用 Rust 手写的 **瓦尔基里（Valkyrie）冷头屏 + 机箱长条屏** 驱动与面板工具。

零第三方 Rust 依赖，单 exe，双击即用，不用 GPU 渲染，长期常驻 CPU 占用约 3%~13%、内存约 60MB。
支持放图片、放视频（本地文件实时解码）、时钟/仪表/曲线等内置版面，两块屏可以分别控制。

![主页](https://aka.doubaocdn.com/s/CGZsb2l75x)
![场景](https://aka.doubaocdn.com/s/8CdF4Vbw26)
![设置](https://aka.doubaocdn.com/s/vkmyUQjAsD)
![关于](https://aka.doubaocdn.com/s/ucFUoFHMra)

> 界面是纯 Win32 自绘（GDI/GDI+ 直接画到内存画布再 `StretchDIBits`），没有 WebView、没有 GPU 合成，
> 所以既没有 cmd 黑框，也不会每帧重建位图导致闪烁；窗口 X 只收进托盘，推流不中断。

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

**Rust 负责一切计算和界面，Node 只是一个“驱动壳”。** 原因是绕不开的：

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
| `src/window.rs` | 原生 Win32 控制面板入口（四页自绘界面、托盘、崩溃探针）。文件较大，按功能拆成三段用 `include!` 内联，同一模块作用域、行为无差别：`window_win32.rs`（Win32 绑定/结构体/绘制原子操作）、`window_ui.rs`（控件与主页）、`window_pages.rs`（其余三页 + 主流程 + 消息循环） |
| `src/canvas.rs` | 极简软件光栅：矩形/圆/线/弧/点阵字/旋转 |
| `src/scene.rs` | 场景 DSL（JSON）：图元与变量占位符，内置版面预设 |
| `src/assets.rs` | 图片加载、ffmpeg 视频解码线程、GDI+ 文字绘制（复用同一张临时位图） |
| `src/push.rs` | Node 桥进程管理与管道协议、优雅停机、退出码记录 |
| `src/config.rs` | 配置读写（`autoStart` 等字段） |
| `src/gui.rs` | 本地 HTTP 控制台（`127.0.0.1:8787`，附加入口） |
| `push.js` | Node 侧驱动壳，调用厂商 `MSDisplayAddon.node` |
| `app.rc` | Windows 资源脚本：exe 内嵌图标 + 中文版本信息（GBK 存盘，见下方「构建」） |
| `.cargo/config.toml` | 把 `res/app.res` 作为 `link-arg` 链进 exe |
| `tools/make_ico.ps1` | 由 `docs/icon-source.png` 生成多尺寸 `app.ico`（16~256） |
| `tools/build.ps1` | 一键构建：生成 ico → `rc.exe` 编资源 → `cargo build --release`，`-Deploy` 可热替换运行中的实例 |
| `tools/ui_test.ps1` | 无鼠标点按钮 + `PrintWindow` 截图的自检脚本（验证点击落点是否和绘制一致） |

## 界面（四页）

- **主页**：两块屏的实时预览卡（分辨率 / 连接状态 / 帧率）、场景设置（缩略图 + 版面下拉 + 选择素材）、显示选项（主题、帧率上限、自动启动、开机自启、温度显示）、底部状态栅（运行状态、运行时长、渲染帧率、CPU、内存、重启 / 最小化 / 退出）。
- **场景**：两屏各自的大预览 + 4 个内置版面 chip + 铺满裁切/自适应显示 + 机箱屏顺/逆时针旋转 + 选择图片/视频。
- **设置**：5 套主题配色、15/30/60 fps、三个开关（自动启动/开机自启/温度显示）、维护按钮（重启推流、打开目录、打开日志、恢复默认、打开网页控制台）。
- **关于**：版本、架构、识别到的设备、运行统计、仓库地址、文件位置。

所有控件共用同一套逻辑坐标 + 缩放函数（`s()`），**绘制矩形与命中矩形是同一个值**，所以缩放 100%/200% 下点击都不会“看着在这、点的那”。

## 构建

需要 Rust（stable）+ MSVC 工具链；要内嵌图标和版本信息还需要 Windows SDK 的 `rc.exe`：

```powershell
.\tools\build.ps1            # 只构建
.\tools\build.ps1 -Deploy    # 构建 + 优雅停机并热替换运行中的实例
```

等价的手工流程：

```powershell
rc /nologo /c 936 /fo res\app.res app.rc   # app.rc 是 GBK 存盘，里面是中文版本信息
cargo build --release
```

产物 `target\release\vk-screen-rust.exe` 复制到项目根目录即可运行（`push.js` 需放同目录）。

> `app.rc` 必须以 **GBK(cp936)** 保存并用 `/c 936` 编译：如果用 UTF-8 存盘，`rc.exe` 编译不报错，
> 但中文版本信息会整块丢失，`FileVersionInfo` 读出来是空的。`res\app.res` 变过之后 `cargo` 不会自动重新链接，
> `tools\build.ps1` 会 touch 一下 `src\main.rs` 逼它重链。

## 使用

1. 双击 `vk-screen-rust.exe`（或桌面快捷方式），**不弹 cmd 黑框**（PE 子系统 = GUI）；
2. 左侧导航切页；「场景」页换素材（任意目录的图片 / 视频，不复制、不转码，直接读）；
3. 两块屏各自有「铺满裁切 / 自适应」开关，互不影响；机箱屏装反了就在同页切顺/逆时针；
4. **点 X 只是把窗口收进托盘，推流继续**；点托盘图标或桌面图标叫回来；
5. 真要退出点右下角「退出」。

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
4. **别让同一块屏被重复推送。** 厂商 SDK 会重复上报设备，若按“每上报一次就当一块新屏”处理，
   同一帧会被推两遍，带宽直接翻倍——必须按屏号去重。
5. 视频解码要用「独立线程 + 只取最新帧」的解码方式，否则渲染一慢视频就跟着变慢（速度失真）。
6. **GDI+ 文字别每行新建位图。** 以前每条文字都 `GdipCreateBitmapFromScan0` 一张整屏图，
   一屏 80 行字就是 80 次 3MB 对象，又慢又抖；现在同一块画布缓冲复用一个 bitmap+graphics。

## 第三方与版权

- `MSDisplayAddon.node`（厂商 32 位 N-API 插件）**不在本仓库内**，版权归 瓦尔基里 / Myth.Cool 所有。
  需要在安装了官方软件后自行从安装目录取得，或直接复用官方安装目录。
- `node.exe`（32 位 Node 运行时）同样不在仓库内，请自行下载 32 位 Node 后放到 `node\` 目录。
- 本仓库代码仅用于驱动自己购买的硬件，请勿用于商业分发。

## 仓库内没有的东西

以下文件按版权或体积原因不入库，运行前需自备：

- `MSDisplayAddon.node` —— 厂商 32 位 N-API 插件，从官方 Myth.Cool 安装目录取；
- `node\node.exe` —— 32 位 Node 运行时（实测 v22.24.0）；
- `app.ico` —— 应用图标，用 `tools\make_ico.ps1 -src <正方形PNG> -out app.ico` 自己生成即可（不入库，缺了也能跑，只是没图标）；
- `media\` 目录下的示例图片 / 视频。

## 崩溃探针（排障用）

程序把关键事件写进 exe 同目录的 `push.log`，崩了先看这里：

| 标记 | 含义 |
|---|---|
| `[EXIT] path=N pid=…` | 走了哪条主动退出路径（1 单实例失败、2 端口被占、3 quit 标志、4 窗口线程结束、5 兜底返回） |
| `[PANIC]` | Rust panic（含位置与信息） |
| `[FATAL] code=… rva=… info0=… info1=…` | 未处理异常（`SetUnhandledExceptionFilter`），`rva` 可配合 `/MAP` 生成的 `.map` 翻回函数名 |
| `[WND]` | 窗口事件：点退出、`WM_CLOSE`、`WM_DESTROY`、每次点击的落点与命中项 |
| `[beat] frames=… devs=… pid=…` | 每分钟心跳，用来判断是“卡住”还是“进程没了” |
| `bridge retired: graceful=… code=…` / `bridge killed (force)` | Node 桥的退出方式与退出码 |

## 已知未解

- 偶发 `0xC0000005`（每次栈不同，多数落在渲染/绘制路径），怀疑与自己这层的 GDI+ 用法或 USB/xHCI 子系统在高带宽下的僵死有关，仍在用上面的探针收缩范围；
- 极少数情况下进程“无声消失”（无 panic、无 dump、无 Windows 错误记录），需要靠 `[EXIT]`/`bridge exited: code=` 区分是自退出还是被外部结束。

## 状态

个人自用工具，未做多机型适配（实测机型：瓦尔基里 冷头 480×480 + 机箱屏 960×360，
`VID_345F&PID_9132`）。别的屏幕需要改 `push.js` 里的 `CONFIGS`（VIC 时序参数）。

## License

MIT（仅限本仓库自有代码）
