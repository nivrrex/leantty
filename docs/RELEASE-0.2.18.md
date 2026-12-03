# leantty 0.2.18

本版本修复用户键绑定覆盖内置默认绑定，并补充历史顶部/底部快捷键。

## 修复

- 用户 `keyboard.bindings` 现在与内置默认绑定按 `key+mods` 合并；同一组合由用户配置覆盖，
  其余内置绑定保留。
- 只配置 Insert 复制的用户不再丢失 `Shift+PageUp`/`Shift+PageDown` 和
  `Ctrl+Shift+C`/`Ctrl+Shift+V`。
- 新增 `Shift+Home` / `Shift+End`，分别滚动到历史顶部和底部。
- 大粘贴排空改为定时唤醒，不再为每个写入块强制重绘；整帧缓冲拷贝改用 `memcpy`。

## 验证

- `cargo nextest run --all`：260 passed / 1 skipped；doctest 通过。
- debug/release clippy：0 告警；release 构建：0 告警。
- `scripts/gates.sh`：10/10 通过；E2E 137 passed / 0 failed，GPU 轮 10 passed / 0 failed。
- Windows GNU 目标 `cargo check --workspace --tests` 与 clippy：通过。

## 资产

本文件随发布构建后更新具体大小与哈希。

## 未验证

- 未在真实 Windows 桌面验证窗口、IME、剪贴板和 ConPTY 行为。
- deb 未安装到系统，仅解包并执行其中二进制；`lintian` 未安装，未运行。
