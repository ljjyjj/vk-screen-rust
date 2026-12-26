// 原生 Win32 控制台：自绘 UI（Canvas 光栅 + GDI+ 文字），双缓冲、无闪烁、零依赖
//
// 设计稿（GPT 出的那张）：左侧导航栅 + 双屏预览卡 + 场景设置 / 显示选项 + 底部状态栅。
// 这里全部用 Canvas 手绘 + 命中矩形实现，不嵌入任何浏览器控件：
//   · 双击 exe 直接出原生窗口，没有 cmd 黑框
//   · 整屏一次 StretchDIBits，双缓冲，不闪
//   · 命中矩形和绘制用同一套 s() 缩放，DPI 改了也不会点歪
//
// 本文件原本 2265 行、79KB，单次提交无法推上 GitHub，按功能拆成三个片段 include! 进来。
// include! 是"原样内联到本模块作用域"，三段共享同一 mod 的可见性，行为与单文件完全一致、编译产物无差别：
//   window_win32.rs  Win32 绑定 / 结构体 / App 状态 / 绘制原子操作 / 图标
//   window_ui.rs     控件（按钮、开关、单选框、下拉、缩略图）+ 常量 + 顶栅/侧栅/状态栅/主页
//   window_pages.rs  场景页、设置页、关于页 + 绘制主流程 + 交互 + 托盘 + 消息循环
include!("window_win32.rs");
include!("window_ui.rs");
include!("window_pages.rs");
