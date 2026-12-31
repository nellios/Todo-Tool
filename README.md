# Todo · Windows 11 桌面待办

中文离线个人待办。使用 C#、WPF、Win32、Windows Forms 托盘和系统 SQLite。需求、验收标准与复用调研见 [V6.md](V6.md)。

## 启动

GitHub Actions 在推送到 `main` 后自动打包，也可以在 [Package Windows EXE](https://github.com/nellios/Todo-Tool/actions/workflows/dotnet-desktop.yml) 页面点击 **Run workflow**。登录 GitHub，打开成功的运行记录，在 **Artifacts** 下载 `Todo.exe`。这个 Windows 11 x64 单文件版本自带 .NET 桌面运行时，可直接双击运行。

在 Windows 11 x64 上双击 `bin\Release\net9.0-windows\Todo.exe`。请保留同目录的 DLL、deps.json 和 runtimeconfig.json。应用依赖 .NET Windows Desktop Runtime 9 或兼容的更高主版本，运行时策略为 LatestMajor。本机构建环境为 SDK 9.0.308，已装桌面运行时 9.0.11 和 10.0.10。

首次启动显示一张空卡片。每个登录会话只运行一个实例。找不到卡片时双击通知区域的蓝色勾选图标，或右键选择“显示全部”。右键菜单还可隐藏全部、新建卡片、打开最近活动卡片的设置和退出。隐藏期间继续处理提醒。登录启动默认关闭，在卡片设置中显式更改并保存后生效，作用于当前用户。

## 使用

- 拖标题移动，拖窗口边框缩放。顶部新窗口图标新建卡片，图钉切换层级，省略号打开设置。底部模式按钮也可切换层级。
- 将卡片拖至显示器工作区左、右或上边，移开后约半秒收起。移入胶囊约 150 毫秒或点击展开。拖离边缘解除吸附。关闭进度后仍可通过胶囊展开。编辑、输入草稿和菜单操作会暂缓收起。
- 同边拥挤时，胶囊沿边至少保留 52 DIP。点击“+数量”可滚动选择放不下的卡片，同名卡片用序号区分。悬浮置顶和仅桌面各用自己的入口。拖离或关闭自动隐藏后，空出的位置会自动分给剩余卡片。
- 输入文字后按回车连续添加，铃铛带入当前草稿。点击任务文字编辑，拖动文字在同一完成状态内排序。删除后点击“撤销”恢复。撤销历史保留至退出，输入草稿随卡片保存。
- 截止时间使用本地时间。提醒可选到期、提前 5、15、30、60 分钟或关闭。托盘通知由 Windows 控制，退出期间错过的提醒在下次启动时补发。多条到期提醒按约 7 秒间隔发出。预览只显示在抽屉内。
- 正常数据文件为 `%LOCALAPPDATA%\Todo-Tool\todo.db`。每次任务变更原子写入 SQLite，草稿停止输入约 350 毫秒后保存。存储失败时托盘提示并重试。提醒提交给 Windows 后记录发送状态，异常中断或写入失败可能导致补发。

## 本地构建

在项目根目录运行以下 PowerShell 命令。项目使用本机 SDK 和框架引用。

~~~powershell
dotnet build Todo.csproj -c Release -p:RestoreSources=. -p:NuGetAudit=false --nologo
~~~

正式入口在 Desktop.cs。CardWindow.xaml 与 CardWindow.xaml.cs 管理主界面，Drawer.cs 管理抽屉，Models.cs 与 Store.cs 负责数据及持久化，Docking.cs、DockLayout.cs、EdgeTab.cs 与 Native.cs 负责桌面层级和贴边。

## 验证与交接

在项目根目录运行贴边布局回归。检查程序直接编译布局源码，使用合成卡片和模拟工作区，覆盖左、右、上三边，100%、125%、150%、200% 缩放，稀疏、容量临界值、30 和 80 张卡片。检查最小命中尺寸、边界、间距、分层、逐卡归属和缩减后的恢复。

~~~powershell
dotnet run --project checks/DockCheck.csproj -c Release -p:RestoreSources=. -p:NuGetAudit=false
~~~

贴边修复验证通过 576 组模拟布局，每组检查四种层级组合。另用临时测试构建在独立 Windows 桌面（工作区 1920 × 1020 像素，125%）创建真实 WPF 窗口，验证左、右、上各 30 和 80 张的窗口边界、菜单滚动与逐卡展开、暂停收起、显隐和重新布局。操作由进程内事件和方法触发。手测时需用鼠标检查悬停、拖离、菜单首尾选择和跨屏缩放。

临时构建在入口副本中替换数据根目录和单实例名，关闭托盘展示并拦截通知。两个进程分别调用 Desktop.Main，验证空库新建任务、草稿、正常退出和重启恢复，首次拦截到一次提醒，重启后零次。正式 EXE 与系统通知仍需交互验收。

早期验证使用独立 WPF 程序加载 Release 的 Todo.dll，传入全新数据库。临时程序和合成数据位于 obj/Check，清理构建目录后需重新准备验证程序。

~~~powershell
dotnet run --project obj/Check/Check.csproj -c Release -p:RestoreSources=. -p:NuGetAudit=false
~~~

最终 56 项检查通过，包括进度和逾期、五档提醒时间与去重、SQLite 关闭重开、连续回车与焦点、模拟 IME 处理键、抽屉取消与 Esc、提醒预览和选项加载、勾选星标、折叠、删除撤销、排序逻辑、独立草稿、多卡、普通窗口与卡片层级、模拟最小化恢复、216 组布局、真实双胶囊避让和隐藏展开。提醒下拉框早期检查先于控件加载，改在展开并聚焦后核对了 6 个选项。另检查了卡片、明暗抽屉和胶囊的 WPF 渲染结果。

仍需在交互桌面验证正常数据目录下首次启动与进程重启、真实中文输入法组字、鼠标实拖及悬停手感、不同 DPI 实体屏幕热插拔、Win+D、Explorer 恢复、系统通知展示和开机启动。层级采用窗口 Z 序与最小化恢复。卡片使用 DWM 背景，系统禁用透明或接口不可用时使用实色。胶囊采用半透明渐变、描边和阴影绘制磨砂外观，未采样或实时模糊桌面内容。
