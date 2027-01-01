# Rust UI 复用、环境与路线取舍

核查日期：2027-01-01（Asia/Shanghai）。下文保留前一轮只读调研的证据和当时的建议语态，不能当成当前实施状态。用户随后已批准原生原型和最小依赖；最终锁定版本、公告修正与许可证见 [DEPENDENCIES.md](DEPENDENCIES.md)，构建/运行结果见 [HANDOFF.md](HANDOFF.md)。未安装/升级工具链或改变系统配置。

## 复用顺序与结论

1. **仓库优先**：已读根 README/V6、Models/Store/Desktop、卡片/抽屉/托盘/贴边/Win32 层及 checks。仓库没有 Rust 组件可直接接入，但数据快照协议、贴边算法、提醒状态、视觉参数及测试用例都可迁移规格；C# 二进制和 WPF 控件不能直接成为纯 Rust UI。
2. **标准库和系统 API 优先**：Rust std 足以做集合、文件路径、计时、基本进程工作；不包含桌面 UI、SQLite、通用 JSON 或本地日历控件。现版已使用的 Win32/DWM/Shell/系统 SQLite 可继续复用。文本输入优先 EDIT/RichEdit，避免从零实现组字、选择和文本撤销。
3. **GitHub 比较**：核查 `microsoft/windows-rs`、`slint-ui/slint`、`emilk/egui` 三条可行 Rust Windows 路线，均有近期公开提交和可检查的许可/实现。未拉取并执行任何候选。

推荐先验证 windows-rs + Win32。Slint 可减少布局/控件工作，但有许可展示义务和窗口集成风险；egui 能较快做界面，但输入法问题、字体/渲染依赖与细致 Windows 风格适配使它不占优。没有采用 Tauri/WebView：现阶段 Windows 单 EXE、独立运行环境和视觉目标无需引入 Web 栈；不能用系统 WebView2 的安装体积不计入包体来证明“零运行环境成本”。

## 本机只读环境检测

| 检测项 | 本次结果 | 能得出的结论 / 限制 |
| --- | --- | --- |
| `Get-Command rustc,cargo,rustup,cl,link,rc,vswhere` | rustc/cargo/rustup 位于 `C:/Users/nell/.cargo/bin/`；其余未由当前 PATH 找到 | 普通会话不是 VS 开发命令行；不能据此判断 MSVC 未装 |
| `rustup toolchain list` / `rustup show` | `stable-x86_64-pc-windows-msvc` active/default；已装 target 仅 `x86_64-pc-windows-msvc` | 未安装额外 target、未修改默认工具链 |
| `rustc -Vv` | `rustc 1.98.1 (48a229cea 2026-09-01)`，host x86_64-pc-windows-msvc，LLVM 22.1.8 | 检测的是现有工具链，未试编译 |
| `cargo -V` / `rustup -V` | cargo 1.98.1（797e8a9bc，2026-08-05）；rustup 1.29.1（d95a37b6a，2026-08-13） | 未执行 update、install、cargo fetch |
| `vswhere.exe -products '*' -format json` | VS Build Tools 18.9.12120.119，路径 `C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools`；另列 VS 2022 Community 17.14.36811.4 | 安装清单不等于两个版本都有 C++ 工具；2022 下未找到 VC/Tools/MSVC |
| MSVC 文件检查 | BuildTools 的 `VC/Tools/MSVC/14.51.36231/bin/Hostx64/x64/cl.exe`、`link.exe`、`lib/x64/libcmt.lib` 存在；link 文件版本 14.51.36256.0 | 存在 x64 编译/链接器及静态 CRT 库；未执行链接，所以不宣称构建成功 |
| Windows SDK 文件检查 | `C:/Program Files (x86)/Windows Kits/10/` 的 10.0.26100.0，含 `bin/.../x64/rc.exe`、`Lib/.../um/x64/user32.lib`、`winsqlite3.lib`、`Lib/.../ucrt/x64/libucrt.lib` | 资源编译/Win32/系统 SQLite 导入库及静态 UCRT 文件存在；rc 文件版本 10.0.26100.8249 |
| SQLite 系统文件 | `C:/Windows/System32/winsqlite3.dll` 存在，FileVersion 3.53.4 | 仅检查 DLL 元数据；未打开任何 DB，也未证明目标机 SQLite 版本相同 |

