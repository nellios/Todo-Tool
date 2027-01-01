# 独立静态审查处理

基线 `b62492632f67e824dbe83c3bbf0251a0b1246be8`。本轮开始时 HEAD 匹配、工作树干净；适用用户协作规则和 rust/ 原型约束，未发现附加规则文件。用户明确授权修复正确性，不新增完整产品功能。前次审查是独立会话同模型降级复核，其他模型服务失败，**不能称为跨模型通过**。

七条意见逐条核对代码后均成立，未机械采用其测试结论（原审查没有运行这些触发步骤）。

| 意见 | 根因核对及修复 | 针对性验证入口 |
| --- | --- | --- |
| P1 光标/局部 API 错误导致无保护退出 | 原 tick 的 GetCursorPos `?` 可以穿过消息循环销毁 App。现在光标失败只重置悬停延迟并跳过本轮；事件处理边界逐事件记录可恢复错误，保留快照/窗口/脏状态，继续处理后续事件。存储错误独立于 ui_error，不被绘制/光标错误或成功保存覆盖。GetMessage 错误同样保留状态并节流重试。 | regression::save_cursor_window_recovery：实际临时 SQLite 排他锁、失败退出拒绝，注入一次光标错误与一次 DPI SetWindowPos 错误，检查 HWND 存活/可见/内存未丢，解锁保存、连接重开；read 进程再核对草稿。 |
| P2 隔离 DB 链接/竞争 | 原代码只检查根重解析点，建表前未校验 DB。新增 isolation::DatabaseGuard：路径限 GUID-N 临时根，祖先目录与 DB 以 OPEN_REPARSE_POINT 打开、拒绝重解析点/多硬链接，最终路径匹配；祖先和 DB 句柄保持至 SQLite close 之后且不共享删除；建表前用系统 SQLite FILE_CONTROL 29 取得实际 HANDLE，比对卷/文件 ID、最终路径和链接数。已有 journal/wal/shm 拒绝。 | 两个 Rust 单元测试验证临时硬链接目标字节不变、句柄持有时 DB/根不可重命名、错误文件 HANDLE 拒绝、正常隔离 SQLite 重开；Verify.ps1 另建独立临时 DB，测试硬链接/文件符号链接/根 junction 的进程拒绝及目标 SHA256 不变。 |
| P2 七项溢出被重写 | 原 Menu::show 用 count==7 猜测菜单种类。MenuKind 现在显式 Tray/Overflow，只有 tray 准备固定标签/owner draw；overflow 保留原生字符串/类型/ID。 | regression::overflow_menus：6/7/8 项，向本线程的原生弹出窗口投递 WM_CHAR，由文档化 WM_MENUCHAR/MNC_EXECUTE 协议选择指定原生项，核对 TrackPopupMenu 的返回值、全部 label/type/id 和对应 HWND 召回。不是实体键盘测试。 |
| P2 丢失 KeyUp 吞下一次 Enter | candidate_enter 原来只由该 HWND KeyUp 释放。现在 WM_KILLFOCUS 清理组字/候选回车状态；lParam previous-key-state 仍阻止同次按键重复。 | regression::lost_ime_keyup：候选 Enter down → 原生 SetFocus 到另一控件 → 在另一控件释放 → 返回，重复消息不提交、新 Enter 立即提交；仅合成消息，不算实体 IME。 |
| P2 托盘设置固定首卡 | Shell 回调原来复用 Event::Menu，覆盖 recent=0。新增 TrayMenu 独立来源；原生输入焦点/卡片鼠标与用户命令更新 Recent，程序 EN_CHANGE 不冒充最近操作。 | regression::recent_tray_settings：第二/第三卡实际原生焦点，再向图标 owner 发 Shell 回调协议消息、原生菜单选择设置、保存名称；验证首卡不变。未声称实际点击托盘图标。 |
| P2 隐藏卡被重排显示 | 原 hide-all 只 SW_HIDE；arrange_tabs 用 SWP_SHOWWINDOW 显示所有 folded。View.hidden 与 folded 分离，hide/close 标记主动隐藏，布局排除，只有单卡 reveal 清理其自身标记。 | regression::hidden_cards：多卡 folded → hide-all → 单卡 recall → 再 fold 重排，其他卡实际 HWND 仍隐藏。 |
| P2 绘制/菜单检查假通过 | 原记录名称未断言成功帧；菜单返回 0 既可能取消也可能失败。现在每次主题/alpha/effects 断言真实状态、成功帧增量与单调错误计数；菜单要求进入/初始化/退出生命周期，自动取消必须由本线程定时器完成，owner-draw 路径要求 draw 次数。 | --smoke GUID render-failure/menu-failure 只接受固定 phase、GUID 临时根；由 smoke 内部注入，预期进程退出 2 且错误日志匹配。没有任意路径/通用生产故障开关，其他入口不能设置注入。 |

## 隔离保证边界

系统 SDK winsqlite3.h 明确 `SQLITE_FCNTL_WIN32_GET_HANDLE=29` 返回底层文件 HANDLE。本轮只增加已有 windows crate 的 Win32_Storage_FileSystem 功能，不增加 crate/锁文件版本。SQLite statement/UTF-16 的原有所有权结构保留。

