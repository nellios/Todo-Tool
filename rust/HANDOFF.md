# Rust 原型交接

2027-01-01，当前分支 `kettu/todo-rust-3`，从 `b62492632f67e824dbe83c3bbf0251a0b1246be8` 接续审查修复；最初原型实现起点为 `bdae780bbd726b1439cfc63e5c7a36e8748e6cbb`。用户已经批准原生路线，批准记录见 DECISIONS.md。

**本轮交付是可运行的 Windows 原生原型及自动化验证单元；P1-A–F 仍有未验收项，不能开始宣称完整替代 C#，不能发布。** 本地提交后等待主聊天安排只读独立审查；不 push、merge 或自动清理 worktree。

## 本轮审查修复与最终证据

新工作树 `C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-3-27b86faa` 起始 HEAD 为上述 b624926，且干净。旧目录 `C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-2-0493f9d1` 仅读；复制了其 10 个已跟踪 rust/ 修改文件和 `git ls-files --others --exclude-standard` 列出的三份本任务文件：REVIEW_FIXES.md、src/isolation.rs、src/regression.rs。没有复制构建产物、忽略文件、数据库或 .git。13 个文件复制前后 SHA256 一致，最终再次核对旧文件哈希全部未变、旧 HEAD 仍为 b624926，旧未提交状态保留。转移清单在忽略的 `artifacts/transfer/manifest.json`，SHA256 `E476703209534D1D023D1DB77BB3B29B86A072E3AB400113FF83C3FA0EE003D2`。

七项修复的根因和隔离边界见 REVIEW_FIXES.md。接续后的首次 GUI smoke 真实失败：recent 已正确保留为第二卡，但未出现设置抽屉。原因是回归驱动硬编码菜单位置 3，实际选中“新建卡片”，设置位于位置 4。现在从真实 COMMANDS 按命令 ID 4 查找位置，仍经原生弹出菜单选择；保留第二/第三卡、首卡不变断言，并增加原生焦点和卡片数量不变断言，没有改成 fake action。

本次还将证据从检查名称扩充为实际数据：write.json 的 regressions 记录原生菜单 label/type/id、返回 ID、生命周期、召回 HWND、显隐状态、最近卡名称和保存故障状态；render_states 记录主题、alpha、材质开关、成功帧与错误计数；write/read 都记录合成快照。名称证据在保存断言之后采集。已有 Unicode/锁/损坏单元测试由 PID 临时目录改为 GUID 临时目录。

### 最终命令与结果

在本目录执行 `./checks/Verify.ps1`，最终退出 **0**，run-id `722c5c108c024444a3dee0283eacf87e`。这是最后一次代码修改后的完整验证。此前 smoke-only `ad7e043cfb4944e4b637d359e5dbef61` 和完整验证 `d0a4498823da4221bc2ba81b720cc079` 也通过，但产物被此次源码更新取代，不作为最终交付。

| 实际命令/阶段 | 退出码 | 秒 | 证据 |
| --- | --- | --- | --- |
| cargo fmt --all -- --check | 0 | 0.48 | 格式通过 |
| cargo check --locked | 0 | 1.31 | 通过 |
| cargo clippy --locked --all-targets -- -D warnings | 0 | 2.42 | 无警告 |
| cargo test --locked | 0 | 6.39 | 8 项通过，测试体 2.59 秒 |
| cargo build --release --target x86_64-pc-windows-msvc --locked | 0 | 18.51 | 当前源码重新编译并链接；依赖复用 |
| EXE-only --smoke GUID write | 0 | 24.28 | PID 56068，20 组程序检查 |
| 同一 EXE --smoke GUID read | 0 | 2.21 | PID 56040，跨进程恢复 |
| --smoke GUID render-failure | 2（预期） | 1.90 | stderr 包含 injected render failure |
| --smoke GUID menu-failure | 2（预期） | 1.97 | stderr 包含菜单生命周期未完成 |
| 临时硬链接 / 根 junction read | 各 2（预期） | 0.14 / 0.06 | 拒绝且目标 SHA256 不变 |
| 大写 GUID 第二实例 / 非法 GUID / 复用 write 根 | 各 2（预期） | 未单独计时 | fail closed |
| dumpbin /dependents 最终复制 EXE | 0 | 未单独计时 | 17 项系统直接导入 |

