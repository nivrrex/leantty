# PHASE8A-LINUX：流式选区（0.2.1）与吞吐诊断

## S0 取证（已验证事实）

- 选区模型：`Selection { anchor: CellPos, focus: CellPos }`（`crates/app/src/selection.rs:21-24`）；
  原先 `region()` 返回 **矩形** `(min_col,min_row,max_col,max_row)`，`contains()` 用矩形判定，
  渲染层 `decide.rs` 同样按矩形反色 → **是块选（矩形），不是流式**。
- 鼠标处理：左键按下 `start_selection()`（`lib.rs:2825`）——`click_count` 1/2/3 分别建单格/选词/选行；
  移动 `on_cursor_moved` 在 `mouse_down` 时扩展 focus；松开 `commit_selection()`（`lib.rs:2907`）复制到
  CLIPBOARD 与 PRIMARY。
- **零长度选区**：单击（count==1）建 `Selection::new(abs_pos)`（anchor==focus）→ 矩形退化为一个格子 →
  渲染成**一个反色格**。用户看到的"黑框"即此零长度选区（不是光标：光标绘制走 `decide` 的 cursor 分支，
  为白/黑块且位置随输入移动）。
- 已有能力：**双击选词**（`word_region`，按 `semantic_escape_chars` 切词）、**三击选行**（anchor 0..cols-1）
  都已实现，无需新增。

## S1 对拍（alacritty vs leantty，` :99`，xdotool 注入）

| 场景 | alacritty | leantty（修复前） | leantty（修复后） |
|---|---|---|---|
| 单击不拖动 | 无可见标记、清除既有选区 | **留下单格反色块** | 无标记、清除选区 ✓ |
| 同行向右/向左拖选 | 流式（同行即区间） | 同（矩形等价） | 同 |
| 跨 3 行向下拖 | 中间行**整行** | 只取相同列区间 | 中间行整行 ✓ |
| 跨 3 行向上拖 | 中间行整行 | 同上 | 中间行整行 ✓ |
| 拖到行尾之后 | 取到行尾，复制时去掉行尾空白 | 同上 | 同上 |
| 选中后再单击 | 清除选区、不复制 | 复制单格（PRIMARY 被覆盖） | 不复制（PRIMARY 不变）✓ |

alacritty 无块选修饰键需求（本机未观察到）；未新增块选模式。

## S2/S3 实现与验证（已验证事实）

- `selection.rs`：新增 `stream_row_range(anchor, focus, row, cols)`（方向感知：向下拖首行 anchor.col..行尾、
  末行 0..focus.col；向上对称；中间行整行）与 `extract_text_stream(rows, spans, cols)`
  （软折行处不插换行，与既有 `extract_text` 同规则；行尾空白由 `extract_rows` 处理）。
- `lib.rs`：渲染用 `vis_region` 改为 `(anchor_row, anchor_col, focus_row, focus_col)` 并把越界行 clamp 到视口；
  `commit_selection` 按流式逐行取列范围；单击（count==1）不提交、无可见标记。
- `render/src/decide.rs`：`Ctx.selection` 语义改为流式四元组，`in_sel` 用方向感知的行内区间判定。
- 单测：`selection::stream_tests` 3 例（三行向下、三行向上、单行/选区外）。
  **回退为矩形实现时 2 例变红**（`assertion left == right failed`），恢复后转绿。
- e2e：`case76-stream-selection`（三行拖动 → PRIMARY 含中间整行 `bbbbbbbbbb`）、
  `case77-single-click-no-mark`（先选中再单击 → PRIMARY 内容不变）。完整 e2e **130/130**。
- 黄金哈希 `frame_bytes_identical` 仍 **507485fb7945fb8f**；workspace **212 测试通过**。

## S4 版本与文档（已验证事实）

`workspace.package.version` → **0.2.1**；`CHANGELOG.md` 新增 0.2.1（Changed：流式选区、单击不留标记；
Fixed：跨短行拖选丢中间文本）；README 两份在"已知限制"前补一段选区说明；`build-deb.sh`/`export.sh`
仍从 `Cargo.toml` 读版本（无硬编码）。

## P0–P3 吞吐诊断（只诊断，未改代码）

### P0 数据集与测量方法（已验证事实）

