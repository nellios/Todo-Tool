# 已批准的原型边界

2027-01-01：用户明确批准“按这个方案开始 Rust 原型开发”，随后要求继续。

- Windows 11 x64，独立 `rust/` Cargo 工程；windows-rs 的 windows crate、Win32 HWND、Direct2D/DirectWrite、原生 EDIT。
- 最小依赖 windows、serde derive、serde_json；锁定已发布版本、Cargo.lock、传递许可。系统 SQLite 使用 winsqlite3.dll，不增加数据库引擎。
- 独立 `%LOCALAPPDATA%/Todo-Tool-Rust/todo.db` 和 mutex；本轮只运行 GUID 临时目录入口，通知与启动项为 fake。不探测 C# 数据，单向副本导入留待以后授权。
- 优先静态 CRT，实际构建测体积；10 MiB 不是硬指标。不安装或升级工具链。
- C#、旧 EXE、发布配置和现用数据只读；不 push、merge、rebase、reset、发布或部署。仅本地提交，留待独立审查。
- P1-A–F 是证据门槛，不能将模拟输入/布局当成实体输入/窗口通过；完整移植不在本轮完成定义内。

最终依赖选择：windows 0.58.0（成熟的已发布 Win32/COM 绑定，按功能裁剪），serde 1.0.228、serde_json 1.0.158。初选 serde_json 1.0.145 的 OSV 查询返回 RUSTSEC-2026-0649/0650/0659；修复线为 1.0.157/156，因此在原型运行前改锁 1.0.158，复核新增 zmij 传递依赖。最终证据见 DEPENDENCIES.md 和 Cargo.lock。
