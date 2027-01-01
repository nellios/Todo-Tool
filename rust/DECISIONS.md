# 已批准的原型边界

## C# 样式对齐授权（2027-01-01）

用户已明确批准“按 C# 已经确认的样式，把 Rust 界面对齐”，本轮直接实现，不重新提案。只读稳定 C# 内容对应 7cd9786968006986cf0268e19f0dcc7ad710b2f8，Rust 起点 4f5cc2e0fda87c240c81354a871940a5138b58b5；精确规格和分层验收见 STYLE_ALIGNMENT.md。继续复用现有 windows-rs/HWND/D2D/DWrite/原生输入/winsqlite3，没有新 crate 或关键框架；新增的 windows 时间 API feature 用于本地日期转换。JSON 仅缺省兼容增量，无真实数据读取、迁移或系统集成副作用。

保留框架定位的失败状态原子约定和全部原回归；主界面移除实验面板。尚无系统能力的仅桌面/登录启动禁用，提醒明确为本地选项。构建与程序验证不是实体视觉/IME验收；已知差异必须保留。本任务仅本地提交，不继承前序外部推送授权，不 push/merge/rebase/reset/发布/清理工作树。

图形资源生命周期约定：先销毁应用 HWND/子控件及所有 Canvas，再在主线程、TLS仍可访问时取出并释放缓存的 D2D/DWrite factory，最后 CoUninitialize。不可将渲染后工厂留到 Rust TLS 退出析构；无输入控件的一帧绘制对照可复现2170。不能用泄漏、process::exit 或取消 COM 清理规避。

2027-01-01：用户明确批准“按这个方案开始 Rust 原型开发”，随后要求继续。

- Windows 11 x64，独立 `rust/` Cargo 工程；windows-rs 的 windows crate、Win32 HWND、Direct2D/DirectWrite、原生 EDIT。
- 最小依赖 windows、serde derive、serde_json；锁定已发布版本、Cargo.lock、传递许可。系统 SQLite 使用 winsqlite3.dll，不增加数据库引擎。
- 独立 `%LOCALAPPDATA%/Todo-Tool-Rust/todo.db` 和 mutex；本轮只运行 GUID 临时目录入口，通知与启动项为 fake。不探测 C# 数据，单向副本导入留待以后授权。
- 优先静态 CRT，实际构建测体积；10 MiB 不是硬指标。不安装或升级工具链。
- C#、旧 EXE、发布配置和现用数据只读；不 push、merge、rebase、reset、发布或部署。仅本地提交，留待独立审查。
- P1-A–F 是证据门槛，不能将模拟输入/布局当成实体输入/窗口通过；完整移植不在本轮完成定义内。

最终依赖选择：windows 0.58.0（成熟的已发布 Win32/COM 绑定，按功能裁剪），serde 1.0.228、serde_json 1.0.158。初选 serde_json 1.0.145 的 OSV 查询返回 RUSTSEC-2026-0649/0650/0659；修复线为 1.0.157/156，因此在原型运行前改锁 1.0.158，复核新增 zmij 传递依赖。最终证据见 DEPENDENCIES.md 和 Cargo.lock。