- 目录树：`/root/perf/tree`，200 个目录 × 100 个文件 = **20,000 条目**；`tree` 输出 **20,203 行 / 592 KB**。
- 大文本：`/root/perf/big.txt` **25 MB**（400,000 行）。
- 方法：在 `:99` 上以**子进程自己计时**（`date +%s%N` 前后差，毫秒）避免终端启动开销污染；
  leantty 用 `-e sh -c ...`（`LEANTTY_PERF_FRAMES=1`，stderr 直接句柄重定向），alacritty 用 `alacritty -e sh -c ...`。
  各 5 次。测量时 loadavg = **1.28 / 1.27 / 1.58**（1 分钟 < 1.5，符合纪律）。

### P1 结果（已验证事实，5 次原始值）

| 项 | leantty | alacritty | 比值 |
|---|---|---|---|
| `tree`（20k 条目） | 266 / 212 / 241 / 253 / 262 ms（中位 **253**）| 187 / 197 / 185 / 210 / 186 ms（中位 **187**）| **1.35×** |
| `cat`（25 MB） | 655 / 1215 / 974 / 885 / 942 ms（中位 **942**）| 654 / 657 / 615 / 680 / 688 ms（中位 **657**）| **1.43×** |

**判定**：差距**稳定存在但远小于"一倍"**（1.35–1.43×，而非 2×）。用户报告的"慢一倍"在本环境
（Xvfb 软件呈现、无 GPU 合成、120×40 面板）**未复现**；且 leantty 的 `cat` 方差明显更大
（655–1215 ms，极差 1.86×），提示存在偶发的单帧/单次停顿而非恒定吞吐差异。

### P2 证据与候选（部分已验证、部分待验证假设）

- **已验证事实**：本次 perf 日志只抓到 1 条统计行（`loops=1 wake_event=1`），因为 `-e` 的子进程
  结束即关窗，app 生命周期 ≈ 子进程时长，来不及输出 5 秒统计行或 50 帧统计行 →
  现有打点粒度不足以覆盖 1 秒级的吞吐窗口（这本身是观测缺陷，不是产品缺陷）。
- **待验证假设 A（读线程与渲染共享主线程轮询）**：读线程把数据压入 mpsc，主线程在
  `about_to_wait` 一次性 `try_recv` 排空后再渲染；25 MB 时每次迭代可能排空大量块 →
  单次 `feed` 时间上升，表现为偶发长帧（与 `cat` 方差一致）。判据：需 `feed_ms_max` 与
  `loop_gap_ms` 在同一 5 秒窗口的配对样本（本次未取得）。
- **待验证假设 B（帧节流与合并）**：`RENDER_MIN_INTERVAL=8ms` + `frame_interval`（K×EMA）
  使输出洪峰期间最多 ~125 fps；alacritty 使用不同的节流模型。判据：比较同字节量下的帧数与
  present 耗时（本次未取得，原因同上）。
- **待验证假设 C（VT 解析与渲染争用）**：解析在 `feed()` 内同步执行，与渲染同一线程；
  25 MB 文本的解析成本随内容增加。判据：`feed_bytes_per_s` 与 `render_ms` 的比例（本次未取得）。

### P3 候选修法与预估收益（估计值，未实施，需用户裁定）

| 候选 | 最小修法 | 预估收益（估计） |
|---|---|---|
| A 排空策略 | `about_to_wait` 内限制单次排空字节数（如 ≤256 KiB/迭代），超出的留给下一帧 | `cat` 长尾概率下降，均值收益不确定（估 10–20%）|
| B 帧节流 | 输出洪峰期间允许跳过中间帧（只渲染最新状态），保持 8ms 下限 | 帧数减少、present 总耗下降（估 5–15%）|
| C 观测 | 让 `-e` 场景在子进程退出后仍打印最后一次统计（或缩短统计周期到 1 秒） | 无性能收益，仅提升可观测性 |
| D 读缓冲 | 读线程按 64 KiB 读取并合并写入 mpsc | 小幅（估 <5%）|

结论：**未定位到"慢一倍"的根因**；现有数据只能证明 1.35–1.43× 的稳定差距与 leantty 更大的方差。
若要继续，最小下一步是把统计周期从 5 秒缩到 1 秒并让 `-e` 结束时补打一次，
再重跑本测量以获得 A/B/C 的配对证据（属观测改造，需另行授权）。
