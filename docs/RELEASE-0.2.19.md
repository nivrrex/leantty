# leantty 0.2.19

本版本将 Linux/Windows 鼠标选择行为对齐 Alacritty，并修正默认剪贴板分流。

## 修复

- 400ms 连击窗口：双击选词、三击选行，第四次点击回到单击。
- 双击后拖动按词扩展，三击后拖动按行扩展。
- `Ctrl+左键拖拽` 矩形块选，渲染与复制均使用同列范围。
- 右键默认 `ExpandSelection`，无选区时不新建。
- Linux 中键默认粘贴 PRIMARY；Windows 中键使用普通粘贴。
- 左键/右键释放时复制；`Shift` 绕过鼠标上报。
- `selection.save_to_clipboard` 默认改为 `false`。Linux 鼠标释放只写 PRIMARY，
  Windows 鼠标释放默认不写 CLIPBOARD；`Ctrl+Shift+C` 显式复制仍写 CLIPBOARD。

## 验证

- `cargo nextest run --all`：262 passed / 1 skipped；doctest 通过。
- debug/release clippy：0 告警；release 构建：0 告警。
- `scripts/gates.sh`：10/10 通过；E2E 138 passed / 0 failed，GPU 轮 10 passed / 0 failed。
- Windows GNU 目标 `cargo check --workspace --tests` 与 clippy：通过。

## 资产

本文件随发布构建后更新具体大小与哈希。

## 未验证

- 未在真实 Windows 桌面验证鼠标、IME、剪贴板与 ConPTY 行为。
- deb 未安装到系统，仅解包并执行其中二进制；`lintian` 未安装，未运行。
