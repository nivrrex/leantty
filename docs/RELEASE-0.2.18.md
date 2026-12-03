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
- Windows 发布 exe 在 Wine 11 下执行 `--version`：通过，版本为 0.2.18。

## 资产

| 文件 | 大小 | sha256 |
|---|---|---|
| `leantty_0.2.18_amd64.deb` | 3,539,224 B | `13ab73debf0b5f4da846bcd489c35561c75ff06c22b3ff9cd5233f9d00957350` |
| `leantty-0.2.18-windows-x86_64.zip` | 5,563,234 B | `d3015413399284a52315f786130fe0701ba9ba46b13d75ffe7061ce8007d6389` |

## 未验证

- 未在真实 Windows 桌面验证窗口、IME、剪贴板和 ConPTY 行为。
- deb 未安装到系统，仅解包并执行其中二进制；`lintian` 未安装，未运行。
