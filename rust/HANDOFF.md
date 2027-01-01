# Rust 原型交接

## C# 样式对齐接续（当前，2027-01-01）

当前工作树为 kettu-todo-rust-c-8d69104b，分支 kettu/todo-rust-c，起点 4f5cc2e0fda87c240c81354a871940a5138b58b5。仅修改 rust/；下方 rust-3/P2 章节是历史，不是本轮产物。稳定 C# 只读来源对应 7cd9786968006986cf0268e19f0dcc7ad710b2f8。批准规格、逐项实现/程序证据/未完成与实体待验项见 STYLE_ALIGNMENT.md；不是完整重写或像素全部一致的交付。

### 当前实现与复审入口

- view.rs 管理独立原生任务控件、底部输入、设置/任务滚动抽屉、年月/十年日历、176×112时间滚轴；controls.rs 保留原生名称/角色/键盘语义并主题绘制；drawing.rs/style.rs/surface.rs 分别负责测量/绘制、色板和卡片/胶囊层次。旧 render.rs 移至 surface.rs，main 的 render 模块路径兼容现有调用。没有新crate；windows现有依赖新增时间API feature，Cargo.lock未变。
- 主界面去掉实验按钮和技术状态；正文15/22、标题18半粗、辅助12，Segoe字体存在性检查与YaHei/MDL2回退，真实DWrite长文/emoji测量。八主题的新建任务控件色板检查防止从staged继承旧颜色。设置/日期数据为serde默认兼容增量，不自动迁移真实快照。
- 原reveal/fold故障原子状态与重试不改；regression.rs 的旧ID范围改为实际全部控件集合，主控件另有显式必需集合断言，未删除/弱化原失败前后状态、展开矩形、重复fold、原生溢出6/7/8、recent第二/第三卡、IME丢KeyUp、SQLite锁拒绝退出/解锁保存/重启恢复断言。
- 新增80项任务与中文emoji长文、八色板、星标完成折叠/删除撤销、日历闰日及年月导航、非法日期/HH:mm、空白取消截止/保留sent、仅时钟开滚轴/外点Esc关、原生slider鼠标消息与键盘、Enter取消、滚底与无溢出、新字段重启恢复。纯几何96/120/192 DPI和本机实际HWND DPI分别记录，不冒充实体三档DPI。

### 2170：根因、排除方向与修复证据

起初write在所有断言及“saved and exiting”后退出2170。前序16b067运行虽脚本退出0，但stderr有被catch的RefCell重入panic，因此作废；controls绘制先从NODES取出Node，离开RefCell借用后绘制/调用可重入API，再放回，脚本继续把panic视为失败。98d411/6f4bd2的2170没有Rust panic日志，不能归因于输入法。

接续先核对1a3bad的真实文件：stderr已走到“HWND and control resources released”“graphic factories and COM released”，但没有verification.json；未发现对应残留进程。它先前被cancelled，故不补写成功结论。重跑SmokeOnly的4a51d32574734e749340d6e256e704aa明确脚本退出0，write/read为0，render/menu故障进程为2。没有停止任何未知或用户旧原型进程。

最小对照诊断保存在忽略的artifacts/GraphicsLifetime.rs与graphics-*.log：只建D2D/DWrite factory时旧/新顺序均0；加入中文emoji布局测量仍均0；加入无输入控件的隐藏STATIC窗口，绘制一帧后销毁target/HWND，再CoUninitialize并将factory留到Rust TLS析构，连续两次退出2170。将同一对照的factory取出释放移到CoUninitialize前，连续两次退出0。日志在异常前均能打印CoUninitialize完成与正常return，故问题在其后TLS工厂释放，而非应用保存、WM_DESTROY回调或RefCell panic。诊断没有EDIT/IME/数据库，不能把2170归因WeType。

进一步对照：保留的本轮6f4bd2 EXE重新read自建GUID库退出2170，重新write新GUID库也2170；应用内在CoUninitialize后、函数返回前显式释放factory的read为0。证据指向渲染后factory留至线程退出阶段的生命周期顺序；没有调试器原生堆栈，不声称定位到Windows内部某条指令。最终使用正确COM所有权顺序：Application/View/子控件Canvas销毁 → NODES数量为0且无析构ControlError → TLS factory在借用外释放 → CoUninitialize → 正常return。错误路径同样由RAII清理，main改用ExitCode正常返回；没有mem::forget/process::exit、泄漏或跳过COM清理。