路径句柄从 DB 打开前保持到 SQLite close 后；每条 SQL 前重新校验实际 SQLite HANDLE，避免仅检查路径字符串。第一轮竞争测试证明仅 FILE_READ_ATTRIBUTES 句柄不足以阻止重命名，已改为 FILE_GENERIC_READ，并用实际 rename 负向检查验证。读取元数据失败/不支持原生句柄查询时 fail closed，不创建 schema。

这不是同一用户恶意并发进程的绝对沙箱：SQLite 使用按路径创建的 journal，第三方仍可能在检查之后新增硬链接或竞争创建 sidecar；没有自研 SQLite VFS、系统 ACL 隔离或阻止同身份进程写文件。已有 sidecar 一律拒绝，正常退出数据库可以重开；异常退出遗留 journal 需要人工检查临时副本。本轮不尝试热恢复其数据。无法保证抵抗管理员/内核、卷挂载变化、恶意同身份并发写入或全部文件系统差异。没有用真实 DB、改系统设置或安装驱动来验证。

最终实际命令、退出码、产物与未测项记录在 HANDOFF.md 的本轮追加章节。原有 P1 门槛、WeType 注入观察、实体输入/像素/UIA/多屏/干净 VM 缺口继续保留。

## 接续验证结论

旧修复的 13 份源码/文档按原始字节和 SHA256 转移至 `kettu/todo-rust-3`，旧目录和未提交差异保留。最新程序性焦点过滤在新构建中通过第二/第三卡回归。最初 GUI 失败实际由驱动选择位置 3（新建卡片）引起；现在按命令 ID 4 查询真实菜单位置，仍经 TrackPopupMenu 分发设置，保留目标抽屉/名称与首卡不变断言，另断言原生焦点和卡片数量不变。

最终 `./checks/Verify.ps1` 退出 0，run-id `722c5c108c024444a3dee0283eacf87e`；fmt/check/严格 clippy/8 项测试/当前 Release、EXE-only 跨进程恢复、真实锁保存失败与两次局部 API 故障恢复、21 次溢出菜单选择、lost-IME-keyup、主动隐藏回归均通过。报告补充实际状态、菜单 label/type/id、窗口和成功帧，而非仅记录名称；保存名称在保存断言之后采集。原 Unicode 存储单元测试也改用 GUID 临时目录。

render/menu 两个负向进程均按预期退出 2、错误证据匹配。临时硬链接与根 junction 均拒绝且目标字节不变；**文件符号链接因缺少权限跳过，未宣称通过**。最终 EXE 为 565,248 字节，SHA256 `EF5FB8E565804BE98B9098AB7E322A7BA6002450398F5A58A4B26EBC76DE977A`，绝对路径、各命令耗时、源码清单和未验收项见 HANDOFF.md。本轮仅就七项修复提供可复审证据，不表示全部 P1 或完整原型移植已验收。

## ab97f82 复审新增 P2：展开失败丢失重试状态

复审确认原七条全部解决、原断言未削弱、17 输入哈希匹配。新增意见核实成立：reveal 过早清除 hidden/folded/overflow，place 失败后 HWND 仍是胶囊，重试跳过恢复；后续重复 fold 还可能将胶囊矩形存入 expanded_rect。

本次最小修正：View::place_frame 保存原窗口样式/矩形，检查样式修改和定位，失败时回滚样式与几何并返回原错；reveal 在定位成功后才提交状态和显示子控件。相邻 fold 也在框架操作成功后提交折叠状态，已 folded/hidden 时不再重写展开矩形。原群组布局不重构，不增加故障入口或依赖。回滚自身为 best-effort，清理错误不会覆盖主错误。

regression::reveal_failure_recovery 使用 GUID 临时库和真实 HWND，覆盖溢出入口正常 Click Event、实际原生溢出菜单→select_overflow、主动隐藏且收起→ShowAll Event 三条路径。逐项断言失败前后 folded/hidden/overflow/expanded_rect、实际矩形/样式和 18 子控件状态完全相等、重复 fold 不污染矩形，再次召回恢复正常 443×580 和主控件可见；另测相邻 fold 故障与重试。write.json 的 regressions.reveal_recovery 保留完整状态证据，仍非实体鼠标验证。

两个新增 Event 故障与原光标/DPI 两个故障使事件错误计数恰为 4；原断言保留，另外两个直接 Err 分别检查原错与完整状态。本轮完整 `./checks/Verify.ps1` 退出 0，run-id `10e81cb4bbe4469b90937604add12bc2`，fmt/check/严格 clippy/8 项测试/Release 及全 smoke 通过。当前 EXE 600,576 字节、SHA256 `735B5D3506C6639CF87C1865AD5D5812800D0795A33BFDABCF41DD0D0540B354`；17 输入哈希、源码/产物关联、实际耗时见 HANDOFF.md 的本轮首节，前节 565,248 字节为历史。实体 P1、符号链接 skip 和 WeType 观察均保留。
