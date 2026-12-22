# HMap — 猎杀对决 (Hunt: Showdown 1896) 战术地图覆盖工具

基于 **Rust + egui + Win32** 打造的极轻量、零运行时依赖的游戏内地图点位覆盖层。局内按住 `Tab` 打开战术地图时，自动在对应位置叠加高亮矢量图标，标记出四张地图上的固定点位。

> **EAC 合规安全说明**：本工具为纯外部置顶透明鼠标穿透窗口（`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE`），仅通过标准 Win32 `GetAsyncKeyState` 检测按键、标准桌面 `BitBlt` 采样地图区域颜色指纹。**绝不读取/修改游戏内存、绝不注入 DLL、绝不 Hook DirectX/渲染管线**。

---

## 核心功能

- **长按 `Tab` 即时显示**：支持默认的「长按 Tab 显示、松开隐藏」，也支持在面板内切换为「点按 Tab 开关」。空闲时 CPU 占用接近 0%。
- **五类高对比度矢量图标**（不同形状 + 不同配色 + 暗色描边，亮暗地形均可一眼分辨）：
  - **玩家出生点 (`spawn`)**：赤红准星圆徽（密集出生点带外圈警示）
  - **工作台 / 蓝图 / 枪油 (`workbench`)**：天蓝工作台方徽
  - **收银机 / 金收银机 (`cash_register`)**：鎏金 `$` 菱徽（金收银机候选带外圈高亮）
  - **瞭望塔 / 狩猎塔 (`watchtower`)**：翠绿哨塔三角徽
  - **补给点 / 密闭点位 / 军械库 (`cache`)**：紫罗兰十字六边形徽（军械库/中央密闭点带高亮外圈）
- **四张地图全覆盖**：
  - `F1` — 静水河口（Stillwater Bayou）
  - `F2` — 劳森三角洲（Lawson Delta）
  - `F3` — 德萨尔（DeSalle）
  - `F4` — 玛门峡谷（Mammon's Gulch）
- **自动识别 + 手动切换双支持**：
  - 基于 16×16 降采样 RGB + 亮度归一化互相关（NCC）指纹匹配，对显示器亮度/HDR/伽马变化鲁棒。
  - 在任意地图长按 `Tab` 时按一次 `F6`，即可一键采集当前屏幕的纯净地图指纹并写入 JSON；后续进入对局按住 `Tab` 将自动切换对应地图。
- **内置可视化位置校准 & 点位编辑器 (`F8`)**：
  - 支持直接拖拽黄色地图框与四个角点对齐游戏内 Tab 地图，内置 `16:9` / `16:10` / `21:9` 预设及 4×4 据点参考网格。
  - 支持左键选择/拖拽点位、`Shift+左键`（或添加模式）新增点位、右键删除点位、`Ctrl+Z` 撤销，修改实时保存到 `data/maps/*.json`。
  - 支持在 `data/backgrounds/<map_slug>.png` 放入地图截图进行离线精准打点，并一键从底图生成自动识别指纹。

---

## 快捷键一览

| 快捷键 | 功能 |
| :--- | :--- |
| `Tab`（长按） | 显示/隐藏点位覆盖层（可在设置中改为点按切换） |
| `F1` / `F2` / `F3` / `F4` | 手动切换地图：静水河口 / 劳森三角洲 / 德萨尔 / 玛门峡谷 |
| `F5` | 快速循环筛选（全部点位 → 出生点+收银机 → 仅出生点） |
| `F6` | 采集当前地图屏幕指纹（建议在局内按住 `Tab` 打开地图时按一次） |
| `F7` | 开启 / 关闭自动识别当前地图 |
| `F8` | 进入 / 退出 **可视化校准与点位编辑模式** |
| `F9` | 锁定覆盖层常显 / 恢复 `Tab` 触发 |
| `End` | 安全退出程序 |

---

## 快速上手（Windows）

1. 将《猎杀对决》显示模式设置为 **无边框窗口化（Borderless Windowed）**。
2. 双击运行 `hmap.exe`（首次启动若未携带 `data/` 目录，程序会自动释放默认 `config.json` 与四张地图的 `data/maps/*.json`）。
   - 默认启动后会直接弹出校准与设置悬浮窗；按 `F8`（或点击窗口底部的「返回穿透覆盖」）即可切入游戏内长按 `Tab` 穿透显示模式。
   - 如需启动时直接进入静默覆盖模式，可带参数运行 `hmap.exe --overlay`。
3. **5 秒位置校准**：
   - 进入训练靶场或对局，按住 `Tab` 打开地图后按 `F8` 进入编辑模式。
   - 切到「位置校准」页，选择屏幕比例预设并微调黄色方框，让 16 个据点参考网格与游戏内地图完美重合。
   - 点击「保存配置与点位」，再按 `F8` 回到游戏穿透覆盖模式。
4. **开启全自动识图（可选）**：
   - 分别在四张地图内按住 `Tab` 打开地图，先用 `F1`~`F4` 切到对应地图，再按一下 `F6` 采集一次指纹即可（每张图只需采一次，永久保存）。

---

## 本地编译与构建

### Windows 原生编译

```bash
cargo build --release
```

产物位于 `target/release/hmap.exe`（配合 `config.json` 与 `data/` 目录使用，或直接单文件运行自动释放默认数据）。

### GitHub Actions 自动编译 Windows Release

仓库内置 [.github/workflows/build-windows.yml](.github/workflows/build-windows.yml)，推送到 `main` 分支或手动触发 workflow 后，会自动在 `windows-latest` 上编译 `hmap.exe` 并打包 `HMap-windows-x64.zip` 作为构建产物供直接下载。

---

## 点位 JSON 数据格式

每张地图的数据保存在 `data/maps/<slug>.json`，采用归一化坐标（`x: 0.0~1.0` 从西到东，`y: 0.0~1.0` 从北到南），自动适配 1080p / 2K / 4K / 带鱼屏：

```json
{
  "id": "stillwater_bayou",
  "name": "Stillwater Bayou",
  "name_zh": "静水河口",
  "version": 1,
  "compounds": [
    { "name": "Davant Ranch", "name_zh": "达旺牧场", "x": 0.36, "y": 0.85 }
  ],
  "markers": [
    {
      "id": "sb_sp_13",
      "kind": "spawn",
      "x": 0.43,
      "y": 0.96,
      "label": "达旺东南出生点",
      "compound": "Davant Ranch",
      "note": "高密度出生点，开局注意右侧",
      "priority": true
    }
  ],
  "fingerprints": []
}
```

支持的 `kind` 值：`spawn`、`workbench`、`cash_register`、`watchtower`、`cache`。