可重复健康诊断checks/GraphicsLifetime.rs由Cargo example构建，真实绘制后正常和注入Err分别预期退出0/2，二者均必须打印工厂先于COM释放；完整Verify集成此检查。负向退出码不放宽、不吞崩溃。

### 接续验证与已知差距

接续SmokeOnly：4a51d32574734e749340d6e256e704aa，退出0；write=0/71.641秒、read=0/3.973秒，render/menu=2，保留system_modules_only=false及WeType外部模块观察。随后67c42eb63ef44fdeb3c48b66e0be4396完整验证退出0，12单测及全部原/新增断言通过；但其后又补充了抽屉动效、悬停轨道、卡面边框与Enter断言，因此它不是最终产物。

32d4138e93914362bf2d86d64c23e830的fmt/check/clippy/12测试/Release均0，但新增抽屉归位断言失败，write按预期非零2，整脚本1，未登记交付。大量子控件绘制下低优先级WM_TIMER不能保证在指定消息循环检查点先到达；修复在正常pump_once入口也结算已满210ms的抽屉，不依赖低优先级计时器才能结束。保留原260ms循环与“pending=None且offset=0”断言，并增加失败时真实耗时诊断，没有延长容忍时间或弱化退出码。

最终完整验证结果见下一节。STYLE_ALIGNMENT逐项表列明未完成的C#滚轴渐隐/吸附动画、设置下拉外观、排序边缘自动滚动、弹出跨窗口避让、透明叠层差异；独立EdgeTab HWND未改造，托盘HMENU外框由系统保持。系统通知、登录启动、真正仅桌面没有假实现。实体像素/IME/物理鼠标/多屏DPI/UIA/干净VM仍未验收；无computer工具，没有使用其他截图或自动点击绕过。

所有GUI运行仅针对本工作树EXE、EXE-only副本和新GUID合成库；未访问真实待办/剪贴板，未构建或启动C#、未影响用户试用旧原型、未改系统配置/输入法。保留symlink权限skip。观察到的某次system_modules_only=true不撤销前述false观察，也不构成干净VM保证。

### 最终程序验证与产物

在本工作树 `rust/` 执行 `./checks/Verify.ps1`，最终宿主退出 **0**，run-id `a2c0f1adb34c4623b34c21b735a5add4`。

| 命令 | 退出码 | 秒 |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 0 | 0.795 |
| `cargo check --locked` | 0 | 4.290 |
| `cargo clippy --locked --all-targets -- -D warnings` | 0 | 3.367 |
| `cargo test --locked` | 0 | 10.438 |
| `cargo build --release --target x86_64-pc-windows-msvc --locked` | 0 | 29.680 |
| `cargo build --release --example graphics-lifetime --locked` | 0 | 0.443 |

单测 **12/12**（原11项加最小/默认/扩展尺寸DPI几何与滚动边界检查）。EXE-only write PID90624、read PID89424，分别退出0，耗时73.552/2.242秒；原锁库/绘制/菜单/原生溢出/IME/recent/hidden/reveal-fold故障断言均保留并通过。render/menu故障各退出2；重复实例/非法参数/目录复用也均为2。无输入控件的图形生命周期正常/故障检查分别0/2，完整执行工厂释放和COM清理。硬链接/junction拒绝且合成目标不变，symlink因权限skip。

- 构建EXE：`C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-c-8d69104b/rust/target/x86_64-pc-windows-msvc/release/TodoRust.exe`。
- EXE-only验证副本：`C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-c-8d69104b/rust/artifacts/checks/a2c0f1adb34c4623b34c21b735a5add4/app/TodoRust.exe`。
- 大小 **758272字节**；SHA256 `3A9B4CD7652827148597207D5C4681BF1F28703D062DC982E8E8D3E73542707C`。
- `verification.json` SHA256 `FA76FB1228FFDCE2A0465D993D53781CA06AEDCA8F16554572F7EE01E53B8DD9`。报告中的 **24份输入**覆盖Cargo配置/锁文件/许可/验证脚本/诊断和全部Rust源码；构建前后检查相等，最终逐份重算与现工作树相等（mismatch=0）。构建HEAD仍为起点 `4f5cc2e0fda87c240c81354a871940a5138b58b5`，所以必须结合source_manifest关联未提交构建输入，不能仅用HEAD声称源码相同。
- 最后检查本工作树绝对EXE路径匹配的TodoRust进程 **0**；没有强杀或处理用户旧实例。本次报告system_modules_only=true、external_modules为空，仅为本次模块加载观察；4a51d3及历史WeType=false观察继续保留。
- 已计时cargo/主write-read/负向/链接进程累计约 **129.360秒**，不含工具/审批、诊断探索、模块审计及所有墙钟时间。

