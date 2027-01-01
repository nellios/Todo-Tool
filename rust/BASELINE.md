# C# 稳定版与 Rust 对照验收

核查日期：2027-01-01。本文“已实现”指在 `7cd9786968006986cf0268e19f0dcc7ad710b2f8` 源码中能定位相应行为，不等于重新完成实机验收。Rust 已有独立可运行原型；逐项实现、验证和缺口见 [HANDOFF.md](HANDOFF.md)，下表仍是完整移植的验收基线，不能视作 Rust 全部已实现。

## 稳定版本保留证据

| 项目 | 只读核对结果 |
| --- | --- |
| 当前隔离 worktree | `C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-rust-4442a141`，分支 `kettu/todo-rust`，起点 HEAD 为上述 `7cd9786` |
| 旧稳定 worktree | `C:/Users/nell/Desktop/Code/Todo-Tool-worktrees/kettu-todo-2-040171ee`，HEAD 同为 `7cd9786`，核对时 `git status --short` 为空 |
| 认可视觉来源 | 根 README 记录 `a89edd7` 是用户认可的 Win11 托盘样式，`7cd9786` 是随后单文件打包基线 |
| 稳定 EXE | 旧 worktree 的 `artifacts/single-file/win-x64/Todo.exe`，实际存在，74,349,317 字节，约 70.91 MiB |
| SHA256 | `3C61C43F8F4BBEF086453288EDCA1FDC95C1C030877B75C6FD609C3F1F1D06ED`，本阶段重新计算匹配 |
| 源码/配置核对 | 根目录、checks、Properties 下 23 份相关 `.cs/.xaml/.csproj/.pubxml/.manifest` 及 README/V6；4 份原始文件哈希不同，去除 CR 行尾后 23 份文本全部一致 |

四份行尾差异文件是 `BundleSmoke.cs`、`TrayMenu.cs`、`checks/WpfLoad/TrayMenuCheck.cs`、`Properties/PublishProfiles/SingleFile.pubxml`；`git diff --no-index --ignore-space-at-eol` 无内容差异。没有修改它们。主仓库前序未提交工作不在本阶段写入范围。旧产物未纳入本次 Git，不建立 tag，不启动或替换现用程序。

阅读范围：根 [README](../README.md)、[V6](../V6.md)、下表源码和 checks。未发现仓库内额外的 `AGENTS.md*`、`ROLE.md` 或 Rust 工程；本任务和用户提供的全局 AGENTS.md 为本阶段约束。没有读取真实用户 DB。

## 功能与外观对照清单

后续逐行标记 Rust 验收结果，并附具体测试/人工证据；不能用“编译通过”替代交互验收。尺寸单位为 DIP，除非注明物理像素。

