# VK 双屏控制台（vk-screen-rust）

瓦尔基里（VALKYRIE）带屏水冷 + 机箱屏的本地驱动小工具：**Rust 渲染 + 32 位 Node 桥调厂商 `MSDisplayAddon`**，双击 exe 就是原生窗口，没有 cmd 黑框、不走浏览器、不占 GPU。

- 屏 A：水冷头屏 480×480（SN `MCVKA120480*0480S262402054`）
- 屏 B：机箱长条屏，物理竖装 360×960（SN `MCVKC030360*0960S252108195`）
- 设备族：`VID_345F&PID_9132`（宏晶微 MS9132 / MSDisplay）

> 不是开源通用驱动，而是针对上述两块屏写的专用工具；换屏/换固件不一定能用。

## 它解决什么问题

官方软件占 GPU、后台一堆进程；开源方案不支持 MS9132 这套私有协议。这个工具的做法是：

1. Rust 自己画帧（纯 CPU 光栅化，BGRA32）
2. 通过管道把帧交给一个 32 位 node 子进程
3. 子进程调厂商 `MSDisplayAddon.node` 的 `PushData` 上屏

实测在 30 FPS 下 CPU 约 5～8%，内存 50～60MB，GPU 基本零占用。

## 截图

| 主页 | 场景 |
| --- | --- |
| ![home](https://aka.doubaocdn.com/s/CGZsb2l75x) | ![scene](https://aka.doubaocdn.com/s/8CdF4Vbw26) |

| 设置 | 关于 |
| --- | --- |
| ![setup](https://aka.doubaocdn.com/s/vkmyUQjAsD) | ![about](https://aka.doubaocdn.com/s/ucFUoFHMra) |

## 直接使用

```
VK-Screen-Rust\
  vk-screen-rust.exe     ← 双击这个
  app.ico                窗口/托盘图标
  push.js                node 桥（必需）
  node\node.exe          32 位 node v22（必需）
  MSDisplayAddon.node    厂商 SDK（必需）
  config.json            配置（自动生成，改完 1.5s 内热加载）
  push.log               日志
  start.vbs              开机自启的包装脚本
```

双击 exe 后：

- **右上角 X = 收起窗口到托盘，推流继续**（这是故意的，避免“关个窗口把屏弄黑”）
- 真正停推流 / 退出进程：「退出」按钮，或托盘右键退出
- 已经有实例在跑时再双击，会把已有窗口叫回来，不会起第二份（内核互斥量 + 8787 探测双重保险）

## 配置项（config.json）

| 键 | 含义 |
| --- | --- |
| `theme` | 主题配色（内置 5 套） |
| `fps` | 帧率上限 15 / 30 / 60 |
| `cold` | 冷头屏内置版面：`analog` / `big` / `gauge` / `media` |
| `panel` | 机箱屏内置版面：`monitor` / `clock` / `graph` / `media` |
| `cold_scene` / `panel_scene` | 自定义场景 JSON（选图片/视频后写入） |
| `cold_fit` / `box_fit` | `cover`（铺满裁切）/ `contain`（自适应显示） |
| `panel_rotate` | 机箱屏旋转：`none` / `cw` / `ccw` |
| `auto_start` | 启动后自动推流 |
| `show_temps` | 屏上显示 CPU / GPU 温度 |
| `gui` | 是否开 8787 网页控制台 |

手改 `config.json` 也行，主线程每 1.5s 比对 mtime 后热加载；程序内部写入走 `save_atomic`（写 `.tmp` → `write_all` → `sync_all` → `rename` 覆盖），断电/被杀不会留下半个 JSON。

## HTTP 接口（可选入口，端口 8787）

| 路径 | 作用 |
| --- | --- |
| `GET /status` | JSON 状态：devices / fps_actual / frames / fails / cpu / ready |
| `GET /config` `POST /config` | 读/改配置 |
| `GET /presets` | 内置版面列表 |
| `GET /preview/cold.bmp` `/preview/box.bmp` | 预览图 |
| `GET /show` | 把窗口拉回前台 |
| `POST /restart` | 重建 node 桥 |
| `POST /quit` | 优雅退出 |

网页控制台只是附加入口，关闭它不影响主程序（`"gui": false`）。

## 为什么不占 GPU

没有 WebView、没有 GPU 纹理、没有 DWM 合成链上的高频刷新：整个 UI 是一块位图，`WM_PAINT` 里一次 `StretchDIBits` 贴上去；屏幕内容也是 CPU 像素运算直接写 BGRA。所以独显/核显都基本不计入占用。

## 工程约束（这部分是踩过坑的）

### 1. 绝不强杀推流子进程

USB 帧正在写的时候强杀 node 桥，xHCI 主控会卡住，可能整机冻屏（本机真实发生过两次，只能断电）。所以停机顺序固定为：

1. 关管道（`stdin = None`）让 node 把当前帧写完自己退
2. 轮询 `try_wait`，最多 2.5s
3. 真不退出才 `kill()`，紧接 `wait()` 收尸

对外只暴露 `retire()`，不直接调 `kill()`。

### 2. 退出必须走“自然返回”

`std::process::exit()` 会跳过所有 Drop（USB 管道、GDI+ 句柄、日志句柄全原地不管）。所以退出链路是：

```
POST /quit 或点「退出」
  → 渲染线程 retire() 桥 + window::request_quit()
  → 窗口线程收到 WM_REQQUIT → PostQuitMessage
  → run() 正常返回 → 主线程 sleep 400ms 等日志落地 → 自然结束
```

每条出口都在 `push.log` 留 `[EXIT] path=N`，无声退出时看最后一行就知道走的哪条。

### 3. 没有 `static mut`

旧版用 `static mut APP: *mut App` + `static mut SCALE: f32`，意味着任何线程都能凭空拿到 `&'static mut App`；而消息会重入（模态文件对话框期间系统照样派发绘制/鼠标消息），两个 `&mut` 一叠就是随机 `0xC0000005`。

现在：

- 窗口实例指针存在窗口自己的 `GWLP_USERDATA`，只在窗口线程取
- 缩放系数用 `AtomicU32` 存 f32 位模式，设一次只读
- 跨线程只需要一个原子的 `HWND`，且只用于 `PostMessageW`

### 4. 预览缓冲用 RAII 借还

`BufSwap` 在 `paint()` 开头把 `UiData` 里的预览缓冲 swap 出来（不拷 2MB），`Drop` 里无条件还回去。中间随便 `return` 也不会把缓冲弄丢。

### 5. 桥接世代号

`Bridge::spawn` 时领一个递增 `gen`，桥的 stdout 线程只接受“当世代”的 `DEV`/`READY` 行；旧桥上晚到的输出直接丢弃，不会污染新桥的 `devs`/`ready`。

### 6. 崩溃探针不做任何分配

`on_fatal` 里不能用 Rust 堆（可能就崩在堆锁里），所以：预开 `CRASH_FD` 句柄 + `static [u8; 768]` 栈缓冲 + 手写 `buf_push`/`buf_hex` + 原生 `WriteFile`。输出 `code` / `rva` / `write_addr`（16 位）/ 前 12 层栈帧 RVA。

构建时带 `/MAP:target/release/vk-screen-rust.map`，事后可以用 RVA 回查函数名。

### 7. 绘制与命中用同一套缩放

布局代码全用 1180×760 逻辑坐标写，`s(v) = round(v * SCALE)`；绘制矩形和命中矩形都是同一函数算出来的，所以 DPI 200% 也不会“点不准”。客户区尺寸用 `AdjustWindowRectEx` 补边框，保证正好等于 `pw×ph`。

### 8. 尺寸自洽校验

绘制前校验 `w*h*4 == buf.len()`，对不上就当“没有画面”而不去按错的宽高读缓冲；`blit_fit` 索引全程 `i64` + `clamp`，不会 i32 溢出。

## 目录结构

```
src/
  main.rs           入口 / 渲染推流线程 / 崩溃探针 / 退出链路
  window.rs         壳：include!(window_win32.rs + window_ui.rs + window_pages.rs)
  window_win32.rs   Win32 绑定、App 结构、Canvas 绘制原语、图标
  window_ui.rs      控件（按钮/开关/单选/下拉/缩略图）与主页
  window_pages.rs   场景/设置/关于 页 + 绘制主流程 + 点击命中 + 托盘 + 窗口过程
  canvas.rs         位图画布、圆角矩形、线、圆、rot90
  assets.rs         GDI+ 文字、图片/视频解码缓存（带 Drop）
  scene.rs          场景 JSON → 像素
  config.rs         配置读写（原子写）
  push.rs           node 桥生命周期、管道协议、世代号
  gui.rs            8787 HTTP 控制台
  json.rs           mini JSON 解析/序列化
  stats.rs          CPU / GPU / 内存采样
  theme.rs          5 套配色
  clock.rs          时间格式化
push.js             32 位 node 桥：读 12 字节头 + BGRA 帧 → PushData
```

## 管道协议

```
[u32 idx][u32 w][u32 h] + BGRA32 像素数据（w*h*4 字节）
```

`PushData(buffer, w, h, handle)` 必须传 BGRA32；`DisplayStart` 的 `sn_code` 填各屏 SN。

## 构建

```powershell
& C:\Users\$env:USERNAME\.cargo\bin\cargo.exe build --release
```

产物 `target/release/vk-screen-rust.exe`。`.cargo/config.toml` 里已配置生成 `.map`。

## 已知限制

- 只验证过 MS9132/MSDisplay 这两个型号的屏
- CPU 温度依赖外部传感器；没接 LibreHardwareMonitor 时显示 `--`
- 机箱屏旋转方向（cw / ccw）依安装方向而定，UI 里可以切换
- 托盘菜单只有双击弹出窗口，没有右键菜单（简化实现）

## 声明

自用工具，与瓦尔基里官方无关；`MSDisplayAddon.node` 属于厂商资产，请自行从官方安装目录获取，本仓库不包含。