源码/文档仅rust/；产物、临时DB和完整验证日志均忽略不入Git。提交前git diff --check退出0，无范围外修改、密钥或真实数据。最终本地commit由交付回执及忽略的 `rust/artifacts/delivery-source.json` 绑定上述run-id/输入/EXE；本文件所属提交可用 `git log -1 --format=%H -- rust/HANDOFF.md` 查询，不在同一提交中伪造自引用hash。不push/merge/rebase/reset或自动清理工作树。

## 历史记录（此前rust-3）

2027-01-01，当前分支 `kettu/todo-rust-3`，从 `b62492632f67e824dbe83c3bbf0251a0b1246be8` 接续审查修复；最初原型实现起点为 `bdae780bbd726b1439cfc63e5c7a36e8748e6cbb`。用户已经批准原生路线，批准记录见 DECISIONS.md。

**本轮交付是可运行的 Windows 原生原型及自动化验证单元；P1-A–F 仍有未验收项，不能开始宣称完整替代 C#，不能发布。** 本地提交后等待主聊天安排只读独立审查；不 push、merge 或自动清理 worktree。

## P2 展开失败后的状态恢复

本轮从干净的 `ab97f821f1353da6ce886cd3498e085e553eade6` 继续。只读复审已确认原七条解决、原断言未削弱及原 17 输入哈希匹配；本次仅处理新增的展开错误恢复 P2，没有扩展原型功能或新增入口/依赖。

根因成立：reveal 原先在定位成功前清除 hidden/folded/overflow，失败后胶囊 HWND 与展开状态脱节，后续召回跳过恢复，重复 fold 还能污染 expanded_rect。现在通过 View::place_frame 保存原矩形/样式，检查样式设置与 platform::place；失败则按原样式和矩形刷新框架，始终返回最初定位错误。folded/overflow/hidden 和子控件可见性只在定位成功后提交。相邻 fold 使用同一检查步骤，原生框架操作成功后才保存展开矩形/提交折叠；已经 folded 或主动 hidden 时直接返回，避免重复截取胶囊矩形。fold 的 Result 通过既有事件边界处理，未重构群组布局。回归确认单次 place 故障下回滚成功；底层回滚自身仍为 best-effort，不以清理错误覆盖原错。

### 本轮真实 HWND 回归

既有 GUID 隔离 write 进程执行 `regression::reveal_failure_recovery`，只使用已有局部 WindowPosition 注入：

- `overflow_click`：含 17 个成员的真实溢出入口卡（索引 12），WM_LBUTTONUP → 正常 Click Event；place 失败后完整状态与之前相等，重复 fold 无变化，再次相同消息成功展开。
- `overflow_selection`：实际原生 TrackPopupMenu 选择该入口卡，再调用正常 select_overflow；故障返回原 E_FAIL，overflow 成员/展开矩形及 HWND 状态保留；再次原生菜单选择同 ID，召回成功。
- `hidden_show_all`：首卡收起后主动隐藏，ShowAll Event 的首卡恢复故障；hidden=true/folded=true 与全部原状态保留，重复 fold 无变化；再次 ShowAll 成功。
- 相邻 fold：已成功展开卡注入框架定位故障，原展开状态/矩形/样式/控件均不变；再次 fold 成功且仍保留正常展开矩形。

每条召回记录 before/after_failure/after_retry 的 folded、hidden、overflow、expanded_rect、实际 GetWindowRect、完整窗口样式和 18 个子控件的真实可见性/WS_VISIBLE。三个失败快照与原快照逐字段相等；三次重试均恢复 **443×580 像素**、可调整边框与主控件可见，故障前胶囊为 38×66。非模型状态模拟，也不是实体鼠标验证。