表中已计时阶段合计约 **59.67 秒**，不含调度、审批、未计时步骤或前序编译；新工作树首次 Release 还从源码编译依赖，cargo 报告约 1 分 20 秒，未借用旧 target。宿主曾出现 CreateProcessAsUserW 拒绝和 Git 命名管道访问拒绝；沙箱内 Verify 在第 14 行启动 Git 前失败，经正式审批后在沙箱外执行成功，未修改工具链、系统配置或输入法。

8 项测试包含既有领域/布局/非法入口/Unicode 与锁测试，以及隔离实际 SQLite HANDLE 重开/硬链接拒绝、目标字节不变、DB 和根目录 rename 被句柄阻止、错误 HANDLE 拒绝。GUI 故障回归先真实 SQLite 排他锁导致 SQLite 5，quit 拒绝；随后光标和 DPI 窗口位置各注入一次错误，实际 HWND 存活且可见、草稿和存储错误保留；解锁保存成功，后续独立 read 进程恢复“保存失败恢复草稿𠮷”。write/read 序列化快照另行核对完全相同。

6/7/8 项溢出菜单共 **21 次**逐项 TrackPopupMenu 选择全部通过，每次核对全部原生 label/type/id 和召回窗口。第二/第三卡的实际焦点、Shell 回调协议消息、原生菜单选择后分别保存“最近卡片 2/3”，首卡仍为“隔离卡片”，30 张卡数量不变。lost-IME-keyup 的实际 SetFocus 序列、重复键拦截与新 Enter 提交通过；主动隐藏后单卡召回和再次布局时其余 29 个 HWND 继续隐藏。以上输入由程序消息驱动，不是实体键盘或真实托盘点击。

写入报告最终两卡 D2D 成功帧为 **57/27**，恢复进程 **2/2**。浅深菜单各 entered/initialized/exited=1、draws=7、cancelled_by_timer=1；七次主题/alpha/材质命令逐次断言状态变化和成功帧增量。write 运行期错误计数恰为两次预期注入、paint_failures=0；read 无运行期错误。负向进程均退出 2 且错误文本匹配，没有把主进程失败改成预期通过。

**文件符号链接未执行：New-Item 返回“此操作需要管理员权限”，verification.json 明确记为 skipped_no_symlink_privilege。** 没有更改开发者模式或权限来制造通过。硬链接与根 junction 的独立临时目标 SHA256 前后均为 `FCE5C08D167519516B64DA08A10B47124BDDCBDE4290A34AC5EE0BC8A1412F5C`。DatabaseGuard 不是对恶意同身份并发进程的绝对沙箱，journal/sidecar 竞争等边界继续适用。

### 当前可复审 EXE 与源码关系

- 构建输出：`C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-3-27b86faa/rust/target/x86_64-pc-windows-msvc/release/TodoRust.exe`。
- 最终 EXE-only 验证副本：`C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-3-27b86faa/rust/artifacts/checks/722c5c108c024444a3dee0283eacf87e/app/TodoRust.exe`。
- 大小 **565,248 字节**；SHA256 `EF5FB8E565804BE98B9098AB7E322A7BA6002450398F5A58A4B26EBC76DE977A`。新构建与副本需保持同哈希；二进制不入 Git。
- 报告目录 `artifacts/checks/722c5c108c024444a3dee0283eacf87e/` 含 commands.json、全部日志、write/read.json、verification.json。后者记录构建时基线 HEAD b624926 和 17 个实际构建/验证输入的 SHA256，构建前后输入清单一致；本地提交包含这些源码及当前交接文档，提交后仍以清单核对源码字节，不把基线 HEAD 冒充修复提交。
- Cargo.lock、依赖版本与静态 CRT 配置未改，只启用现有 windows crate 的文件系统绑定。系统直接导入检查通过；`system_modules_only=false` 继续保留 WeType 的 wetype_tip_core.dll、CrashRpt1500.dll 注入观察。没有禁用输入法，也不把注入模块误称应用动态运行时依赖。

所有本会话原型进程已正常退出。修改仅位于 rust/；C#、旧 EXE、真实用户 DB 和系统设置未动。当前阶段只形成一个本地逻辑提交并登记交付，保留双方工作树，待主聊天针对性只读复审；不 push/merge/rebase/reset/发布。此前审查为同模型独立会话，其他模型服务失败，不称为跨模型通过。

P1-A–F 总体仍为**部分**。真实 IME、像素与透明 EDIT、UIA/Narrator、实体多屏/DPI/托盘点击、干净 Win11 VM 未验收；文件符号链接也保留上述 skip。日期时间、完整仅桌面层级、真实通知/启动项仍不在本修复范围。下文原始原型验证数字和 EXE 是 b624926 基线的历史记录，应以本节的最终源码清单、产物和状态为准。

