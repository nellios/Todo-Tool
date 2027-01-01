# Todo Rust · Windows 原生原型

用户已批准 Windows 11 x64 原生路线，当前有独立 Cargo 工程和可运行的 `TodoRust.exe`。这是验证高风险路径的原型，**尚未通过全部 P1 门槛，也不是现用 C# 版本的完整替代品**。实际结果、失败和待测项见 [HANDOFF.md](HANDOFF.md)。

## 边界

- Rust + windows-rs 的 windows crate、Win32 HWND、Direct2D/DirectWrite、原生 EDIT/LISTBOX/BUTTON 与 HMENU。系统 winsqlite3.dll，serde JSON 快照。无 WebView 或桌面框架。
- C# 源码、发布配置、旧 `Todo.exe` 和现用数据保留。默认 Rust 数据为 `%LOCALAPPDATA%/Todo-Tool-Rust/todo.db`，mutex 为 `Local\TodoTool.Rust.V1`。没有自动探测、迁移或共写 C# 数据的路径。
- 本轮只执行 GUID 临时目录入口；通知和启动项只有 fake，未发送真实通知或写启动项。独立 Shell 图标使用 Rust HWND/uID，与现用 Todo 无关。
- 静态 CRT 在项目局部配置；体积以实测为准，10 MiB 不是硬指标。不 push/merge/发布，等待主聊天独立审查。

## 本地构建与隔离运行

使用现有 Rust/MSVC/Windows SDK，不安装或升级工具。所有 cargo 命令在 `rust/` 下执行，确保读取本目录 `.cargo/config.toml` 的静态 CRT 配置。不要仅从根目录传 manifest-path 后误以为配置也自动生效。

```powershell
Set-Location rust
cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --target x86_64-pc-windows-msvc --locked
$sandboxToken = [Guid]::NewGuid().ToString('N')
./target/x86_64-pc-windows-msvc/release/TodoRust.exe --sandbox $sandboxToken
```

`--sandbox` 创建两张空卡，不放演示任务。通过原生快速输入按 Enter 添加，选择任务后完成/星标/编辑，抽屉保存或 Esc 取消。浅深色、不透明度 40/75/98、实色回退和胶囊样式按钮用于原型试验；卡片设置目前仅改卡片名称。贴边按钮和标题拖动可进入左/右/上收起路径。退出使用原型自己的菜单，窗口关闭只隐藏。

`--sandbox <GUID-N>` 数据固定在 `%TEMP%/TodoRust-Prototype-<小写GUID>/todo.db`，与默认入口及 C# 分离。临时标识归一化大小写；拒绝非法参数和目录重解析点。**本轮不要无参数启动**，以便验证一直保持临时数据边界。

完整自动验证脚本会新建 EXE-only 目录和空工作目录，先写入并正常退出，再启动另一进程恢复；另测非法参数、复用目录、大小写 GUID 的重复实例拒绝，记录 dumpbin 和进程模块。它会启动原型 GUI/独立图标，不操作现用 Todo。

```powershell
./checks/Verify.ps1
```

报告及日志在忽略的 `rust/artifacts/checks/<run-id>/`，不进 Git。`-SmokeOnly` 只验证已有 Release，不代表重编译过。模块审计如实记录本机输入法注入：直接导入检查与所有已加载 DLL 的来源是两种证据，不能把后者出现外部 DLL 的情况说成“全是系统 DLL”。内嵌第三方通知可从卡内按钮或 `TodoRust.exe --licenses` 查看。

## 模块与阅读顺序

- `src/domain.rs`：原型快照、任务/草稿、fake 时钟驱动提醒；本地日期 UI 与实际提醒调度尚未接入。
- `src/store.rs`：UTF-16、connection/statement 生命周期、原子替换、损坏拒绝与 SQLite 错误。
- `src/platform.rs` / `input.rs`：Win32 消息队列、DPI、原生输入 subclass、IME 防重与回调异常边界。应用状态只归主消息循环持有，不在 HWND user data 放可变 Rust 指针。
- `src/app.rs` / `render.rs` / `menu.rs`：卡片/抽屉状态、窗口与 GDI/COM 资源、D2D/DWrite、原生菜单和独立图标。
- `src/docking.rs` / `smoke.rs`：纯布局/时序、真实 HWND 程序驱动检查和跨进程报告。

[DECISIONS.md](DECISIONS.md) 记录批准结论；[BASELINE.md](BASELINE.md) 是完整 C# 行为对照；[PLAN.md](PLAN.md) 是 P1-A–F 和后续阶段门槛；[RESEARCH.md](RESEARCH.md) 保留候选比较；[DEPENDENCIES.md](DEPENDENCIES.md) 记录最终依赖；[HANDOFF.md](HANDOFF.md) 是当前状态。根 README 和 V6 仍描述 C#，不能把其旧测试数当作 Rust 结果。
