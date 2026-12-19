# KeyMouse Rust

KeyMouse 的 Rust 重构版（无外部 crate，图标与版本资源内嵌）。

版本：**v1.0.0**

## 功能

### 核心

- 读取 `config.ini`（`[Keybindings]`、`[Settings]` 等）
- 全局低级键盘钩子 `WH_KEYBOARD_LL`
- `Alt+A` 切换控制模式
- `I/J/K/L` 按住持续移动鼠标
- `Shift` 慢速、`CapsLock` 超慢速
- `U/O/Space` 左/右键点击，`N` 粘性左键，`M` 中键点击
- `Q` 模式内切换，`Esc` 关闭控制模式
- `SendInput` 注入鼠标与键盘事件

### 单实例与自启

- Windows Mutex 单实例锁
- 管理员自提权（`run_as_admin = true`）
- HKCU Run 自启：`autostart`、`--enable-autostart`、`--disable-autostart`、`--autostart-status`

### 托盘与区域选择

- 动态托盘图标与提示文本：
  - `KeyMouse - NORMAL 模式`（灰色圆形图标）
  - `KeyMouse - MOUSE_CONTROL 模式`（绿色方块图标）
- 托盘右键菜单：切换控制模式、开机自启、配置...、直接编辑 config.ini、退出
- `F` 键九宫格区域选择：透明置顶覆盖当前显示器，`1`–`9` 跳格，`Esc` 取消

### 分页配置 GUI

- 原生 Win32 配置窗口「KeyMouse 设置」（`--config` 或托盘「配置...」）
- **键位设置**：15 项按键绑定，支持点击「设置」后直接按键捕获
- **按键映射**：源按键 / 目标宏 / 备注，支持添加、删除、捕获
- **通用设置**：系统集成（开机自启、管理员启动、启动通知）、鼠标速度、平滑滚动、性能延迟、日志设置
- 支持直接输入 `'`、`/`、`;`、`f9`、`f10`、`<ctrl>+c` 等按键与组合键
- 底部按钮：恢复默认、保存为默认、保存设置

### 命令宏模式（H）

- `H` 进入命令模式，按 `[CommandModeMacros]` 中配置的宏键执行 `SEND_KEYS:<mod>+key`
- 支持 `<ctrl>`、`<alt>`、`<shift>`、`<win>` 修饰键及 `<f4>`、`<f11>` 等按键名
- 执行后自动返回控制模式；`Esc` 取消；未绑定键被拦截

### 平滑滚动

- `[SmoothScrolling]`：`initial_velocity`、`max_velocity`、`acceleration`、`pixels_per_scroll`
- 按住 `'` / `/` 持续加速滚动，松开立即停止

### 日志与进程守护

- 按 `[Logging]` 写入 `logs/main.log`、`logs/error.log` 并轮转
- 默认进程作为 supervisor 监控 `--worker` 子进程，异常退出自动重启
- Job Object `KILL_ON_JOB_CLOSE` 绑定子进程生命周期
- 空闲时自动回收工作集内存

## 安装

使用发布页的安装包：

```text
KeyMouse-v1.0.0-Setup.exe
```

安装后可从开始菜单或桌面快捷方式启动。程序需要管理员权限（默认自动请求提权）。

## 构建

需要 Windows、Rust MSVC 工具链，以及 Windows SDK 的 `rc.exe`（用于嵌入图标和版本资源）。

```powershell
cargo build --release --offline
.\target\release\keymouse_rust.exe
```

制作安装包（需要 Inno Setup 6）：

```powershell
& "C:\DevTools\InnoSetup\ISCC.exe" installer\KeyMouse.iss
```

输出位于 `dist\KeyMouse-v1.0.0-Setup.exe`。

## 命令行参数

- `--config`：打开配置 GUI
- `--check`：检查配置加载，不安装钩子
- `--enable-autostart` / `--disable-autostart` / `--autostart-status`：自启管理
- `--worker`：由 supervisor 内部使用，不建议手动运行

## 配置说明

主配置文件为程序目录下的 `config.ini`，首次运行自动使用默认配置。