## 实际实现

独立 Cargo 工程；Win32 多 HWND 与原生 EDIT/LISTBOX/BUTTON；卡片与任务标题抽屉、连续添加、空白/重复 Enter 拦截、合成组字防重、Tab/Esc/焦点返回、原生文本撤销、完成/星标；D2D/DWrite 中文绘制、DWM 圆角/材质、40/75/98 背景 alpha、两主题/实色开关；四种胶囊绘制状态；五命令原生 HMENU、两分隔与局部 owner draw；独立 Shell 图标；三边收起与多卡溢出；350 ms 草稿保存、失败保留状态并约 5 秒重试、保存失败拒绝正常退出。

Win32 回调只向线程本地队列投递拥有的数据，主循环独占 Application；无 GWLP_USERDATA 可变 Rust 状态指针。输入状态借用期间不调用 Win32；回调 catch_unwind 防止 Rust 异常跨 ABI。SQLite statement 借用 connection 并拥有 UTF-16 绑定缓冲，finalize 在缓冲释放前，connection 为线程绑定对象。HWND、菜单、托盘、计时器、字体、D2D target 和 COM apartment 有退出清理路径。

Rust 自身 schema v1（rust_state 表、snapshot JSON）与 C# 独立，不含兼容导入。提醒只实现可控 synthetic seconds/fake 队列的领域验证，尚无本地日期时间 UI、真实提醒调度/通知或登录启动适配器。卡片设置目前仅改名称，主题/alpha 等是原型试验按钮。

## 基线验证结果（历史）

最终执行 `./checks/Verify.ps1`，退出 0；run-id `7fd2b16d887e48928ce9021e9801eafa`。以下为同一次最终验证的实际命令与宿主记录，秒数四舍五入；Release 的 0.23 秒是增量复用，前次完整 Release 编译链接为 49.50 秒，不能称为全量重编耗时。

| 命令/阶段 | 退出码 | 秒 | 结果 |
| --- | --- | --- | --- |
| cargo fmt --all -- --check | 0 | 0.46 | 通过 |
| cargo check --locked | 0 | 0.73 | 通过 |
| cargo clippy --locked --all-targets -- -D warnings | 0 | 1.75 | 无警告 |
| cargo test --locked | 0 | 5.78 | 6 项通过；测试体 2.58 秒 |
| cargo build --release --target x86_64-pc-windows-msvc --locked | 0 | 0.23 | 实际 Release EXE；增量 |
| EXE-only --smoke GUID write | 0 | 7.06 | 实际 GUI、保存、正常退出 |
| 同一复制 EXE --smoke GUID read | 0 | 2.39 | 不同 PID 重启、恢复、正常退出 |
| 同 GUID 大写 --sandbox 第二实例 | 2 | — | 按预期拒绝，独立 mutex |
| 非法 GUID / 复用已有 write 目录 | 各 2 | — | 按预期 fail closed |
| dumpbin /dependents 复制 EXE | 0 | — | 16 项系统导入，无动态 CRT/.NET |
| git diff --check | 0 | — | 通过 |

最终 cargo 与两个主 smoke 进程累计约 18.39 秒，不包含工具调度、审批、前序全量构建或全部探索时间。完整日志、commands.json、write/read.json、dependents.log、verification.json 保留于 `rust/artifacts/checks/7fd2b16d887e48928ce9021e9801eafa/`，二进制、日志和临时库不进 Git。

6 项测试覆盖：输入/缺省与非法版本；fake 提醒提前量、7 秒间隔、失败重试/去重；100 组纯布局组合（4 DPI × 5 span × 5 count，含 30/80 卡）与负坐标吸附；500/150 ms 纯延迟重置；非法入口；Unicode/NUL 长草稿、任务星标/Sent、SQLite 排他锁写失败后重试、关闭重开、坏 JSON 拒绝、目录误作 DB 的打开失败。没有引用 C# 的 749/576 等旧数字。

写入 PID 32892，恢复 PID 41352，均退出 0。写入报告含 15 组程序检查；实际两卡为 120 DPI，D2D EndDraw 成功帧数 29/22，DWM 材质 API 返回成功；浅/深菜单分别触发 7 次实际 draw 回调并由本线程定时 EndMenu 关闭。30 张真实 HWND 验证了溢出隐藏及按命令召回，另有两卡三边真实 SetWindowPos 几何检查。650 ms 实际消息循环确认有草稿焦点时不会收起。最后查询原型进程数为 0。以上不等于实体鼠标、真实 IME 或像素验收。

