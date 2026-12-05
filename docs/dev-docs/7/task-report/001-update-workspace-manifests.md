# 001 更新工作区依赖清单

## 修改的信息

- 从 workspace 成员和共享路径依赖中移除 `download-aria2` crate。
- 从 storage 下载 crate 的依赖清单中移除 `burncloud-download-aria2`。
- 下载模块已具备 `tokio`、`reqwest` 与 `serde_json`，可按设计以进程和 JSON-RPC 接入 `edl`；`exquisite-download` 本身只提供可执行文件，不作为 Rust 库依赖。

## 修改的文件与文件内位置

- `Cargo.toml`：workspace `members` 与 `[workspace.dependencies]`。
- `crates/platform/storage/download/Cargo.toml`：`[dependencies]`。
- `Cargo.lock`：由 Cargo 依赖解析更新，移除不再被 workspace 引用的 aria2 crate。

## 检查结果

- 验收 1：workspace 清单及 storage 下载依赖清单中不再引用 `download-aria2`；`cargo tree -p burncloud-download` 未显示该 crate。
- 验收 2：下载 crate 保留 `tokio`、`reqwest`、`serde_json`，供 `edl` 进程及 JSON-RPC 集成使用。
- `cargo fmt --all`：通过。
- `cargo clippy -p burncloud-download --all-targets`：暂未通过；后续任务尚未替换的 `manager.rs`、`operations.rs`、`monitor.rs` 与测试辅助代码仍导入 aria2 crate。
- `cargo test -p burncloud-download`：同上，编译阶段因尚未完成后续实现任务而失败。
- 日志检查：本任务仅修改依赖清单，不涉及关键 Rust 任务或运行日志。