| ID / 范围 | 源码核实的现版行为与 Rust 验收要求 | 依据与验证方法 |
| --- | --- | --- |
| F01 启动/多卡 | Windows 11 起步（build 22000）；空库一张空卡；每登录会话单实例；无任务栏按钮。新卡通过卡内抽屉保存创建，位置偏移且限制在工作区。每卡独立设置/草稿/待办。 | [Desktop.cs:29](../Desktop.cs#L29)、[Desktop.cs:73](../Desktop.cs#L73)、[Desktop.cs:119](../Desktop.cs#L119)、[Models.cs:82](../Models.cs#L82)。用临时空库启动、创建多卡、第二实例、退出重开检查；不读正式库。 |
| F02 卡片视觉 | 默认 354×464，最小 300×280；无系统标题栏，可拖标题和边框缩放；卡面圆角 9、细描边、DWM 背景和降级实色。5 个图标、4 种强调色、系统/浅/深主题。Alpha 40%–98% 仅调卡面背景，文字并非整体变淡。 | [CardWindow.xaml:1](../CardWindow.xaml#L1)、[CardWindow.xaml:558](../CardWindow.xaml#L558)、[CardWindow.xaml.cs:39](../CardWindow.xaml.cs#L39)、[Drawer.cs:62](../Drawer.cs#L62)。浅深色/透明关闭/高对比、缩放及字体截图对照；不可用 DWM 时说明实色回退。 |
| F03 层级 | 图钉和底部模式按钮都切换“悬浮置顶/仅桌面”；卡片和胶囊同层级。“仅桌面”靠 Z 序和最小化恢复，非 Explorer 子窗口嵌入。关卡片窗口是隐藏，不是删除卡片。 | [Native.cs:112](../Native.cs#L112)、[Native.cs:118](../Native.cs#L118)、[Docking.cs:23](../Docking.cs#L23)。验证普通应用覆盖、Win+D、最小化恢复；Explorer 重启另行授权，不为测试停 Shell。 |
| F04 贴边时序 | 左/右/上工作区约 12 DIP 吸附；离开 500 ms 后收起，胶囊悬停 150 ms 或点击展开，滑动约 210 ms，服从系统动画开关。拖离/关自动隐藏解除；拖动、排序、菜单、抽屉、鼠标捕获和有焦点的草稿/组字期间暂缓。 | [DockLayout.cs](../DockLayout.cs)、[Docking.cs:20](../Docking.cs#L20)、[Docking.cs:111](../Docking.cs#L111)、[Docking.cs:212](../Docking.cs#L212)。测试计时器取消/重入、真实悬停、输入期间不误收起；三边均覆盖。 |
| F05 多卡拥挤 | 胶囊按显示器、边、锚点排布；正常长度上限 116、最短 52、厚 30；容量不足用“+数量”滚动菜单，序号区分同名；悬浮与桌面溢出分组。展开为入口留位，释放空间后重新分配；不能丢卡。 | [Desktop.cs:158](../Desktop.cs#L158)、[DockLayout.cs](../DockLayout.cs)、[EdgeTab.cs:143](../EdgeTab.cs#L143)。移植 1/2/30/80 张、容量临界、混合层级与多 DPI 的布局用例，再测真实窗口召回。 |
| F06 胶囊呈现 | 每卡 IconAndProgress/ProgressOnly，旧字段缺失默认前者。图标+进度的关进度仍留图标；仅进度不画胶囊/图标，关进度仍留空轨道和命中区域。轨道常态 6、悬停 8；侧边向上、顶边向右；空列表不填充、全完成绿、未完成逾期红点。溢出入口独立绘制胶囊/数量。 | [Models.cs:123](../Models.cs#L123)、[EdgeTab.cs:83](../EdgeTab.cs#L83)。检查普通/仅进度/关闭进度/溢出/逾期/无任务；像素和命中区分别验收。胶囊磨砂为渐变描边阴影，不是实时采样桌面模糊。 |
| F07 连续输入 | 快速输入固定可见；Enter 忽略空白、自动重复和组字，添加到未完成列表头并保留焦点；铃铛带入当前草稿。原生 IME 组合键 Enter 不能误提交任务。 | [Models.cs:106](../Models.cs#L106)、[CardWindow.xaml.cs:24](../CardWindow.xaml.cs#L24)、[CardWindow.xaml.cs:184](../CardWindow.xaml.cs#L184)、[Drawer.cs:80](../Drawer.cs#L80)。真实微软拼音/用户常用 IME、候选框定位、切换卡片与抽屉、粘贴、连续回车；模拟组合事件不足以验收。 |
| F08 任务操作 | 完成/恢复、星标、点标题编辑、删除、同卡同完成状态拖动排序，拖至列表边缘自动滚动；已完成折叠状态保存。星标本身不自动置顶。 | [Models.cs:114](../Models.cs#L114)、[CardWindow.xaml.cs:90](../CardWindow.xaml.cs#L90)。覆盖长中文换行、任务顺序、跨完成状态拒绝、完成后重开。不存在跨卡拖动要求。 |
| F09 撤销 | 每卡内存栈保存删除项及原索引，撤销恢复位置，完成项恢复时展开已完成；撤销历史仅本进程保留。Ctrl+Z 在非抽屉且快速输入框未获焦点时撤销删除，不能抢走文本编辑撤销。 | [CardWindow.xaml.cs:217](../CardWindow.xaml.cs#L217)、[CardWindow.xaml.cs:232](../CardWindow.xaml.cs#L232)、[Drawer.cs:479](../Drawer.cs#L479)。连续删除/撤销及文本焦点交错，重启不恢复删除历史。 |
| F10 抽屉 | 新卡/设置/任务编辑/提醒均在卡内底部抽屉；保存校验非空名称，取消/遮罩/Esc 退出，恢复主区可用性；取消新任务保留快速草稿，保存新任务才清草稿；预览只出现在抽屉。 | [Drawer.cs:101](../Drawer.cs#L101)、[Drawer.cs:123](../Drawer.cs#L123)、[Drawer.cs:417](../Drawer.cs#L417)、[Drawer.cs:429](../Drawer.cs#L429)。验证 Tab/Shift+Tab、焦点返回、取消不写设置、不显示真实通知。 |
| F11 可选日期 | 日期初始空、无“清除”按钮/设截止开关；手输/选择日期才设截止。提交读取尚未失焦文本；清空保存取消 Due/Minutes。无日期时改时间/提醒不自动补日期；取消后重新打开恢复已存值。无日期时无须验证时间；有日期才检查时间格式/本地 DST 缺失时刻。 | [Drawer.cs:80](../Drawer.cs#L80)、[Drawer.cs:367](../Drawer.cs#L367)、[Models.cs:49](../Models.cs#L49)。覆盖清空未失焦保存、非法日期、选择后取消、空日期配非法时间、跨午夜。 |
| F12 时间滚轴 | 时间显示 HH:mm，解析也接受 H:mm；默认严格进到下一个 5 分钟（整点也前进，能跨日），现有分钟原样恢复。只手输/聚焦不展开；仅时钟按钮切换 176×112、64 宽双列、10 内边距、30 行高，小时 00–23/分钟 00–59。点击外部关；Esc 先关并回时钟按钮，再 Esc 关抽屉。点击/滚轮/拖动/键盘同步，松手约 150 ms 吸附，靠工作区选位，不画细滚动条。 | [Models.cs:19](../Models.cs#L19)、[Drawer.cs:200](../Drawer.cs#L200)、[CardWindow.xaml:671](../CardWindow.xaml#L671)。测 00/59、单分钟、切列、DPI 舍入、屏幕边缘、Esc 与按钮重入。不能拿内容滚动条代替此滚轴。 |
| F13 内容滚动/滑块 | ListScroll 与 FormScroll 溢出才出现右侧滚动条；可见宽 4，悬停 6，命中/占位 12，滑块最短 24；保留滚轮、拖动、键盘、轨道翻页，无溢出释放宽度。Alpha 滑块细轨、强调进度、圆 Thumb/焦点环，24×30 命中、整数吸附、实时百分比；设置保存后生效，取消不变。 | [CardWindow.xaml:39](../CardWindow.xaml#L39)、[CardWindow.xaml:724](../CardWindow.xaml#L724)、[Drawer.cs:429](../Drawer.cs#L429)。不要套全局滚动条；实测拖动、键盘和范围边界。 |
| F14 托盘 | 双击显示全部；右键顺序“显示全部、隐藏全部、分隔、新建卡片、卡片设置、分隔、退出”；设置针对最近活动卡，无最近时首卡。隐藏仍处理提醒；退出保存失败不退出。现为 WinForms 局部 renderer 仿 Win11，非系统现代菜单：浅深色、圆角/细边/悬停、中文按实际行高中置，禁用/键盘/外点/Esc 关闭和无障碍；高对比回系统 renderer。 | [Desktop.cs:56](../Desktop.cs#L56)、[Desktop.cs:140](../Desktop.cs#L140)、[Desktop.cs:236](../Desktop.cs#L236)、[TrayMenu.cs:15](../TrayMenu.cs#L15)、[TrayMenu.cs:148](../TrayMenu.cs#L148)。后续先 fake actions 测命令唯一分发、菜单像素/焦点；真实托盘测试另获授权。 |
| F15 提醒 | 关闭/到期/提前 5/15/30/60 分钟；每秒扫描，未完成且未 Sent 才发送，多个约 7 秒间隔。重新启动补发错过计划；只改标题不重置 Sent，改 Due/Minutes 才重置。Windows 决定实际展示；应用退出期间不常驻执行。 | [Models.cs:49](../Models.cs#L49)、[Models.cs:58](../Models.cs#L58)、[Desktop.cs:216](../Desktop.cs#L216)。注入时钟/通知 fake 测时刻、重开、去重、隐藏；真实通知另行确认。 |
| F16 持久化/错误 | 系统 winsqlite3，state 单表 id=1 保存整份 cards JSON；单 SQL 原子替换。任务变更立即存，草稿静默 350 ms 后存，移动和设置也存；保存失败托盘提示并每约 5 秒重试。卡位置为物理像素，大小为 DIP。 | [Store.cs:14](../Store.cs#L14)、[Store.cs:39](../Store.cs#L39)、[Desktop.cs:191](../Desktop.cs#L191)、[Docking.cs:111](../Docking.cs#L111)。用临时库检查重开、Unicode 路径、写失败、重试、退出失败；不得打开真实库。 |
| F17 显示器/DPI/Shell | per-monitor-v2 清单；按显示器工作区/缩放放置和限界，监听显示/设置/TaskbarCreated 变化，监测最小化并恢复层级。物理跨屏、拔屏、Win+D、Explorer 恢复是否完全符合预期仍需实机。 | [app.manifest](../app.manifest)、[Native.cs:86](../Native.cs#L86)、[Native.cs:136](../Native.cs#L136)。Rust 显式处理 WM_DPICHANGED/建议矩形；100/125/150/200% 布局加实体多屏验收。 |
| F18 登录启动 | 默认不主动设置；设置页读取 HKCU Run，只有已有卡设置中用户显式切换并保存才修改；新卡不显示该开关。Rust 必须使用独立 Run 值名，不能覆盖 C# 项。 | [Native.cs:38](../Native.cs#L38)、[Drawer.cs:62](../Drawer.cs#L62)、[Drawer.cs:429](../Drawer.cs#L429)。开发只用 fake 适配器验证，真实设置写入另行授权。 |

## 模型与兼容事实

`state(id INTEGER PRIMARY KEY, cards TEXT NOT NULL)` 无显式 schema version；`id=1` 的 JSON 是 `List<Card>`，属性名为 C# 默认 PascalCase。枚举默认按数字序列化：`Edge=None/Left/Right/Top` 为 0/1/2/3，`EdgeStyle=IconAndProgress/ProgressOnly` 为 0/1。

Card 字段为 `Name/Draft/Icon/Tone/Theme/Alpha/Pinned/AutoHide/ShowProgress/EdgeStyle/Expanded/Left/Top/Width/Height/Edge/Anchor/Items`；Entry 为 `Name/Done/Star/Due/Minutes/Sent`。字段缺失时要复现 C# 默认值，尤其 `Pinned=true`、`AutoHide=true`、`ShowProgress=true`、`Alpha=75`，不能用 Rust 自动零值代替。`Expanded` 默认 false；`Left/Top` 可 null。

`Due` 为本地墙上日期时间语义，不含可依赖的时区身份。现有编辑会拒绝本地 DST 缺失时刻，未定义重复时刻的显式消歧交互。兼容导入要保留原意，不擅自改成 UTC 或引入新提醒规则。`Sent` 表示提交给 Windows 后记录，不是用户确已看到的回执；发送与保存不构成原子事务，崩溃/写失败可能补发。

## 已有验证的证据等级

- 根 README 记载此前 DockCheck 576 组布局与 22 项功能、WpfLoad 749 项、单 EXE 临时库 write/read smoke 均通过。检查源码实际在 [checks/Program.cs](../checks/Program.cs)、[checks/WpfLoad/Program.cs](../checks/WpfLoad/Program.cs)、[checks/WpfLoad/TrayMenuCheck.cs](../checks/WpfLoad/TrayMenuCheck.cs)、[checks/WpfLoad/VisualPolishCheck.cs](../checks/WpfLoad/VisualPolishCheck.cs) 和 [BundleSmoke.cs](../BundleSmoke.cs)；本阶段未重跑，数字是既有文档报告。
- 模拟布局、属性/模板检查、程序事件、真实窗口栅格化、DPI 消息模拟和物理输入是不同证据。此前菜单 120 DPI 实体屏、144/192 DPI 消息/像素检查不能当成多实体屏切换。
- 单文件 smoke 通过独立 GUID 临时目录和 mutex，关闭托盘与提醒，运行真实 WPF 生命周期；host trace/模块证据支持自包含。并未在卸载 .NET 的全新系统上验收。
- 真实中文组字、鼠标拖动/悬停、真实托盘隐藏区域与外点焦点恢复、不同 DPI 实体显示器热插拔、系统通知/登录启动仍为待人工验收项。Rust 不能继承 C# 的“已通过”标记。

## 文档目标与当前能力的区别

V6 的“仅桌面应通过 Win+D/Explorer 恢复”、系统提醒展示、实体 DPI/透明回退是目标，源码有相应机制但不是完备实测结论。现版没有卡片删除功能、跨卡任务拖动、星标自动排序、跨设备同步、后台计划任务、可持久化撤销、系统原生现代托盘菜单或胶囊实时桌面模糊。本次重写不把这些新增为既有承诺，也不删减上表已有能力。
