# 原型依赖与来源

2027-01-01。三个直接依赖已获批准；准确 features 见 Cargo.toml，版本与 crates.io 校验和见 Cargo.lock。没有 Git dependency、WebView、额外框架、bundled SQLite 或工具链安装/升级。

| 包 | 锁定版本 | 上游来源 | 选择许可 |
| --- | --- | --- | --- |
| windows / windows-core / windows-interface / windows-implement | 0.58.0 | microsoft/windows-rs | MIT |
| windows-result | 0.2.0 | microsoft/windows-rs | MIT |
| windows-strings | 0.1.0 | microsoft/windows-rs | MIT |
| windows-targets / windows_x86_64_msvc | 0.52.6 | microsoft/windows-rs | MIT |
| serde / serde_core / serde_derive | 1.0.228 | serde-rs/serde | MIT |
| serde_json | 1.0.158 | serde-rs/json | MIT |
| itoa | 1.0.19 | dtolnay/itoa | MIT |
| memchr | 2.8.4 | BurntSushi/memchr | MIT |
| proc-macro2 | 1.0.113 | dtolnay/proc-macro2 | MIT |
| quote | 1.0.47 | dtolnay/quote | MIT |
| syn | 2.0.119 | dtolnay/syn | MIT |
| unicode-ident | 1.0.27 | dtolnay/unicode-ident | MIT AND Unicode-3.0 |
| zmij | 1.0.23 | dtolnay/zmij | MIT |

以上是 `cargo metadata --locked --filter-platform x86_64-pc-windows-msvc` 的 19 个包。仓库地址均为 https://github.com/ 加表中来源。Lock 另外记录 windows-targets 的其他架构导入库，它们不参与本目标编译。全部目标包的 20 份 MIT/Unicode 许可原文在 THIRD_PARTY_NOTICES.txt，内嵌 EXE，可通过卡内按钮或 `--licenses` 查看。系统 DLL 不复制分发。

## 构建脚本复核

首次构建前检查初始依赖的 manifest、许可证和 build.rs；替换 serde_json 后又检查它和 zmij 的 manifest/build.rs，以及 zmij 的源码入口和 MIT 文本。proc-macro2 运行已有 rustc 版本/编译探针，只在 OUT_DIR 生成并清理探针；quote/serde/serde_core 查询 rustc 版本，生成 cfg/private 模块；serde_json 生成 OUT_DIR private 模块与目标算术 cfg；zmij 查询 rustc/优化级别；windows_x86_64_msvc 声明随包导入库搜索路径。未发现下载器、系统配置修改或安装动作。过程宏属于构建时可执行代码，此检查不代表完整上游源码审计。

## 公告查询与修正

通过正式网络审批向 https://api.osv.dev/v1/querybatch 提交公开 crate 名称和锁定版本，不发送项目代码或数据。初选 serde_json 1.0.145 返回 RUSTSEC-2026-0649、0650、0659。读取公告确认 RawValue 验证、Value 栈深、bool map key UTF-8 问题分别在 1.0.157/156 修复。实际运行原型之前已改锁 1.0.158，移除 ryu，审查必要传递依赖 zmij 1.0.23。

最终 19 个目标包再次查询均返回空 advisories。第一次查询命令因 PowerShell 管道语法错误没有发出请求，修正后成功。未安装 cargo-audit/deny；空结果不等于无漏洞，也不覆盖 Windows/驱动 DLL 或完整安全审计。首次离线解析缺少 ryu；正式审批开启该命令的 net.offline=false 后下载，未改变全局 Cargo 配置。