## 基线 EXE 与系统依赖（历史）

- 构建 EXE：`C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-2-0493f9d1/rust/target/x86_64-pc-windows-msvc/release/TodoRust.exe`。
- EXE-only 验证副本：`C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-2-0493f9d1/rust/artifacts/checks/7fd2b16d887e48928ce9021e9801eafa/app/TodoRust.exe`。该目录起动前只有 EXE，工作目录为空。
- 大小 **481,792 字节**（0.4595 MiB）；SHA256 `172DC7F64C963CD75A1D0362E714C5B22EC11F5C9FD8DB2A4DF0E3583AE3D8FA`。这是当前原型的实测，不是完整产品预算。
- 直接导入：winsqlite3、bcryptprimitives、api-ms-win-core-synch-l1-2-0、oleaut32、kernel32、shell32、user32、gdi32、ole32、d2d1、dwrite、advapi32、dwmapi、imm32、comctl32、ntdll。导入名均可由 Windows 系统解析，无 VCRUNTIME/MSVCP/UCRTBASE/CLR/CoreCLR 直接导入。项目局部 crt-static、LTO、单 codegen unit，未修改全局 RUSTFLAGS。
- 自身模块枚举确认 SQLite 来自 System32，D2D/DWrite、DWM 和图形驱动已加载；Windows 组件传递加载的 ucrtbase/msvcrt/msvcp_win 不能误判成应用动态链接 VC Redist。
- **“全部已加载 DLL 仅来自 Windows”本机没有通过**：原生输入加载了已安装 WeType 的 `wetype_tip_core.dll` 与 `CrashRpt1500.dll`，路径位于 Windows 目录外；还存在 System32 下的 WeType TIP。首次严格模块检查因此失败。没有禁用/卸载输入法或改系统配置来绕过；脚本现在分开报告直接导入断言和 `system_modules_only=false` 的加载观察，并保留外部路径。干净 Win11 VM 仍待测，不能据本机结果发布“无额外运行环境”的完整保证。

现有工具：rustc 1.98.1（48a229cea，LLVM 22.1.8）、cargo 1.98.1（797e8a9bc）、x86_64-pc-windows-msvc；已存在 MSVC 14.51.36231 路径中的 linker/dumpbin 14.51.36256.0、Windows SDK 10.0.26100.0。实跑 OS 10.0.26300，PowerShell 7.7.1。未安装/升级任何工具链。依赖许可证及 OSV 修复见 DEPENDENCIES.md。

## P1 门槛状态

| 门槛 | 有效证据 | 未验收/未实现，整体状态 |
| --- | --- | --- |
| P1-A 输入/焦点 | 两卡原生控件、抽屉、连续/空白/重复 Enter；合成 WM_IME_*；程序 Tab/Esc、焦点、文本 undo | **部分**。未用实体中文输入；候选框位置、组字中真实拖动/缩放、用户输入法仍待测。未访问系统剪贴板，复制粘贴未验收。 |
| P1-B 外观/透明 | 真实 D2D/DWrite、DWM API 成功、两主题/三 alpha/实色路径 EndDraw；已有胶囊/轨道绘制分支 | **部分**。无可用的 Kettu 原生桌面 computer 工具；没有安全桌面截图/像素/真实点击证据，不能声称肉眼通过。9 DIP 外观、透明 EDIT 黑底/裁切、系统偏好回退、仅进度窗口材质仍需实机验证和修正。当前系统 DWM 外轮廓不等于已验证 9 DIP。 |
| P1-C 菜单/托盘 | 独立 NIM_ADD/DELETE 生命周期；五项/两分隔标签顺序、fake 单次分发；浅深实际 native popup 绘制；32 DIP 行、DrawText DT_VCENTER | **部分**。外部轮廓圆角/细边未完整复刻；禁用、高对比真实呈现、菜单键盘/外点、焦点归还、UIA/Narrator、真实 Shell 主/隐藏区域点击、Explorer 恢复均未验收；没有专门 UIA provider。 |
| P1-D 贴边/多屏 | 两卡三边实际收起几何、30 HWND 溢出与按命令召回、编辑实际计时器暂停；100 组布局、负坐标与纯延迟 | **部分**。没有实体鼠标悬停/拖离、实际菜单选回溢出项、混合 DPI/热插拔/Win+D。当前使用同一 HWND 缩成入口，非完整独立 EdgeTab；尚无 210 ms 动画和两种桌面层级、按层级分组溢出及完整保留槽算法。 |
| P1-E 数据/提醒隔离 | 两个独立 GUI 进程、独立临时 DB/mutex、中文/非 BMP/星标/草稿恢复；单元锁失败/损坏拒绝；fake 提醒 Sent/提前量/7 秒/失败 | **部分**。C# 导入 DTO/缺省兼容、真实提醒调度及端到端保存失败/退出保留窗口恢复尚未验收；现用数据从未读取。 |
| P1-F 单 EXE | 实际 Release、内嵌许可、EXE-only 两次启动退出、大小/hash、静态 CRT 配置和直接导入检查 | **部分**。外部 IME 注入如上；没有干净无开发运行时 VM、冷启动/内存/空闲 CPU 基准，且 P1-A–E 未齐，不得作为完成产品或发布保证。 |

