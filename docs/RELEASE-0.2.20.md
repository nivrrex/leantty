# leantty 0.2.20

本版本修复滚动条覆盖文本，并增加 OSC 8 超链接点击协议。

## 修复

- 滚动条固定预留 12px：窗口初始宽度、HiDPI 缩放和 resize 反算都会扣除滚动条宽度，
  最右侧文本不再被滚动条覆盖。

## 新增

- OSC 8 超链接：
  - 链接单元格没有显式下划线时补默认下划线提示。
  - `Ctrl+左键` 点击链接调用系统打开器（Linux `xdg-open`，Windows `ShellExecuteW`）。
  - 协议白名单：`http`、`https`、`mailto`、`file`；拒绝 `javascript:`、`data:` 等 URI。
  - 无链接或协议不被允许时继续走 Ctrl 矩形块选。

## 验证

- `cargo nextest run --all`：265 passed / 1 skipped；doctest 通过。
- debug/release clippy：0 告警；release 构建：0 告警。
- `scripts/gates.sh`：10/10 通过；E2E 138 passed / 0 failed，GPU 轮 10 passed / 0 failed。
- Windows GNU 目标 `cargo check --workspace --tests` 与 clippy：通过。

## 资产

本文件随发布构建后更新具体大小与哈希。

## 未验证

- OSC 8 点击打开器的真实浏览器/桌面打开行为未在真实桌面逐项验证；协议解析与白名单已通过单测。
- Windows 桌面鼠标、IME、剪贴板和 ConPTY 行为仍未在真实 Windows 实机完整验证。
- deb 未安装到系统，仅解包并执行其中二进制；`lintian` 未安装，未运行。