只读检测的实际方法为 PowerShell `Get-Command`、`Get-Item`、`Get-ChildItem`、FileVersionInfo，以及上述版本/清单命令；没有执行 `cargo build/test`。当前工具链版本高于三个候选分支 manifest 声明的 MSRV，实际锁定发布版和链接验证留给批准后的原型。

工具宿主曾出现进程启动拒绝/管道访问错误；重试直接命令和按已知安装路径检查后取得以上结果。一轮将 `vswhere`/`git ls-files` 输出赋值的命令失败，其后输出的“0 个哈希差异”无效，未作为证据；后改用 PowerShell 枚举实际 23 个文件，确认归一化后无文本差异。网络首次在受限环境发生 SSL 错误，正式审批后 GitHub API 三仓均返回 403 rate limit，改用公开 HTML 和 raw 只读访问。

## 候选维护与许可证证据

这里的“最新可见”指本次公开提交页首条记录，非持续监控结论。branch 上的 manifest 不等于已发布 crate；准确版本和供应链审查在批准后锁定，不能把主分支当作无风险依赖。

| 候选 | 最近可见提交 / 源码版本线索 | 许可与分发义务 |
| --- | --- | --- |
| windows-rs 的 `windows` + Win32 | [提交页](https://github.com/microsoft/windows-rs/commits/master/) 首条 `80c379dbfe2d2e7a276775d9bbc2c930a29c7b78`，2026-12-31T21:49:15-06:00（北京时间 2027-01-01），windows-ui 示例相关；[crate manifest](https://github.com/microsoft/windows-rs/blob/master/crates/libs/windows/Cargo.toml) 为 0.101.0，MSRV 1.85 | `MIT OR Apache-2.0`。已读 [MIT](https://github.com/microsoft/windows-rs/blob/master/license-mit)：选 MIT 时随软件保留 copyright 和许可文本；最终对传递依赖逐项保留通知。系统 DLL 不复制到分发包。 |
| Slint + winit 后端 | [提交页](https://github.com/slint-ui/slint/commits/master/) 首条 `4da8b0df007b3f5da74de1d355d59e4edf4a3c31`，2026-12-31T21:28:03Z，compiler Expression 体积优化；[workspace manifest](https://github.com/slint-ui/slint/blob/master/Cargo.toml) 为 1.20.0，MSRV 1.96 | [LICENSE.md](https://github.com/slint-ui/slint/blob/master/LICENSE.md) 区分框架、MIT 文档/示例与第三方资产。框架可选 GPL-3.0-only、Royalty-free 2.0 或商业许可；不能简称 MIT。[Royalty-free 原文](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md) 允许桌面商业/闭源，但需应用中可从顶层菜单访问的 AboutSlint（无 About 则启动画面），或公开页面显著徽标；不含嵌入式、独立再分发框架或对外暴露框架 API。选择 GPL 则承担对应源码/许可分发义务，商业方案价格未核实。 |
| egui + eframe/winit | [提交页](https://github.com/emilk/egui/commits/main/) 首条 `74e4dac7ac472446af76e8e6ec85581bb777fdfb`，2026-12-17T17:27:27+01:00，wasm32 benchmark CI；[workspace manifest](https://github.com/emilk/egui/blob/main/Cargo.toml) 为 0.38.1，MSRV 1.95 | [README](https://github.com/emilk/egui/blob/main/README.md) / manifest 为 `MIT OR Apache-2.0`；已读 [MIT](https://github.com/emilk/egui/blob/main/LICENSE-MIT)。选 MIT 保留通知和许可；字体、GPU/窗口/AccessKit 等传递许可另外审核。 |

## Windows 行为适配比较

以下区分“有接口或实现证据”与“满足 Todo 要求”；本阶段没有构建三者做横向运行测试。

| 维度 | windows-rs / Win32 / D2D | Slint / winit | egui / eframe / winit |
| --- | --- | --- | --- |
| 中文输入/焦点 | 复用系统 EDIT/RichEdit，中文字体回退、选择/撤销/IME 由系统控件承担。DirectWrite 负责静态文本，不承担文本编辑。自绘区域/子 HWND/透明合成的焦点、候选框与剪贴板需原型证明。 | winit 后端源码处理 Ime::Preedit/Commit；标准 TextInput/LineEdit、焦点与系统字体能力可复用。开放问题 #10861 报告组字时失焦丢末字；不能据“支持 IME”视为通过。 | egui-winit 有 IME enabled/preedit/commit 和 cursor rect，eframe 可加载字体。#9308 报告 Windows 连续缩放打断组字，#2317 为 Win11 输入法切换报告，#8720 为中文支持请求；具体本机/版本影响未复现。 |
| 辅助功能/键盘 | 原生输入/菜单有系统机制，自绘卡片、任务按钮、进度、滑块需自己提供 UIA provider/名称角色状态动作与导航；这是最大工作项之一。 | 默认 accessibility，经 winit/AccessKit；自绘组件树仍需 accessible 标注、焦点与 Narrator 验证。 | 默认 accesskit；仍需控件语义和多窗口焦点验证，不能假定即时 UI 自动符合屏幕阅读器要求。 |
| 透明/圆角/背景 | HWND + DWM 可直控，D2D/DirectWrite 可复刻。单纯 WS_EX_LAYERED、DWM 系统背景、原生子控件不能假设任意组合；优先普通 DWM 顶层卡片，独立胶囊可分层，禁用效果用实色。 | 后端有 with_transparent，Slint 可画圆角；Windows 背景材质、原生菜单与原生 handle 集成另做。Skia、femtovg、software 各有不同渲染/分发成本。 | viewport 有 transparent、decorations，原生窗口背景需应用透明清屏配合。GPU 合成、DWM 和圆角/点击穿透边界仍需 Win32 glue。 |
| 多窗口/DPI/层级 | 自建 HWND、per-monitor-v2、WM_DPICHANGED、显示器工作区、SetWindowPos；需自行管理窗口与资源寿命。复用现有数学算法，不能指望绑定库替自己布局。 | 多 Window、逻辑/物理坐标由框架/winit 支持；混合层级、贴边暂停/动画/溢出算法仍是应用代码，原生 handle 访问和事件循环兼容需验证。 | native viewport 支持多窗口、window_level、taskbar 等；贴边/溢出/Shell 恢复依然需 Win32 适配和状态管理。 |
| 托盘与菜单 | Shell_NotifyIcon + Win32 菜单/owner draw 可复用系统行为；Win11 仿样式、中文整行居中、无障碍/高对比需要额外实现和验证。 | 不是框架卡片控件的内置完整托盘方案；需 windows-rs 或另一个托盘依赖，与 winit 事件循环对接。批准前不自行加 tray-icon/muda。 | 同样需 Shell 或额外托盘库；不能把 egui 窗内菜单当成通知区域菜单。 |
| 复刻现版成本 | 卡面/抽屉/滚轴/滑块精细样式可控，但布局、事件、日期日历、UIA 成本最高。原生日期控件可能与认可外观不符，原型后决定日历实现。 | 声明式布局/动画/控件最省工作，重做现版主题和滚轴；标准 Fluent 风格不是自动像素一致。许可展示对现版 UI 或下载页面有影响。 | 自绘定制灵活；即时布局、交互状态、中文字体、圆角精度与现版差异较大。适合快速原型，精细 Windows 产品风格需大量适配。 |
| 体积/运行环境 | 无托管/网页引擎，系统字体与 API 不打包；最有希望控制体积。静态 CRT 必须设置并检查最终导入。windows 绑定本身不是另一套运行时。 | 可 AOT 原生 Rust；显式选 winit + 单 renderer，避免无意拉 Qt 或多 renderer。依赖集更大，软件渲染也不等于固定小体积。 | eframe 默认含 wgpu、accesskit、clipboard、system_fonts、default_fonts、links 及跨平台功能；应选单渲染后端和 Windows 需要项。GPU/字体/着色器可能主导包体，驱动回退需测。 |
| 可替换性/运行成本 | std 业务状态 + port 接口易保留；HWND/自绘层替换成本高，但 Windows-only 目标下无需跨平台抽象。事件驱动，空闲不必每帧重绘。 | 保持模型/存储独立可换，Slint UI 描述和 callback 粘合需重写；渲染循环和 GPU/软件成本需量测。 | 保持模型独立可换，egui UI 函数仍需重写；按需 request repaint，不把 60Hz 常驻作为默认。 |

实现证据：[Slint winitwindowadapter.rs](https://github.com/slint-ui/slint/blob/master/internal/backends/winit/winitwindowadapter.rs)、[Slint Rust features](https://github.com/slint-ui/slint/blob/master/api/rs/slint/Cargo.toml)、[egui-winit](https://github.com/emilk/egui/blob/main/crates/egui-winit/src/lib.rs)、[egui viewport](https://github.com/emilk/egui/blob/main/crates/egui/src/viewport.rs)、[eframe features](https://github.com/emilk/egui/blob/main/crates/eframe/Cargo.toml)。这些是核查当日分支源码，不是对全部场景已通过的保证。

## 公开问题、安全与供应链边界

- Slint [#10861](https://github.com/slint-ui/slint/issues/10861) 在检索 `is:issue is:open windows ime` 时仍列为 open，标题为组字中失焦丢最后字符；另有 [#15824](https://github.com/slint-ui/slint/issues/15824) dead key + Space 报告。问题状态/标题已核对，是否影响选定版本、是否需要特定系统条件尚未复现。
- egui 同检索下 [#9308](https://github.com/emilk/egui/issues/9308)、[#2317](https://github.com/emilk/egui/issues/2317)、[#8720](https://github.com/emilk/egui/issues/8720) 均 open。原型要覆盖输入法切换、组字期间缩放和失焦，不能以 issue 年代久就认定修好或认定所有版本必坏。
- [windows-rs 公告页](https://github.com/microsoft/windows-rs/security/advisories) 与 [egui 公告页](https://github.com/emilk/egui/security/advisories) 当日显示无已发布公告。这只说明该仓库公告页，**不代表没有漏洞、RustSec 无记录或传递依赖安全**。windows-rs 是绑定，unsafe 使用和资源生命周期仍由应用承担。
- [Slint 公告页](https://github.com/slint-ui/slint/security/advisories) 有已发布公告，已读 [GHSA-xrrr-hmp5-g7h7](https://github.com/slint-ui/slint/security/advisories/GHSA-xrrr-hmp5-g7h7)（影响 >=1.18.0,<1.19.0，修复 1.19.0）和 [GHSA-p64q-493c-6mmq](https://github.com/slint-ui/slint/security/advisories/GHSA-p64q-493c-6mmq)、[GHSA-2jqx-548f-7fj8](https://github.com/slint-ui/slint/security/advisories/GHSA-2jqx-548f-7fj8)（影响 >=1.17.0,<1.18.0，修复 1.18.0）。涉及 remote preview/viewer/LSP 的授权或文件访问边界，不能直接等同于静态编译的 Todo 运行时漏洞，也不能忽略开发工具暴露面。此列表不是完整审计。
- 当前无 Cargo.lock，未运行 cargo audit/deny，也未核完 RustSec 全库、所有传递依赖和资产来源。批准后先锁发布版本及 Windows features，列 `cargo tree --target x86_64-pc-windows-msvc`，审核许可证/已知公告和构建脚本，再执行初次构建；不得将“Rust 内存安全”当成所有 FFI、解析器和系统 DLL 无风险的证明。不会为审计自行安装新工具。

## 推荐依赖与单 EXE 条件

拟批准的生产关键依赖仅 `windows`、`serde`、`serde_json` 及最小传递依赖。`windows` 按需开启 Win32 窗口/控件、DWM、D2D/DirectWrite、Shell、DPI、输入、UIA、注册表等模块；目前主分支 manifest 还列 windows-core/collections/future/numerics/reference/time，不能承诺只有一个 crate。`windows-sys` 更低层但 COM 图形接口手工成本更高，不作为本轮首选。

[serde manifest](https://github.com/serde-rs/serde/blob/master/serde/Cargo.toml) 与 [serde_json manifest](https://github.com/serde-rs/json/blob/master/Cargo.toml) 均 `MIT OR Apache-2.0`、MSRV 1.71。derive 是构建期过程宏；serde_json 当日直接依赖含 serde_core、itoa、memchr、zmij，精确依赖树尚待 lockfile 核实。选 MIT 时将许可与 copyright 内嵌到 EXE 可访问的许可文本/资源，保持只有 EXE 也能附带通知，不能为了单文件省略义务。

SQLite 推荐沿用系统 `winsqlite3.dll`，使用已存在 SDK `winsqlite3.lib` 作为导入库，按现版少量调用自行做 RAII/结果码/UTF-16 FFI 封装；不是自研 SQL 引擎。尝试核查 windows-rs 的 `Win32/System/SqlLite` 路径为 404，未据此假定存在现成 projection。相比 rusqlite 的 bundled SQLite 方案，这能减少静态 SQLite 构建和依赖；代价是版本跟随 Windows、无法单独升级系统引擎，只使用基础 SQL 并核对 DLL 实际来自 System32。将来若要捆绑 SQLite 或换 rusqlite，需重新说明安全维护/体积与关键依赖并确认。

Windows 目标拟 `x86_64-pc-windows-msvc`，项目局部启用 `-C target-feature=+crt-static`，避免默认动态 CRT 引发 VC Redistributable 要求；不改用户全局 RUSTFLAGS。Release 评估 LTO、单 codegen unit、优化大小、移除调试符号；是否 abort panic 要权衡窗口回调异常边界和崩溃诊断，不预先只为缩包关闭错误处理。原生库必须与 CRT 选择兼容，最终用 dumpbin/模块列表核实导入；设置静态 CRT 不是“完全静态的 Windows 程序”。

运行仍依赖 Windows 系统 user32/gdi32/shell32/ole32、DWM/D2D/DirectWrite、需要时的 msftedit、winsqlite3 及系统字体/图形驱动；只携带自身 EXE，不将这些 DLL 复制到包里。不需要 .NET、Rust 工具链、浏览器引擎或额外 VC 运行时是**待原型证实的交付条件**。本机工具存在还不能证明目标机可运行。

合理预期：绕开自带 .NET 与大型渲染/网页引擎、使用系统字体，有理由预期明显小于当前 70.91 MiB；尚无编译产物，不能声称可做到 10 MiB，更不能以空窗示例大小推算完整功能。完整高风险原型先记录真实 EXE 字节数、依赖、内存和空闲 CPU，再决定预算。方案不使用 UPX/自解包壳来掩盖实际体积或改变安全软件行为。

## 已读官方边界

- [Rust linkage / CRT](https://doc.rust-lang.org/reference/linkage.html#static-and-dynamic-c-runtimes)：crt-static 控制 CRT 链接；最终产物仍要检查。
- [Rich Edit controls](https://learn.microsoft.com/en-us/windows/win32/controls/about-rich-edit-controls)：系统 Msftedit.dll / MSFTEDIT_CLASS 及版本能力；本地中文候选框/透明窗口组合尚未验证。
- [Shell 通知区域](https://learn.microsoft.com/en-us/windows/win32/shell/notification-area)：Shell_NotifyIcon、NOTIFYICON_VERSION_4、系统决定可见区域；支持接口不等于获准本阶段实际添加图标。
- [DWM_SYSTEMBACKDROP_TYPE](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type)：最低 Windows 11 build 22621；TRANSIENTWINDOW 当时对应 Desktop Acrylic。现版 Main 允许 22000 启动，背景 API 失败时回退实色。Rust 拟保持这个兼容边界，不静默提高系统下限。
- [DWM blur overview](https://learn.microsoft.com/en-us/windows/win32/dwm/blur-ovw)：Windows 8 起 DwmEnableBlurBehindWindow 不再产生旧式模糊效果，不能用它冒充已得到 Win11 磨砂。
- [WM_DPICHANGED](https://learn.microsoft.com/en-us/windows/win32/hidpi/wm-dpichanged)：处理新 DPI 与建议窗口矩形。Rust 不继承 WPF 自动 DPI 布局，必须显式实现。

Microsoft SQLite Learn 页面在本次抓取中未取得足够正文，未据它新增版本保证；SQLite 方案的当前事实以 Store.cs、本机系统 DLL 和 SDK 导入库为依据。windows-rs README 的大小写路径尝试返回 404，不作为已读证据。所有上述有效来源均于核查日通过正式批准的只读网络访问取得；后续应复核锁定版本，而非永久相信可变 branch。