## F01–F18 后续矩阵

| 范围 | 当前范围和后续缺口 |
| --- | --- |
| F01/F07/F08/F10/F16 | 多卡/连续输入/完成/星标/标题抽屉/独立保存已有原型证据；任务删除、排序、完成折叠、新卡保存抽屉、完整取消路径和错误恢复需继续。 |
| F02/F04/F05/F06/F14/F17 | 有原型绘制/三边/溢出/菜单；视觉一致性、真实鼠标、UIA、多屏及完整行为均未验收。 |
| F03/F09 | 真正悬浮置顶与仅桌面模式、删除撤销未实现；原生 EDIT 文本 undo 已验，与删除撤销分开。 |
| F11/F12 | 可选日期、手输 HH:mm、仅时钟按钮展开的 176×112 DIP 滚轴、外部/Esc/抽屉关闭收起等均未实现；未加入清除按钮或截止开关替代。 |
| F13 | 内容滚动仍为系统 LISTBOX；4/6 DIP、12 DIP 命中与美化不透明度 Slider 未实现；原型三档 alpha 按钮不能算替代。 |
| F15/F18 | 只有 fake 领域验证；本地日期/实际提醒扫描及独立登录启动适配器未实现，不发送真实通知、不写启动项。 |

## 失败与修正记录

- 初次 `cargo generate-lockfile; cargo fetch --locked` 宿主退出 1：离线缓存缺 ryu。通过正式审批对单条命令设 net.offline=false 后成功；未改全局配置。
- 初次 `cargo check --locked` 宿主退出 1：mutex 字面量转义和 windows feature 缺失；改 raw string，并显式加 Security/Foundation_Numerics 等绑定功能。后续菜单结构类型/flags 编译错误修正后 check/clippy 通过。
- OSV 首次查询命令宿主退出 1（PowerShell 管道语法）；修正后查询发现 serde_json 1.0.145 三公告，在实际原型运行前改锁 1.0.158，重审 zmij、许可及公告，最终 19 个目标包返回空 advisories。
- 首次 `./checks/Verify.ps1 -SmokeOnly` 退出 1：write 进程已成功且退出，但严格模块来源遇到 WeType 注入。未把它改写成系统 DLL 通过；最终报告仍保留 false，VM 验证待办。
- 补充文本撤销检查后的第一次全套脚本退出 1，内部 cargo check=101：缺 EM_* 所在 Controls 导入。补齐后完整重跑通过；最终报告见上。
- 若干工具宿主 CreateProcessAsUserW access denied/ResourceUnavailable 重试后成功；没有安装/升级工具或借其他工具绕过审批。

## 保留边界与独立审查重点

对基线执行 `git diff --name-only bdae780... -- ':!rust'` 无输出；仅 rust/ 为本轮改动。旧稳定 worktree 的 EXE 再算仍为 74,349,317 字节、SHA256 `3C61C43F8F4BBEF086453288EDCA1FDC95C1C030877B75C6FD609C3F1F1D06ED`。没有构建、修改或替换 C#，没有读取真实 DB，没有迁移、真实通知、启动项修改、停 Todo、重启 Explorer、系统配置变更或外部交付动作。

独立审查建议先看 `src/input.rs` 的 WM_IME 时序与 return 抑制；`platform.rs` 的回调异常边界/事件队列、signed 坐标与 DPI；`store.rs` 的 UTF-16/statement 缓冲所有权、finalize/close 错误；`app.rs` 的同步回调重入、销毁顺序、隐藏/菜单/保存失败状态；`render.rs` 的 DWM/alpha/子 HWND 组合和仅进度背景；`menu.rs` 的 owner draw 文本语义、资源释放及 UIA。部分低层窗口/样式 API 仍是 best-effort，完整错误恢复和辅助功能是后续风险。
