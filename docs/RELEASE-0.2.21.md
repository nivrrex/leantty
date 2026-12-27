# leantty 0.2.21

本版本补全滚动条预留区修复：窗口尺寸已为 12px 滚动条槽留出空间，但渲染层此前按完整窗口宽度反算格宽，窄窗口或较大 padding 时仍可能把末列拉进滚动条覆盖区。

## 修复

- CPU 与 GPU 渲染统一使用扣除 12px 滚动条槽后的可用宽度计算格宽。
- IME preedit 叠加层同样按可用宽度裁剪，不再进入滚动条槽。
- 新增 `scrollbar_slot_is_reserved_from_cell_grid` 回归测试，覆盖 1、2、5、11、12、17、40 列窗口。

## 验证

- `cargo nextest run --release -p leantty-render`：82 passed / 1 skipped。
- `cargo nextest run --release -p leantty-app --test keyboard`：5 passed。
- `cargo clippy --release -p leantty-render --all-targets --all-features -- -D warnings`：通过。
- `cargo check --target x86_64-pc-windows-gnu -p leantty-render -p leantty-app`：通过。
- `cargo test --workspace --doc --release`：0 个 doctest，通过。
- `cargo fmt --all -- --check`：通过。

## 资产

构建后更新具体大小与哈希。

## 未验证

- 按最小充分测试策略未重跑完整 E2E 与完整门禁。
- Windows clippy 因交叉依赖重新编译超时未完成；Windows 目标 `cargo check` 已通过。
