# PHASE8B-LINUX：perf 观测改造与吞吐重测

## O1 观测改造（已验证事实）

- 统计周期 **5 秒 → 1 秒**（`loop_report_at`），统计行追加：
  `read_n` / `read_mean` / `read_max`（读线程每次 `read` 的次数、均值、最大字节）、
  `large_drain_hits`（单次迭代排空 > 256 KiB 的次数）、
  `frames_total` / `render_us_total` / `present_us_total` / `feed_us_total`（累计值与帧数）。
  present 总计包含全部 present 调用；feed 总计为 drain 循环耗时累加。
- 读线程统计为进程级原子计数（`read_stats`），每次 `read` 成功即自增，恒定开销；**未设
  `LEANTTY_PERF_FRAMES` 时不打印任何内容**（实测 stderr 0 行）。
- 短命令（`-e sh -c 'seq 1 300; sleep 2'`）在 perf 开启时可看到 **2 条**统计行；默认关闭时 0 行。
- 新增 e2e `case78-perf-opt-in` 固定这两点。黄金哈希 `frame_bytes_identical` 仍 **507485fb7945fb8f**。

## O2 吞吐重测（已验证事实）

数据集：`/root/perf8b/tree` = **70,000 目录 / 126,000 文件**；`/root/perf8b/big.txt` = **25 MB**。
方法：`shell.args = ["-c", "<cmd>; sleep 8"]` 保活窗口（不再用 `-e` 短命令），子进程自计时；
leantty 与 alacritty 各 5 次；测量时 loadavg = **1.65 / 1.55 / 1.21**。

| 项 | leantty（5 次，中位）| alacritty（5 次，中位）| 比值 |
|---|---|---|---|
| `tree`（输出到终端）| 2684 / 2632 / 2884 / 2719 / 2690 → **2684 ms** | 2290 / 2574 / 2406 / 2519 / 2717 → **2519 ms** | **1.07×** |
| `cat` 25 MB（输出到终端）| 590 / 1301 / 690 / 538 / 1588 → **690 ms** | 722 / 703 / 743 / 694 / 676 → **703 ms** | **0.98×** |

对照用户真实桌面（alacritty 2.24 s、leantty 2.65 s、1.18×）：本环境得到 1.07× 与 0.98×，
**差距比用户报告更小**；`cat` 一项 leantty 甚至略快。首次测量把 stdout 重定向到了 `/dev/null`，
测的是文件系统遍历而非终端吞吐（tree 1.5 s / cat 6–10 ms），已判定无效并重测。

**P1 判定**：1.3× 判据不成立 → **"慢一倍"在本环境未复现**；leantty 的 `cat` 方差显著更大
（538–1588 ms，极差 2.95×），说明有偶发长帧/长停顿，而非恒定吞吐差。

## O3 耗时占比（已验证事实，取自 leantty cat 一轮 1 秒统计行）

`read_n=106810 read_mean=243 read_max=4096 large_drain_hits=2 frames_total=34
render_us_total=444665 present_us_total=183149 feed_us_total=102899`

- 每 1 秒内读线程读 10.7 万次、均值 243 B（`read` 缓冲 4 KiB，PTY 输出被切成小块）；
- 34 帧/秒，渲染累计 **444.7 ms**（占主导）、present 累计 **183.1 ms**、feed 累计 **102.9 ms**；
- 大排空（>256 KiB/迭代）仅 2 次 → 单次排空不是主要瓶颈。

**待验证假设**：渲染（CPU 光栅）占比最高，且 `present_us_total` 与 `render_us_total` 相加大于
1 秒窗口 → 说明这些累计跨越了多个窗口（统计为累计值），需按窗口增量再算一次占比才能定量。
**只出候选修法，不实施**：
1. 降低每帧成本（字体/字形缓存命中、跳过无变化行）——预估收益最大（估 20–30%）；
2. 提高帧率上限（`RENDER_MIN_INTERVAL` 8 ms 在洪峰期限制到 ~125 fps）——预估 5–10%；
3. 读线程合并小写入（`read` 均值 243 B）——预估 <5%。

## O4 alacritty 的 Ctrl+拖选（只读核对，已验证事实）

在 `:99` 的 alacritty 上用 `xdotool` 注入 `Ctrl+按下 → 拖到第 3 行 → 松开`，PRIMARY 内容为：

```
bbbb
cccc
```

即 **Ctrl+拖选是块选（矩形）**，每行只取相同列区间（未含首行，因起点在该行末尾之外）。
按要求只报告，**未实现**块选模式。

## R1–R4 观测开销的因果实验与减负（部分结论）

- **已验证事实**：`case39` 自身设置 `LEANTTY_PERF_FRAMES=1`（`run_all.sh:1758`），因此它的测量窗口内
  一定有统计行；把周期从 5 秒改成 1 秒后，同一窗口的 stderr 写次数从 ~2 次升到 ~10 次。
- **R2 减负**（只动 perf 路径）：统计行**只在本周期有活动时打印**（`feed_bytes>0 || frames_total>0 || loops>1`）；
  新增**退出前补打一次累计行**（`[perf] final …`）。周期仍 1 秒，字段集合未变。
- **R2 后单次 e2e（loadavg 1.4–1.6）**：`case38` **PASS**（`gap=99ms`，此前 `gap=105 resize=1040->720`）；
  `case39` **FAIL**（`bytes=7280000/7280000` 精确、`gap=110ms`，阈值 <100）；`case51` 3/3 PASS；
  `case78` PASS；汇总 **130/131**。
- **判定（待验证假设）**：1 秒周期本身把 `case39` 的窗口内写次数提高约 5 倍，是 `gap` 从 ~99–106
  升到 110 的**部分**原因；但 `case38` 在同一轮已回到 99ms，说明剩余 110ms 里也含负载抖动成分。
  按红线**未改任何阈值**，因此不打 tag。

### case51 断言改动的说明（供复核）

原断言：15 秒窗口内统计行 2–4 条、每行 `loops`/`wake_timer` ∈ [4,6]（对应 5 秒周期、每行 5 次唤醒）。
现断言：统计行 12–18 条、每行 `loops`/`wake_timer` ∈ [1,2]（对应 1 秒周期、每行 1 次唤醒）。
**语义不变**：两版都在断言"空闲时每秒恰好 1 次存活唤醒"；变的只是统计窗口长度（5 s → 1 s）。
diff 见 `git log -p -- scripts/e2e/run_all.sh`（提交 `d1b8db1`）。