write.json 的 `regressions.reveal_recovery` 保存上述证据。两次新 Event 故障分别增加计数；溢出选择和 fold 的直接 Err 单独核对。原保存故障回归的光标/DPI 两次故障及全部断言保留，因此预期事件边界错误恰从 2 增为 **4**，没有放宽成范围或忽略错误。

### 本轮最终命令与 EXE

在 rust/ 执行 `./checks/Verify.ps1`，退出 **0**；run-id `10e81cb4bbe4469b90937604add12bc2`。这是本轮代码修正后的一次完整运行，未以历史成功替代。沙箱内最初在第 14 行启动 Git 时被命名管道权限拒绝，正式审批后沙箱外重跑成功；另一次只读 diff 宿主创建失败也经审批重试，没有修改脚本断言来绕过。

| 实际命令/阶段 | 退出码 | 秒 |
| --- | --- | --- |
| cargo fmt --all -- --check | 0 | 0.83 |
| cargo check --locked | 0 | 4.01 |
| cargo clippy --locked --all-targets -- -D warnings | 0 | 3.82 |
| cargo test --locked | 0 | 11.02（8 项通过，测试体 2.62） |
| cargo build --release --target x86_64-pc-windows-msvc --locked | 0 | 18.73（当前源码编译链接，依赖复用） |
| EXE-only --smoke GUID write / read | 各 0 | 26.56 / 2.28 |
| render-failure / menu-failure | 各 2（预期） | 2.02 / 2.14 |
| 临时硬链接 / 根 junction 拒绝且目标不变 | 各 2（预期） | 0.13 / 0.07 |

已计时阶段合计 **71.59 秒**，不含审批/调度及未单独计时的检查。write PID 59488、read PID 56132，两个进程序列化快照完全相同；write 21 组检查，成功 D2D 帧 61/28，read 2/2；浅深菜单各 7 次绘制。既有 21 次溢出逐项选择、IME/隐藏/托盘 recent/存储恢复和所有负向检查继续通过。重复实例/非法参数/复用根各退出 2，dumpbin 退出 0；自有原型进程数最终为 0。

当前构建输出 `C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-3-27b86faa/rust/target/x86_64-pc-windows-msvc/release/TodoRust.exe`；实际验证的 EXE-only 副本 `C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-3-27b86faa/rust/artifacts/checks/10e81cb4bbe4469b90937604add12bc2/app/TodoRust.exe`。两者均为 **600,576 字节**，SHA256 `735B5D3506C6639CF87C1865AD5D5812800D0795A33BFDABCF41DD0D0540B354`，哈希已交叉核对；二进制不入 Git。

本轮 verification.json 记录 build_head=ab97f82（修复前基线）及全部 **17 个构建/验证输入**的 SHA256；构建前后及最终报告核对均匹配。三个变动源码的实际 SHA256 为：

- src/app.rs：`78F7C2A6CF0CC132A613F118734C9B5B22E667DA8AFE27D1D9BB281F3F250E08`。
- src/regression.rs：`C280F887961F3A0106A6F3D35859C8EF4BBF7AD567EAC93FA268BFA67A6FAA41`。
- src/smoke.rs：`F24E98F4B0CD1FFCC185DA3CFC4CB2698CF239857B1944673DF54DED88246C0C`。

报告、commands.json、write/read.json 和日志位于上述 run-id 目录；本地提交以这些源码和当前文档为内容，最终提交关联另记忽略的 delivery-source.json。源码清单哈希是构建时工作树字节，Git 文本换行归一化可能不同。

**仍未验收：**实体 IME、像素/透明 EDIT、UIA、物理多屏/DPI/托盘点击、干净 VM；文件符号链接仍因权限不足明确 skip，未改系统权限。`system_modules_only=false` 和 WeType 外部注入观察继续保留。P1-A–F 整体仍为部分，隔离并发边界不变。仅 rust/ 本地修复、文档和提交，不修改 C#/旧 EXE/真实数据库/系统/通知/启动项，不推送、合并、发布或清理工作树；主聊天仅需针对这一 P2 最终只读核对。下节 ab97f82 的产物与数字作为历史记录保留，以本节为当前交付。

## ab97f82 七项修复验证（历史）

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
