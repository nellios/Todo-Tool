# Todo · Windows 11 桌面待办

中文离线个人待办。使用 C#、WPF、Win32、Windows Forms 托盘和系统 SQLite。需求、验收标准与复用调研见 [V6.md](V6.md)。

## 启动

GitHub Actions 在推送到 `main` 后自动打包，也可以在 [Package Windows EXE](https://github.com/nellios/Todo-Tool/actions/workflows/dotnet-desktop.yml) 页面点击 **Run workflow**。登录 GitHub，打开成功的运行记录，在 **Artifacts** 下载 `Todo.exe`。这个 Windows 11 x64 单文件版本自带 .NET 桌面运行时，可直接双击运行。

本地单文件交付为 `artifacts\single-file\win-x64\Todo.exe`，适用于 Windows 11 x64。只需这个 EXE，无需旁放 DLL、配置文件或另装 .NET；本次包内为 .NET 9.0.11。已认可的 Win11 风格菜单和其他功能保持不变。此产物只在本地构建，未发布到 GitHub。

首次运行可能将 WPF 等原生运行库解包到 `%TEMP%\.net\Todo\<bundle-id>\`，后续可复用缓存；这不是安装系统运行时。应用数据仍在 `%LOCALAPPDATA%\Todo-Tool\todo.db`，卡片设置与数据库格式不变，数据不会内嵌到 EXE。

开发构建 `bin\V61Win11Tray\Release\Todo.exe` 仍需同目录的 DLL、deps.json、runtimeconfig.json 及已安装的 .NET 桌面运行时；它与上述自包含交付不同。本机 SDK 为 9.0.308，发布未升级 SDK 或目标框架。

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
dotnet build Todo.csproj -c Release -p:BaseIntermediateOutputPath=obj/V61Win11Tray/ -p:OutputPath=bin/V61Win11Tray/Release/ -p:RestoreSources=. -p:NuGetAudit=false --nologo
~~~

正式入口在 Desktop.cs。CardWindow.xaml 与 CardWindow.xaml.cs 管理主界面，Drawer.cs 管理抽屉，TrayMenu.cs 使用 WinForms ContextMenuStrip、局部 renderer 和自动首选尺寸实现 Win11 风格托盘菜单。Models.cs 与 Store.cs 负责数据及持久化，Docking.cs、DockLayout.cs、EdgeTab.cs 与 Native.cs 负责桌面层级和贴边。

## 单文件发布与验证

使用现有 SDK 9.0.308 和官方 runtime packs，在 PowerShell 7 中运行。`Properties/PublishProfiles/SingleFile.pubxml` 固定 win-x64、自包含、single-file、原生库自解包和压缩，关闭 Trim、AOT 与调试符号；沿用现有 CI 发布方式，不引入第三方依赖。缺少构建组件时从官方 NuGet 源还原，不安装系统运行时。

~~~powershell
dotnet publish Todo.csproj -p:PublishProfile=SingleFile -c Release -r win-x64 --self-contained true -p:BaseIntermediateOutputPath=obj/SingleFile/ -p:OutputPath=bin/SingleFile/Release/ -p:RestoreSources=https://api.nuget.org/v3/index.json -p:NuGetAudit=false --nologo
./checks/Verify-SingleFile.ps1
~~~

本次发布对应的既有回归使用同一次编译输出，不引用此前菜单版本的 DLL：

~~~powershell
dotnet run --project checks/WpfLoad/WpfLoad.csproj -c Release -p:TodoOutput=../../bin/SingleFile/Release -p:BaseIntermediateOutputPath=obj/SingleFile/ -p:OutputPath=bin/SingleFile/Release/ -p:RestoreSources=. -p:NuGetAudit=false
dotnet run --project checks/DockCheck.csproj -c Release -p:BaseIntermediateOutputPath=obj/SingleFile/ -p:OutputPath=bin/SingleFile/Release/ -p:RestoreSources=. -p:NuGetAudit=false
git diff --check
~~~

发布目录应只有非空 `Todo.exe`。本次文件为 74,349,317 字节（70.91 MiB）；验证报告 `artifacts/single-file-checks/<run-id>/verification.json` 记录绝对路径、字节数、SHA256 和两次进程证据。二进制、解包缓存和验证产物均不进入 Git。发布参数、源提交及 runtime pack 版本变化会改变文件哈希，应以对应产物报告为准。

验证脚本只将最终 EXE 复制到全新 `app` 目录，以独立空 `work` 目录运行。内部 `--bundle-smoke <GUID-N> write/read` 入口只接受有效 GUID 和固定阶段，拒绝复用已有写入目录，数据固定在 `%TEMP%\Todo-BundleSmoke-<GUID>\smoke.db`。它使用独立互斥体，不进入正常用户数据目录，不显示通知区域图标、不启动提醒时钟，保存失败也不弹真实通知。实际运行 Desktop 的 WPF 启动/保存/退出路径，加载卡片和真实 WinForms 菜单（fake actions），正常退出后再次启动，核对任务、星标和草稿持久化。非法 GUID 返回 2，不会回落到正式启动。普通双击不启用此入口，正式互斥体、托盘和数据路径不变。

最终 EXE 的写入、正常退出、重启读取和非法参数检查已通过；WpfLoad 使用本次发布编译的 DLL 回归 749 项，DockCheck 576 组布局及 22 项功能检查通过，`git diff --check` 通过。首轮检测曾误要求独立 `coreclr.dll`，实际 .NET 9 single-file host 将运行时内置于 EXE；修正后用 host trace 的 Single-File、自包含配置、internal fxr/hostpolicy、空外部 CoreCLR 路径，以及自身进程模块共同核对，WPF 原生库从指定 bundle 解包目录加载。SQLite 使用 Windows 11 自带的 `System32\winsqlite3.dll`，不是需要旁放的依赖。

`DOTNET_ROOT`、`DOTNET_ROOT_X64` 指向新建空目录，关闭 multilevel lookup，仅作辅助隔离；自包含结论依据最终 EXE 的 host trace 和模块证据，不声称已在卸载 .NET 的干净机器测试。未以无参数正式入口操作用户真实数据库或真实通知，物理输入、真实托盘和实体跨屏边界沿用后文说明。

## 验证与交接

### V6.1 当前结果

当前自包含交付为 `artifacts/single-file/win-x64/Todo.exe`，打包基于用户已认可的 `a89edd7`，不改变界面或业务行为。此前菜单开发构建保留在 `bin/V61Win11Tray/Release/Todo.exe`；菜单基于 `21d1b56` 实现，未恢复旧版固定布局。保留 `7d8a614` 的不透明度 Slider，以及 `f90e726` 已认可的右侧垂直滚动条、日期语义和 176 × 112 DIP 时间滚轴，未修改原项目或旧 worktree。

隔离分支从 `4aeaff01ca00b4502db37a0c83b5455ede817f58` 开始，先逐文件校验并继承原工作区未提交的 V6.1，单独保存在 `31d82d1`。该继承提交包含原有 11 个修改文件及 `checks/WpfLoad/` 的两份源码；它是既有功能基线，不计作本次日期时间修复。修复涉及 `CardWindow.xaml`、`CardWindow.xaml.cs`、`Drawer.cs`、`checks/WpfLoad/Program.cs`、`checks/WpfLoad/WpfLoad.csproj` 及本文件和 `V6.md`。原目录源码哈希再次核对未变。集成时须保留这份基线，不能把修复单独套在旧 HEAD 上。

DockCheck 实际通过 576 组模拟布局及 22 项功能和持久化检查，包含旧卡样式默认值、溢出入口独立胶囊呈现、普通仅进度仍无胶囊、滚轴分钟精度、手动时间解析、默认舍入与跨午夜、空截止不保存、取消状态、提醒去重和 SQLite 重开。检查断言的是 WPF 绘制状态输入，没有声称渲染过实际 WPF 像素。

STA 冒烟宿主引用实际 Release Todo.dll，以独立 Windows 窗口和临时 SQLite 加载空卡、含完成与未完成任务的卡片、截止提醒抽屉、滚轴、日期日历和设置抽屉。

~~~powershell
dotnet run --project checks/WpfLoad/WpfLoad.csproj -c Release -p:BaseIntermediateOutputPath=obj/V61Win11Tray/ -p:OutputPath=bin/V61Win11Tray/Release/ -p:RestoreSources=. -p:NuGetAudit=false
~~~

日期、时间、提醒字段统一为 36 DIP 行高、14 号字体和单层圆角边框。日期与标题同行，用“可选，留空不设截止”占位说明代替清除按钮和设截止开关。DatePickerTextBox、DatePicker、Calendar、CalendarItem、日期及月份按钮均显式使用本地模板和卡片主题。时间滚轴恢复此前认可的 176 × 112 DIP、两列各 64 DIP、内边距 10 DIP，保留 30 DIP 可点选行高和三行窗口。每列只保留一层选中背景。弹层锚定时间字段，优先向左右展开，空间不足时向上避让。

“缩小滚动条”指待办列表 ListScroll 和设置/抽屉 FormScroll 内容溢出时右侧的垂直滚动条。两处显式应用局部 ScrollViewer 和 ScrollBar 模板，轨道与滑块常态宽 4 DIP、悬停宽 6 DIP，滑块拖动时维持 6 DIP 并使用强调色；透明命中区域及内容占位宽 12 DIP，圆角和颜色沿用卡片主题。覆盖 WPF 默认 MinWidth，避免其将实际宽度撑到约 17 DIP。无溢出时自动隐藏并收回占位，其他控件的滚动条样式不变。

实测通过 166 项 STA WPF 模板、属性和程序触发路由事件检查。原 122 项日期、日历、时间滚轴、可选日期保存/取消及临时 SQLite 检查继续通过，时间弹层按恢复后的尺寸断言。新增 44 项内容滚动检查，使用 80 条合成待办和真实设置表单，在浅深主题下核对两处实际生效的模板、可见轨道/滑块 4 DIP、完整命中区域及内容占位 12 DIP、主题资源、无溢出隐藏、滚轮、PageDown、滑块拖动路由事件、翻页命令及滚到底部。悬停扩大为 6 DIP 只核对模板触发器配置，未模拟物理悬停。125% 缩放下小时与分钟选中项实测中心均为 45.6 DIP，窗口中心为 45.2 DIP；浅深主题下的时间弹层四角边界及保存/预览无遮挡检查继续通过。另生成两主题长列表、长设置、抽屉、日历和滚轴的实际 WPF 渲染图并检查。

不透明度使用局部 WPF Slider 模板：4 DIP 细轨道、强调色进度、16 DIP 圆形滑块和 24 × 30 DIP 透明拖动区域，悬停放大、键盘焦点环可见。百分比占固定 42 DIP 宽、使用等宽数字对齐，随值实时更新；仍在保存设置时应用并持久化卡片不透明度，取消不改原值。

托盘继续只创建一个 NotifyIcon，五个命令顺序为显示全部、隐藏全部、分隔、新建卡片、卡片设置、分隔、退出。TrayMenu 保留 ContextMenuStrip 的焦点、自动关闭、键盘、无障碍和命令机制；局部 renderer 绘制 Win11 风格的圆角面板、细描边、圆角悬停和浅深配色，打开时读取 Native.Dark 系统应用主题。它仍是 WinForms 渲染，并非 Windows Shell 的原生现代菜单。高对比模式回退系统 renderer、系统颜色和矩形窗口。Desktop 接入及业务动作不变，没有新依赖。

保留系统菜单字体与 AutoSize，命令首选尺寸至少 180 × 32 DIP，面板和命令同时约束宽度，避免选中背景及命中区域只覆盖文字附近。菜单布局引擎会重写 Padding，并按默认文本度量缓存 TextRectangle；旧版 120 DPI 实测行高 42 像素时文字矩形仍为 Y=2、Height=23，原有 VerticalCenter 只在该小矩形内居中。新实现保留框架横向文本测量，将文字矩形的 Y/Height 改为 0/实际行高，再由框架 GDI 绘字；仅禁用态直接调用相同 TextRenderer API，避免框架强制用系统灰色覆盖深色菜单的禁用色。每次打开及 DPI 消息后重排，并校正到当前工作区。

8 DIP 外圆角只裁菜单留白，检查完整命令矩形均在 Region 内；没有裁文字或缩小命中区域。阴影保留框架默认 DropShadowEnabled，受系统与 Region 窗口支持限制，无法保证外侧软阴影或与系统现代菜单相同的轮廓；不另建阴影窗口，不调用菜单 DWM 属性来承诺现代菜单效果。

本次 Release 0 警告、0 错误，DockCheck 576 组布局及 22 项功能检查通过；WpfLoad 总计 749 项检查通过，保留滑块、滚动条、日期时间与临时 SQLite 回归。checks/WpfLoad/TrayMenuCheck.cs 实际打开中文菜单，用浅深两主题、120/144/192 DPI、正常/选中/禁用三状态共 18 组屏幕截图检查文字像素、整行命中宽度、工作区边界及圆角不裁命令矩形；已逐一查看截图。120 DPI 行高 40 像素，五项文字上下留白均为 14/13 像素；144 DPI 行高 48 像素，上下为 16/15、17/16 或 17/15；192 DPI 行高 64 像素，正常态为 22/20 或 23/21。各状态实测上下差 1–3 像素，字体基线和字形墨迹不要求严格对称，像素断言容差为 3 DIP，并检查测量宽度和实际墨迹完整。

本机实体显示器为 120 DPI，144/192 通过公开 DPI 前后消息及当前屏幕字体补偿生成实际菜单布局和 GDI 像素；检查补偿在反复打开、主题和状态间稳定，不能视为实体屏幕切换。高对比使用注入偏好检查回退分支，未改变 Windows 设置。菜单另检查无障碍角色/中文名称、五个命令和分隔位置、禁用不分发、程序 Esc/上下箭头/Enter、每个 fake action 只执行一次及执行后关闭。命令不执行真实显示、隐藏或退出，设置保存检查跳过启动项读取。WpfLoad 显式排除 bin/obj，允许新旧隔离输出目录并存，避免旧生成的 AssemblyInfo 被再次编译。

上述宿主只构造 Desktop 并运行 Dispatcher，不调用正式 Main 或 Application.Run，因此不执行托盘初始化或提醒时钟。数据仅写入随机临时 SQLite；菜单宿主只打开独立 fake 菜单，不在通知区域添加图标。模板加载、属性、焦点遍历和程序触发事件不等同于真实鼠标键盘操作。本会话未提供 Kettu `computer_*` 工具，滑块的物理拖动/键盘手感、系统托盘及隐藏图标面板中的真实右键/外部点击关闭/焦点回归、多实体屏幕 DPI 切换和系统高对比实机效果仍未实测。之前内容滚动条、时间框、日历的物理交互边界仍待验收。

在项目根目录运行贴边布局回归。检查程序直接编译布局源码，使用合成卡片和模拟工作区，覆盖左、右、上三边，100%、125%、150%、200% 缩放，稀疏、容量临界值、30 和 80 张卡片。检查最小命中尺寸、边界、间距、分层、逐卡归属和缩减后的恢复。

~~~powershell
dotnet run --project checks/DockCheck.csproj -c Release -p:BaseIntermediateOutputPath=obj/V61Win11Tray/ -p:OutputPath=bin/V61Win11Tray/Release/ -p:RestoreSources=. -p:NuGetAudit=false
~~~

贴边修复验证通过 576 组模拟布局，每组检查四种层级组合。另用临时测试构建在独立 Windows 桌面（工作区 1920 × 1020 像素，125%）创建真实 WPF 窗口，验证左、右、上各 30 和 80 张的窗口边界、菜单滚动与逐卡展开、暂停收起、显隐和重新布局。操作由进程内事件和方法触发。手测时需用鼠标检查悬停、拖离、菜单首尾选择和跨屏缩放。

临时构建在入口副本中替换数据根目录和单实例名，关闭托盘展示并拦截通知。两个进程分别调用 Desktop.Main，验证空库新建任务、草稿、正常退出和重启恢复，首次拦截到一次提醒，重启后零次。正式 EXE 与系统通知仍需交互验收。

早期验证使用独立 WPF 程序加载 Release 的 Todo.dll，传入全新数据库。临时程序和合成数据位于 obj/Check，清理构建目录后需重新准备验证程序。

~~~powershell
dotnet run --project obj/Check/Check.csproj -c Release -p:RestoreSources=. -p:NuGetAudit=false
~~~

最终 56 项检查通过，包括进度和逾期、五档提醒时间与去重、SQLite 关闭重开、连续回车与焦点、模拟 IME 处理键、抽屉取消与 Esc、提醒预览和选项加载、勾选星标、折叠、删除撤销、排序逻辑、独立草稿、多卡、普通窗口与卡片层级、模拟最小化恢复、216 组布局、真实双胶囊避让和隐藏展开。提醒下拉框早期检查先于控件加载，改在展开并聚焦后核对了 6 个选项。另检查了卡片、明暗抽屉和胶囊的 WPF 渲染结果。

仍需在交互桌面验证正常数据目录下首次启动与进程重启、真实中文输入法组字、鼠标实拖及悬停手感、不同 DPI 实体屏幕热插拔、Win+D、Explorer 恢复、系统通知展示和开机启动。层级采用窗口 Z 序与最小化恢复。卡片使用 DWM 背景，系统禁用透明或接口不可用时使用实色。胶囊采用半透明渐变、描边和阴影绘制磨砂外观，未采样或实时模糊桌面内容。
