# Todo · Windows 11 桌面待办

中文离线个人待办。使用 C#、WPF、Win32、Windows Forms 托盘和系统 SQLite。需求、验收标准与复用调研见 [V6.md](V6.md)。

## 启动

GitHub Actions 在推送到 `main` 后自动打包，也可以在 [Package Windows EXE](https://github.com/nellios/Todo-Tool/actions/workflows/dotnet-desktop.yml) 页面点击 **Run workflow**。登录 GitHub，打开成功的运行记录，在 **Artifacts** 下载 `Todo.exe`。这个 Windows 11 x64 单文件版本自带 .NET 桌面运行时，可直接双击运行。

在 Windows 11 x64 上双击 `bin\V61TrayDefault\Release\Todo.exe`。此隔离目录包含 EXE、DLL、deps.json 和 runtimeconfig.json，必须保留在同一目录。应用依赖 .NET Windows Desktop Runtime 9 或兼容的更高主版本，运行时策略为 LatestMajor。本机构建环境为 SDK 9.0.308，已装桌面运行时 9.0.11 和 10.0.10。

首次启动显示一张空卡片。每个登录会话只运行一个实例。找不到卡片时双击通知区域的蓝色勾选图标，或右键选择“显示全部”。右键菜单还可隐藏全部、新建卡片、打开最近活动卡片的设置和退出。隐藏期间继续处理提醒。登录启动默认关闭，在卡片设置中显式更改并保存后生效，作用于当前用户。

## 使用

- 拖标题移动，拖窗口边框缩放。顶部新窗口图标新建卡片，图钉切换层级，省略号打开设置。底部模式按钮也可切换层级。
- 将卡片拖至显示器工作区左、右或上边，移开后约半秒收起。移入胶囊约 150 毫秒或点击展开。拖离边缘解除吸附。关闭进度后仍可通过胶囊展开。编辑、输入草稿和菜单操作会暂缓收起。
- 同边拥挤时，胶囊沿边至少保留 52 DIP。点击“+数量”可滚动选择放不下的卡片，同名卡片用序号区分。悬浮置顶和仅桌面各用自己的入口。拖离或关闭自动隐藏后，空出的位置会自动分给剩余卡片。
- 每张卡片可独立选择图标加进度或仅进度。仅进度保留触达区域和无填充轨道，关闭进度后仍能展开。吸边设置支持多卡分组菜单。
- 输入文字后按回车连续添加，铃铛带入当前草稿。点击任务文字编辑，拖动文字在同一完成状态内排序。删除后点击“撤销”恢复。撤销历史保留至退出，输入草稿随卡片保存。
- 截止时间使用本地时间。提醒可选到期、提前 5、15、30、60 分钟或关闭。托盘通知由 Windows 控制，退出期间错过的提醒在下次启动时补发。多条到期提醒按约 7 秒间隔发出。预览只显示在抽屉内。
- 截止日期可选，初始留空；选择或输入合法日期后生效，清空日期后保存会取消截止和提醒。不填日期时，修改时间或提醒不会自动补日期。时间默认显示下一个 5 分钟时刻，只手动输入 HH:mm，只有右侧时钟按钮切换双列滚轴，每分钟精准选择。点击外部关闭滚轴；Esc 先收起滚轴，再次 Esc 关闭抽屉。只编辑标题不会新增截止或重置已送达提醒。
- 正常数据文件为 `%LOCALAPPDATA%\Todo-Tool\todo.db`。每次任务变更原子写入 SQLite，草稿停止输入约 350 毫秒后保存。存储失败时托盘提示并重试。提醒提交给 Windows 后记录发送状态，异常中断或写入失败可能导致补发。

## 本地构建

在项目根目录运行以下 PowerShell 命令。项目使用本机 SDK 和框架引用。

~~~powershell
dotnet build Todo.csproj -c Release -p:BaseIntermediateOutputPath=obj/V61TrayDefault/ -p:OutputPath=bin/V61TrayDefault/Release/ -p:RestoreSources=. -p:NuGetAudit=false --nologo
~~~

正式入口在 Desktop.cs。CardWindow.xaml 与 CardWindow.xaml.cs 管理主界面，Drawer.cs 管理抽屉，TrayMenu.cs 只绑定 WinForms ContextMenuStrip 的五个托盘命令，呈现和布局交由框架默认实现。Models.cs 与 Store.cs 负责数据及持久化，Docking.cs、DockLayout.cs、EdgeTab.cs 与 Native.cs 负责桌面层级和贴边。

## 验证与交接

### V6.1 当前结果

Release 输出为 `bin/V61TrayDefault/Release/Todo.exe`，使用新的编译与输出目录，保留此前各版输出和用户进程。本次基于 `7d8a614` 移除托盘自绘，解决强制行高下文字垂直布局不自然的问题。保留该提交的不透明度 Slider，以及 `f90e726` 已认可的右侧垂直滚动条、日期语义和 176 × 112 DIP 时间滚轴，未修改原项目工作区。

隔离分支从 `4aeaff01ca00b4502db37a0c83b5455ede817f58` 开始，先逐文件校验并继承原工作区未提交的 V6.1，单独保存在 `31d82d1`。该继承提交包含原有 11 个修改文件及 `checks/WpfLoad/` 的两份源码；它是既有功能基线，不计作本次日期时间修复。修复涉及 `CardWindow.xaml`、`CardWindow.xaml.cs`、`Drawer.cs`、`checks/WpfLoad/Program.cs`、`checks/WpfLoad/WpfLoad.csproj` 及本文件和 `V6.md`。原目录源码哈希再次核对未变。集成时须保留这份基线，不能把修复单独套在旧 HEAD 上。

DockCheck 实际通过 576 组模拟布局及 22 项功能和持久化检查，包含旧卡样式默认值、溢出入口独立胶囊呈现、普通仅进度仍无胶囊、滚轴分钟精度、手动时间解析、默认舍入与跨午夜、空截止不保存、取消状态、提醒去重和 SQLite 重开。检查断言的是 WPF 绘制状态输入，没有声称渲染过实际 WPF 像素。

STA 冒烟宿主引用实际 Release Todo.dll，以独立 Windows 窗口和临时 SQLite 加载空卡、含完成与未完成任务的卡片、截止提醒抽屉、滚轴、日期日历和设置抽屉。

~~~powershell
dotnet run --project checks/WpfLoad/WpfLoad.csproj -c Release -p:BaseIntermediateOutputPath=obj/V61TrayDefault/ -p:OutputPath=bin/V61TrayDefault/Release/ -p:RestoreSources=. -p:NuGetAudit=false
~~~

日期、时间、提醒字段统一为 36 DIP 行高、14 号字体和单层圆角边框。日期与标题同行，用“可选，留空不设截止”占位说明代替清除按钮和设截止开关。DatePickerTextBox、DatePicker、Calendar、CalendarItem、日期及月份按钮均显式使用本地模板和卡片主题。时间滚轴恢复此前认可的 176 × 112 DIP、两列各 64 DIP、内边距 10 DIP，保留 30 DIP 可点选行高和三行窗口。每列只保留一层选中背景。弹层锚定时间字段，优先向左右展开，空间不足时向上避让。

“缩小滚动条”指待办列表 ListScroll 和设置/抽屉 FormScroll 内容溢出时右侧的垂直滚动条。两处显式应用局部 ScrollViewer 和 ScrollBar 模板，轨道与滑块常态宽 4 DIP、悬停宽 6 DIP，滑块拖动时维持 6 DIP 并使用强调色；透明命中区域及内容占位宽 12 DIP，圆角和颜色沿用卡片主题。覆盖 WPF 默认 MinWidth，避免其将实际宽度撑到约 17 DIP。无溢出时自动隐藏并收回占位，其他控件的滚动条样式不变。

实测通过 166 项 STA WPF 模板、属性和程序触发路由事件检查。原 122 项日期、日历、时间滚轴、可选日期保存/取消及临时 SQLite 检查继续通过，时间弹层按恢复后的尺寸断言。新增 44 项内容滚动检查，使用 80 条合成待办和真实设置表单，在浅深主题下核对两处实际生效的模板、可见轨道/滑块 4 DIP、完整命中区域及内容占位 12 DIP、主题资源、无溢出隐藏、滚轮、PageDown、滑块拖动路由事件、翻页命令及滚到底部。悬停扩大为 6 DIP 只核对模板触发器配置，未模拟物理悬停。125% 缩放下小时与分钟选中项实测中心均为 45.6 DIP，窗口中心为 45.2 DIP；浅深主题下的时间弹层四角边界及保存/预览无遮挡检查继续通过。另生成两主题长列表、长设置、抽屉、日历和滚轴的实际 WPF 渲染图并检查。

不透明度使用局部 WPF Slider 模板：4 DIP 细轨道、强调色进度、16 DIP 圆形滑块和 24 × 30 DIP 透明拖动区域，悬停放大、键盘焦点环可见。百分比占固定 42 DIP 宽、使用等宽数字对齐，随值实时更新；仍在保存设置时应用并持久化卡片不透明度，取消不改原值。

托盘继续只创建一个 NotifyIcon，五个命令顺序为显示全部、隐藏全部、分隔、新建卡片、卡片设置、分隔、退出。TrayMenu 只继承 ContextMenuStrip 并绑定动作；Renderer、字体、行高、内边距、尺寸、颜色、图像边栏、菜单位置和阴影全部使用框架默认值。不再自绘背景和文字、不跟随卡片或 Native.Dark 定制主题、不设置菜单窗口 DWM 圆角。外部点击、Esc、键盘导航、自动关闭和命令分发交由 WinForms；Desktop 接入及实际业务命令不变。

本次 Release 0 警告、0 错误，DockCheck 576 组布局及 22 项功能检查通过；WpfLoad 总计 248 项检查通过。保留滑块浅深主题下最小/中间/最大位置、填充与实际 Thumb 坐标、固定百分比、焦点、程序箭头键/轨道命令/拖动/边界、取消及临时 SQLite 保存检查。滑块另以 96/144/192 DPI 栅格化渲染；这不是实体屏幕 DPI 切换测试。托盘删除仅为自绘外观编写的断言，改与未定制的 ContextMenuStrip 比较默认 Renderer、字体、颜色、边距及实际布局。本机 120 DPI 下真实打开菜单，验证工作区四角边界、完整行宽、五个命令和分隔位置、禁用不分发、Esc、程序下方向键/Enter、每个 fake action 只执行一次及执行后关闭。已实际查看仅截取菜单窗口的正常状态和选中/禁用状态屏幕图，文字完整，排版使用框架默认行布局。命令全部连接隔离 fake action，不执行真实显示、隐藏或退出；设置保存检查跳过启动项读取。

上述宿主只构造 Desktop 并运行 Dispatcher，不调用正式 Main 或 Application.Run，因此不执行托盘初始化或提醒时钟。数据仅写入随机临时 SQLite；菜单宿主只打开独立 fake 菜单，不在通知区域添加图标。模板加载、属性、焦点遍历和程序触发事件不等同于真实鼠标键盘操作。本会话未提供 Kettu `computer_*` 工具，滑块的物理拖动/键盘手感、系统托盘及隐藏图标面板中的真实右键/外部点击关闭/焦点回归、多实体屏幕 DPI 切换仍未实测。之前内容滚动条、时间框、日历的物理交互边界仍待验收。菜单外观现在完全由框架默认实现决定。

在项目根目录运行贴边布局回归。检查程序直接编译布局源码，使用合成卡片和模拟工作区，覆盖左、右、上三边，100%、125%、150%、200% 缩放，稀疏、容量临界值、30 和 80 张卡片。检查最小命中尺寸、边界、间距、分层、逐卡归属和缩减后的恢复。

~~~powershell
dotnet run --project checks/DockCheck.csproj -c Release -p:BaseIntermediateOutputPath=obj/V61TrayDefault/ -p:OutputPath=bin/V61TrayDefault/Release/ -p:RestoreSources=. -p:NuGetAudit=false
~~~

贴边修复验证通过 576 组模拟布局，每组检查四种层级组合。另用临时测试构建在独立 Windows 桌面（工作区 1920 × 1020 像素，125%）创建真实 WPF 窗口，验证左、右、上各 30 和 80 张的窗口边界、菜单滚动与逐卡展开、暂停收起、显隐和重新布局。操作由进程内事件和方法触发。手测时需用鼠标检查悬停、拖离、菜单首尾选择和跨屏缩放。

临时构建在入口副本中替换数据根目录和单实例名，关闭托盘展示并拦截通知。两个进程分别调用 Desktop.Main，验证空库新建任务、草稿、正常退出和重启恢复，首次拦截到一次提醒，重启后零次。正式 EXE 与系统通知仍需交互验收。

早期验证使用独立 WPF 程序加载 Release 的 Todo.dll，传入全新数据库。临时程序和合成数据位于 obj/Check，清理构建目录后需重新准备验证程序。

~~~powershell
dotnet run --project obj/Check/Check.csproj -c Release -p:RestoreSources=. -p:NuGetAudit=false
~~~

最终 56 项检查通过，包括进度和逾期、五档提醒时间与去重、SQLite 关闭重开、连续回车与焦点、模拟 IME 处理键、抽屉取消与 Esc、提醒预览和选项加载、勾选星标、折叠、删除撤销、排序逻辑、独立草稿、多卡、普通窗口与卡片层级、模拟最小化恢复、216 组布局、真实双胶囊避让和隐藏展开。提醒下拉框早期检查先于控件加载，改在展开并聚焦后核对了 6 个选项。另检查了卡片、明暗抽屉和胶囊的 WPF 渲染结果。

仍需在交互桌面验证正常数据目录下首次启动与进程重启、真实中文输入法组字、鼠标实拖及悬停手感、不同 DPI 实体屏幕热插拔、Win+D、Explorer 恢复、系统通知展示和开机启动。层级采用窗口 Z 序与最小化恢复。卡片使用 DWM 背景，系统禁用透明或接口不可用时使用实色。胶囊采用半透明渐变、描边和阴影绘制磨砂外观，未采样或实时模糊桌面内容。
