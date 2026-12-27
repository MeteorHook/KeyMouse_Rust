# 🖱️ KeyMouse Rust v1.0.4

> **专业键盘控制鼠标解决方案 — Rust 轻量化重构版**
>
> 本项目由 AI 完成重构，目标是在保留原版核心体验的基础上实现**轻量化**：无外部 crate 依赖、原生 Win32、单 exe、低内存占用。
>
> 原项目：[ZeroPointSix/MouseReplaced](https://github.com/ZeroPointSix/MouseReplaced)

[![Rust](https://img.shields.io/badge/Rust-1.80%2B-orange.svg)](https://www.rust-lang.org/)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-blue.svg)](https://www.microsoft.com/windows)
[![License](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
[![Version](https://img.shields.io/badge/version-v1.0.4-blue.svg)](../../releases)

**KeyMouse Rust** 是 [KeyMouse / MouseReplaced](https://github.com/ZeroPointSix/MouseReplaced) 的 Rust 重构版本。通过全局键盘钩子将键盘输入转换为鼠标移动、点击、滚动、区域定位和宏命令，适用于高强度使用键盘、希望减少鼠标操作打断的场景。

与原版 Python + cx_Freeze + 第三方库实现相比，本项目使用 Rust 标准库和 Windows API 直接实现，目标是尽可能降低安装体积、运行内存和待机占用。

## ✨ 为什么重构

| 项目 | 原版（Python） | Rust 重构版 |
|------|----------------|-------------|
| 运行依赖 | Python 运行时、pynput、pystray、cx_Freeze 等 | 无外部 crate，仅 Windows 系统 DLL |
| 发布体积 | 运行时目录 + 多个 DLL | 单个 exe 约 0.5 MB，安装包约 2.3 MB |
| 内存占用 | 原版说明约 50 MB RAM 起 | 专用内存约 1.5 MB，空闲自动回收工作集 |
| 配置界面 | Python GUI | 原生 Win32 分页配置窗口 |
| 键盘监听 | Python 钩子库 | 原生 `WH_KEYBOARD_LL` + `SendInput` |
| 进程守护 | 外部进程管理 | 内置 supervisor + worker + Job Object |

## ✨ 核心特性

### 🎯 精确控制

- **原生键盘钩子**：`WH_KEYBOARD_LL` 全局低级键盘钩子
- **物理步进移动**：`I/J/K/L` 按住持续移动，支持 Shift / CapsLock 降速
- **平滑滚动引擎**：滚动速度随按住时间加速，松开立即停止
- **Sticky 点击**：`N` 切换粘性左键，便于拖拽
- **完整鼠标动作**：左键、右键、中键、滚轮

### 🔄 智能模式切换

- **状态机管理**：普通模式 / 控制模式 / 命令模式 / 区域选择模式
- **全局热键**：`Alt+A` 随时切换控制模式
- **命令宏模式**：`H` 进入宏模式，支持 `SEND_KEYS:<ctrl>+c` 等键盘宏
- **区域选择**：`F` 呼出九宫格覆盖层，`1-9` 快速跳转，`Esc` 取消

### 🛡️ 稳定可靠

- **进程隔离**：supervisor 进程负责单实例与监控，worker 进程负责实际功能
- **守护重启**：worker 异常退出自动退避重启；托盘正常退出时一起退出
- **Job Object**：`KILL_ON_JOB_CLOSE` 绑定 worker 生命周期
- **日志轮转**：`logs/main.log`、`logs/error.log`、`logs/process_manager.log`

### 🎨 用户友好

- **动态托盘图标**：
  - `KeyMouse - NORMAL 模式`（灰色圆形图标）
  - `KeyMouse - MOUSE_CONTROL 模式`（绿色方块图标）
- **分页配置 GUI**：键位设置 / 按键映射 / 通用设置
- **按键捕获**：点击「设置」后直接按键即时绑定（`f9`、`apostrophe`、`<ctrl>+c` 等），再次点击「设置」提交
- **启动通知**：默认开启，可在通用设置关闭
- **开机自启**：HKCU Run 自启，可在托盘或配置 GUI 开关

## 🚀 快速开始

### 📋 系统要求

| 组件 | 要求 |
|------|------|
| **操作系统** | Windows 10 / 11 x64 |
| **权限** | 管理员权限（用于全局键盘钩子，程序会自动请求提权） |
| **运行时** | 无额外依赖，不需要安装 Python 或 .NET |

### 📦 下载安装（推荐）

1. 从 [GitHub Releases](../../releases) 下载最新的 `KeyMouse-v1.0.4-Setup.exe`
2. 双击安装，默认安装到当前用户 Program Files 目录（无需管理员安装权限）
3. 从开始菜单或桌面快捷方式启动 `KeyMouse`
4. 程序启动时会按配置自动请求管理员权限

### 🔧 从源码构建

需要 Rust MSVC 工具链、Windows SDK（提供 `rc.exe` 用于嵌入图标和版本资源）：

```powershell
git clone https://github.com/MeteorHook/KeyMouse_Rust.git
cd KeyMouse_Rust
cargo build --release --offline
.\target\release\keymouse_rust.exe
```

### 📦 制作安装包

需要 Inno Setup 6：

```powershell
& "<InnoSetup 安装目录>\ISCC.exe" installer\KeyMouse.iss
```

输出：

```text
dist\KeyMouse-v1.0.4-Setup.exe
```

## 🎮 使用指南

### 基本操作

#### 默认键位映射

| 功能 | 配置键名 | 默认按键 | 说明 |
|------|----------|----------|------|
| **向上移动** | `move_up` | `i` | 按住持续上移 |
| **向下移动** | `move_down` | `k` | 按住持续下移 |
| **向左移动** | `move_left` | `j` | 按住持续左移 |
| **向右移动** | `move_right` | `l` | 按住持续右移 |
| **向上滚动** | `scroll_up` | `'` | 按住平滑向上滚动 |
| **向下滚动** | `scroll_down` | `/` | 按住平滑向下滚动 |
| **左键点击** | `left_click` | `u` | 左键按下/抬起 |
| **右键点击** | `right_click` | `o` | 右键按下/抬起 |
| **中键点击** | `middle_click` | `space` | 中键按下/抬起 |
| **粘性左键** | `sticky_left_click` | `n` | 切换左键按住状态 |
| **内部切换** | `toggle_mode_internal` | `q` | 控制模式内切换普通/控制 |
| **全局热键** | `toggle_mode_hotkey` | `<alt>+a` | 任意窗口切换控制模式 |
| **区域选择** | `enter_region_select_mode` | `f` | 打开九宫格区域选择 |
| **命令模式** | `command_mode_toggle` | `h` | 进入宏命令模式 |
| **退出程序** | `exit_program` | `esc` | 退出控制模式 |

#### 速度调节

| 修饰键 | 效果 | 速度倍数 |
|--------|------|----------|
| **无** | 正常速度 | 1.0x |
| **Shift** | 慢速精确 | 0.5x |
| **CapsLock** | 超慢速 | 0.2x |

### 高级功能

#### 🎯 区域选择模式

1. 按 `f` 进入区域选择模式
2. 当前显示器显示 3×3 九宫格透明覆盖层
3. 按数字键 `1-9` 将鼠标移动到对应区域中心
4. 按 `Esc` 取消

#### 🔧 命令宏模式

1. 按 `h` 进入命令模式
2. 按 `[CommandModeMacros]` 中配置的宏键执行
3. 默认宏：`c/v/x/s/a/z` → Ctrl 组合，`t` → F11，`w` → Alt+F4
4. 执行后自动返回控制模式，`Esc` 取消

#### 🛠️ 配置 GUI

打开配置界面的方式：

1. 托盘右键 →「配置...」
2. 命令行：`keymouse_rust.exe --config`
3. 托盘右键 →「直接编辑 config.ini」

配置界面包含三个分页：

- **键位设置**：鼠标移动控制、鼠标点击控制、模式与系统，每项带「设置」按钮
- **按键映射**：源按键 / 目标宏 / 备注，支持添加、删除、记录按键
- **通用设置**：系统集成（开机自启、管理员启动、启动通知）、鼠标速度、平滑滚动、性能延迟、日志设置

底部按钮：恢复默认、保存为默认、保存设置。

#### ⌨️ 按键输入与捕获

- 点击「设置」开始捕获，按键即时显示并绑定（后按的覆盖先按的），再次点击「设置」以当前显示的按键提交
- 捕获专用输入框不支持手动键入文本，内容只能来自物理按键捕获
- `Esc` 与普通按键一样可直接捕获绑定
- 捕获中未按任何键再点「设置」（仍为占位符）会回退原绑定；焦点离开输入框超过 0.5 秒将自动取消捕获

## ⚙️ 配置说明

### 配置文件结构

配置文件为程序目录下的 `config.ini`：

```ini
[Keybindings]
move_up = i
move_down = k
move_left = j
move_right = l
scroll_up = apostrophe
scroll_down = slash
left_click = u
right_click = o
middle_click = space
sticky_left_click = n
toggle_mode_internal = q
enter_region_select_mode = f
toggle_mode_hotkey = <alt>+a
exit_program = esc
command_mode_toggle = h

[Settings]
mouse_move_speed = 16
mouse_speed_shift_multiplier = 0.5
mouse_speed_capslock_multiplier = 0.2
delay_per_step = 0.010
autostart = false
run_as_admin = true
startup_notification = true

[SmoothScrolling]
initial_velocity = 150.0
max_velocity = 1500.0
acceleration = 700.0
pixels_per_scroll = 120.0

[Logging]
log_level = INFO
log_file_path = logs/main.log
error_log_file = logs/error.log
log_max_size = 10485760
log_backup_count = 5

[CommandModeMacros]
c = SEND_KEYS:<ctrl>+c
v = SEND_KEYS:<ctrl>+v
x = SEND_KEYS:<ctrl>+x
s = SEND_KEYS:<ctrl>+s
a = SEND_KEYS:<ctrl>+a
z = SEND_KEYS:<ctrl>+z
t = SEND_KEYS:<f11>
w = SEND_KEYS:<alt>+<f4>

[CommandModeMacrosNotes]
c = 复制 (Ctrl+C)
```

### 配置项补充

- **键位绑定**：支持 `<ctrl>`、`<alt>`、`<shift>`、`<win>` 修饰键，也支持 `<ctrl>+c` 或 `ctrl+c`
- **功能键**：`f1`–`f24` 可直接输入，如 `f9`、`F10`
- **符号键**：支持规范名（`apostrophe`、`slash`）和原始符号（`'`、`/`）
- **平滑滚动**：`pixels_per_scroll` 控制每格滚动的像素阈值
- **日志**：支持日志级别、最大大小、备份数量，以及日志文件路径设置

## 🏗️ 项目架构

```text
KeyMouse_Rust/
├── src/
│   ├── main.rs          # 程序入口、键盘钩子、movement worker、启动流程
│   ├── logic.rs         # 模式状态机、动作分发、平滑滚动引擎
│   ├── config.rs        # config.ini 解析、组合键/符号/宏解析、配置回写
│   ├── config_gui.rs    # 分页 Win32 配置 GUI、自绘控件、按键捕获
│   ├── ui.rs            # 托盘图标/提示、动态图标生成、区域选择覆盖层
│   ├── supervisor.rs    # 守护进程、子进程重启、Job Object
│   ├── single_instance.rs # Mutex 单实例锁
│   ├── autostart.rs     # HKCU Run 开机自启
│   ├── logger.rs        # 日志与轮转
│   ├── win32.rs         # SendInput、窗口 API、工作集回收
│   └── lib.rs
├── assets/
│   └── keymouse.ico     # 应用图标
├── installer/
│   └── KeyMouse.iss     # Inno Setup 安装包脚本
├── app.rc               # 图标与版本资源
├── build.rs             # 资源编译并链接进 exe
├── config.ini           # 默认配置
└── Cargo.toml
```

### 架构说明

- **supervisor / worker 进程隔离**：主入口 `keymouse_rust.exe` 作为 supervisor 持锁并监控；通过 `--worker` 启动实际功能进程
- **无外部 crate**：所有 Win32 FFI、自绘控件、配置解析、日志均使用标准库实现
- **资源内嵌**：图标与版本信息通过 `rc.exe` 编译进 exe
- **低内存设计**：空闲时通过 `SetProcessWorkingSetSize` 回收工作集，配置窗口关闭后清理控件句柄与图标缓存

## 🐛 故障排除

### 程序无法启动

- 确认系统为 Windows 10/11 x64
- 检查 `logs/error.log` 和 `logs/main.log`
- 确认 `config.ini` 存在且格式正确

### 键盘无法控制鼠标

- 检查托盘图标提示是否为 `KeyMouse - MOUSE_CONTROL 模式`
- 按 `Alt+A` 或 `Q` 切换控制模式
- 检查 `config.ini` 中的键位绑定

### 键盘完全失灵

1. 按 `Ctrl+Alt+Del` 打开任务管理器
2. 结束 `keymouse_rust.exe` 进程（supervisor 会一并退出）
3. 如仍无效，重启计算机

### 滚动速度不合适

调整 `[SmoothScrolling]`：

```ini
initial_velocity = 100.0
max_velocity = 1000.0
acceleration = 500.0
```

### 下拉菜单/按键捕获不生效

- 确认使用最新 v1.0.4
- 配置窗口打开时会自动关闭控制模式，避免键盘输入被钩子拦截

### 安全须知

- 不要创建用于关闭程序的快捷键宏，避免控制模式无法退出
- 推荐通过托盘右键「退出」安全关闭程序
- `Esc` 默认绑定为退出控制模式，可通过配置 GUI 修改

## 📁 发布与命令行参数

### 发布包内容

```text
KeyMouse-v1.0.4-Setup.exe   # Windows 安装包
```

### 命令行参数

| 参数 | 说明 |
|------|------|
| `--config` | 打开配置 GUI |
| `--check` | 只检查配置加载，不安装钩子 |
| `--enable-autostart` | 启用 HKCU Run 开机自启 |
| `--disable-autostart` | 关闭开机自启 |
| `--autostart-status` | 查看自启状态 |
| `--worker` | supervisor 内部使用，不建议手动运行 |

## 📝 更新记录

### v1.0.4

- **新增**：区域选择模式在每区中心绘制数字徽标（空心描边圆 + 同色数字，①–⑨ 样式），随屏幕尺寸缩放
- **修复**：覆盖层改用 `UpdateLayeredWindow` 逐像素 alpha 渲染，根治与全屏游戏画面合成时出现的黑色方块残影
- **修复**：分层窗口在未设置内容前不派发 `WM_PAINT`，覆盖层显示改为主动绘制，避免区域选择模式黑屏无网格

### v1.0.3

- **新增**：按键映射页支持 12 行命令宏映射（原 10 行），移除「添加映射」按钮，布局优化（标签右对齐、间距统一按 DPI 缩放）
- **新增**：命令模式触发宏时屏幕显示备注 Toast（分层窗口逐像素 alpha 渲染）
- **新增**：按键占用校验——绑定已被占用的按键时弹窗选择交换绑定 / 清空对方 / 取消
- **新增**：空绑定支持——清空某项绑定并保存后重启，该项保持解绑状态而非回落默认
- **新增**：设置窗口有未保存修改时关闭弹三选弹窗（保存并重启 / 直接关闭 / 取消）；「保存设置」「保存为默认」成功后询问是否立即重启生效
- **修复**：「设置」按钮二次点击提交与回退的交互问题（焦点归还移至抬起事件、延迟取消改 500ms 去抖定时器，修复 Esc 捕获、空双击回退、切换分页取消）
- **修复**：独立设置进程关闭后残留僵尸进程

### v1.0.2

- **新增**：切换模式时屏幕左上角高亮显示当前模式 1 秒，颜色随模式变化——控制模式黄色、命令模式绿色、区域选择模式蓝色、普通模式银灰
- **新增**：托盘图标随模式变色（普通模式灰圆点、控制模式黄方块、命令模式绿方块、区域选择模式蓝方块）
- **修复**：模式提示框分层窗口残影（改为 `UpdateLayeredWindow` 逐像素 alpha 渲染，固定画布尺寸）
- **修复**：快速连续切换模式时提示内容丢失（hook/UI 线程快照传递 + 序号去重）

### v1.0.1

- **修复**：切换分页后输入框白底丢失（Tab 控件被点击提升到 Z 序顶端后重绘盖住页面控件）
- **修复**：切换分页后出现上一页文字残影（分组框不擦除内部背景）
- **修复**：输入框文字上方灰色阴影带（EDIT 背景画刷问题）
- **改进**：键位绑定显示为大写（`I` / `K` / `APOSTROPHE` / `<ALT>+A` 等），配置解析大小写不敏感
- **改进**：帮助说明三个标题（命令模式 / 区域选择模式 / 内部切换）加粗
- **改进**：底部操作按钮右移

### v1.0.0

- 首个正式版本：键盘控制鼠标、命令宏模式、区域选择、托盘 GUI、安装包

## 📄 许可证

本项目沿用原项目的 MIT 许可证，查看 [LICENSE](LICENSE) 文件了解详情。

## 🙏 致谢

- 原项目：[ZeroPointSix/MouseReplaced](https://github.com/ZeroPointSix/MouseReplaced)（KeyMouse）
- Rust 标准库与 Windows API
- Inno Setup 安装包制作工具

---

**KeyMouse Rust v1.0** — *由 AI 完成重构，让键盘控制鼠标更轻、更快、更稳定* 🚀

[⭐ Star 项目](../../stargazers) | [🐛 报告问题](../../issues) | [💡 功能建议](../../discussions)
