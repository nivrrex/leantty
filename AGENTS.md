# 项目规则

<!-- pi-cg-rule -->
## Context Gateway 使用约定

以下压缩与归档约定适用于本目录存在 `.pi-cg-enabled` 且扩展已加载、未禁用时：

- `cg_recall` 返回当次工具输出的历史快照，不随文件修改更新，也不保证临时归档永久存在。
- 核验当前文件状态须重新使用 `read` / `grep` / `bash` 等工具；不能用历史快照代替当前值，无法确认时标注「未核实」。
- 明确需要通读且预计较大的文档，直接用带 `offset` / `limit` 的 `read` 分页，不先无界整读；依据实际返回的续读位置继续，不能按请求的 `limit` 推算已读范围。小文档、定点查询不强制分页。
- 分页、同路径重读及 `cg_recall` 仅是成本复核候选，不能凭返回字节大小、次数或没有显式引用就判定为确定浪费。
- 解读计量时：`refetch` 只是特定触发器检测数，零不代表零返工；投影毛字节差、参考 token 等价值、provider usage 与实际净收益/费用必须分开，不重复累计首次老化和后续投影差额。
<!-- /pi-cg-rule -->

<!-- pi-hg-rule v2 -->
## 长任务续跑约定（pi-handoff-gate）

仅当 `report_to_user` 工具可用时适用；该工具不存在（扩展未加载或已禁用）时忽略本节。纯问答/对话不适用。

执行多步任务时：

- 不以"上下文将尽""本轮结束"为由停下或汇报；上下文由 Pi 自动压缩，继续工作即可。
- 不以"是否继续？""需要我继续吗？"结尾；除下列四种情形外不中途汇报、不向用户提问。
- `milestone`：一个可验证的阶段已完成。先在正文写一行汇报，再调用，然后直接开始下一阶段。
- `decision`：存在会改变方向、且无法凭现有信息合理默认的选择。
- `blocked`：缺少权限、环境或信息，自行无法继续。
- `done`：任务清单全部完成。
- `decision`/`blocked`/`done` 调用前先在正文写汇报；调用后以一轮纯文本给出最终总结，不再调用工具。
- 能合理默认的细节自行决定，并在汇报中注明，不为此调用 `decision`。
- 等待确认：我的消息含"先回答""先评审""先分析""确认后再实施""等我判断"等意思时，这是 `decision` 停止点：先在正文写出结论，再调用 `decision` 并停下，不用 `milestone`；我确认前不实施。
- 自动出现的"继续执行下一步"催促消息不是我的确认；正在等待我确认时，仍调用 `decision`，不得开始实施。
<!-- /pi-hg-rule -->

## 打 tag 的唯一方式

- 一律使用 `sh scripts/tag_checked.sh <tag 名>`；它要求工作区干净、`<git-dir>/gates_ok` 的 hash 等于当前 HEAD、tag 名未存在且符合 `^phase[0-9]+[a-z]*-[A-Za-z0-9._-]+$`，且脚本内不含 `-f/--force`。
- `gates_ok` 只由 `sh scripts/gates.sh` 在"nextest + doctest / cargo doc / clippy debug+release（--all-features）/ release 零告警 / e2e run_all / Windows 依赖树与目标检查与 clippy / wgpu 防护 / rustfmt"全过且工作区干净时写入；任一失败即删除。
- 禁止手写 `git tag`、禁止移动既有 tag；写错就新建带后缀的 tag 并在报告中说明。

## Rust 实施约定（对齐 rust-pragmatic）

权威顺序：用户当次明确要求 > 全局/项目 AGENTS > `/root/.pi/agent/skills/rust-pragmatic/SKILL.md` > 上游指南。修改 Rust 前按最新技能执行；技能更新后以技能文件为准。

### 测试与交付检查

- 默认一律 `cargo nextest run`，参数用 `--workspace` / `-p <crate>` / `--no-capture`；不使用 `--all` 或 `-- --nocapture`。除 doctest 外，不在脚本、文档、CI 写 `cargo test`。
- doctest 只能 `cargo test --workspace --doc`，并与 nextest 分开汇报：`nextest`: PASS/FAIL/未运行（原因）；`doctest`: PASS/FAIL/未运行（原因）。
- 修改 `///`/`//!` 示例、公开 API 签名/可见性/导出、用户要求完整验证，或代码提交前，必须主动跑 doctest；纯 Markdown/CHANGELOG/版本号/RELEASE 文档属 L0，不触发全量门禁或 doctest。
- 交付检查：`cargo fmt --all --check`；`cargo clippy --workspace --all-targets --all-features -- -D warnings`；受影响 crate 的 nextest；公开 API/文档改动补 `cargo doc --workspace --no-deps`。修 lint，不压 lint；确需压制用带 `reason` 的 `#[expect]`，源码不用 `#![deny(warnings)]`，新增集中 lint 配置放 `[workspace.lints]`。
- 按全局 AGENTS 的 L0–L3 选最小充分测试等级；版本号/CHANGELOG/RELEASE 文档不重跑全量门禁。完整门禁只由 `sh scripts/gates.sh` 执行，已包含 nextest/doctest/doc/clippy/release/E2E/Windows/fmt。
- `tag_checked.sh` 仍要求 `gates_ok` hash 匹配当前 HEAD。仅 L0 提交通常不创建 phase tag；确需 phase tag 时必须对当前 HEAD 跑完整门禁。

### 项目专属约定

- 工作区是应用 + 内部库（`publish = false`，edition 2024，MSRV 1.96，提交 `Cargo.lock`）；优先具体类型，不为假设复用加泛型、trait 或 builder；公共错误用 `thiserror` 小 enum。
- `leantty-pty` 包装 `portable-pty` 的 `anyhow::Error` 保留为边界例外；新增公共错误不把 `anyhow` 暴露到 API。
- `wgpu = "=30.0.2"` 是刻意精确锁定（Windows/Linux GPU 对拍与门禁要求），不是可随意放宽的重复版本；改版本需同步门禁并重跑相关验证。
- `vendor/libghostty-rs` 是排除在 workspace 外的上游代码，除达到 P1 并按上游缺陷流程外不改其源码；其 `libghostty-vt-sys` 的 `doctest = false` 属上游例外，项目 crate 禁止设置 `doctest = false`。
- 本机 profile、mold、alias 由 `~/.cargo/config.toml` 提供；根 `Cargo.toml` 仅保留 `[profile.release] strip = "symbols"` 固定发布资产剥离行为，其余不重复配置。临时实验不覆盖全局 `RUSTFLAGS`。
- 部署：Linux deb 保持动态链接（GPU/Vulkan/X11/glibc 动态加载）；Windows GNU 发布必须保持 `-Wl,--no-gc-sections` 与 `-static`（`.cargo/config.toml` 与 Windows 构建脚本），发布 exe 不得依赖 `libssp-0.dll`。不写 systemd。
- `unsafe`/FFI 每处写 `// SAFETY:`，`unsafe fn` 写 `# Safety`；外部输入和系统调用失败返回错误，不在库内 panic。
- 测试按 nextest 每进程独立假设：不依赖测试顺序、共享固定临时路径或进程内全局状态；Windows ConPTY 例外沿用 `.config/nextest.toml` 的 `threads-required = "num-cpus"`，不要改为全局串行。

