# goomer

一个用 Rust 编写的轻量级 **Wayland + GNOME** 屏幕放大工具，灵感来自 [tsoding/boomer](https://github.com/tsoding/boomer)。

`goomer` 捕获当前屏幕画面后，通过原生 Wayland 窗口与 EGL/OpenGL 着色器实现丝滑的惯性缩放、拖拽平移、手电筒聚光灯以及实时像素网格观察，专为 GNOME Wayland（同样兼容常见 wlroots 合成器）优化。

## 特性

- **原生 GNOME Wayland 支持**：通过 D-Bus 调用 `org.freedesktop.portal.Screenshot`（XDG Desktop Portal）获取屏幕截图，无需 XWayland；同时保留 `org.gnome.Shell.Screenshot`、`grim`（wlroots）以及 `--image <PATH>` 本地图片加载支持。
- **GPU 加速渲染**：基于 `khronos-egl` + `wayland-egl` + OpenGL 3.3 Core（自动回退到 OpenGL ES 3.0），`eglSwapInterval(0)` 搭配 `wl_surface.frame()` 帧同步，静止时 0% CPU 占用。
- **HiDPI 与分数缩放**：支持 `wp_viewporter` + `wp_fractional_scale_v1`，在 125%、150%、200% 等缩放比例下保持清晰锐利。
- **boomer 风格物理手感和快捷键**：以鼠标光标为中心的指数缩放、惯性拖拽、水平镜像、手电筒渐显/半径调节。
- **动态过滤切换**：放大倍数 ≥ 2× 时自动切换为邻近像素过滤（`GL_NEAREST`）方便查看像素细节，也可按 `n` 键手动切换自动/邻近/线性过滤。
- **自定义片段着色器与热重载**：支持 `--shader` 传入自定义 GLSL 着色器，并可通过 `Ctrl + R` 实时热重载。

## 构建与安装

### 系统依赖

需要安装 Rust 工具链以及 Wayland、EGL、OpenGL 开发库：

- **Fedora**：
  ```bash
  sudo dnf install rust cargo wayland-devel mesa-libEGL-devel mesa-libGL-devel dbus-devel
  ```
- **Ubuntu / Debian**：
  ```bash
  sudo apt install rustc cargo libwayland-dev libegl-dev libgl-dev libdbus-1-dev pkg-config
  ```
- **Arch Linux**：
  ```bash
  sudo pacman -S rust wayland libglvnd dbus
  ```

### 编译安装

```bash
cargo build --release
cargo install --path .
```

## 快捷键与鼠标操作

| 操作 / 按键 | 说明 |
| :--- | :--- |
| **滚轮 / `=` / `-` / 小键盘 `+` `-`** | 以鼠标光标为中心平滑放大 / 缩小 |
| **鼠标左键拖拽** | 平移画面（松开后带惯性滑动） |
| **方向键 (`↑` `↓` `←` `→`)** | 键盘微调平移 |
| **鼠标中键 / `0`** | 重置缩放、位置、镜像与手电筒默认半径 |
| **`f`** | 开关手电筒（聚光灯）模式 |
| **`Ctrl + 滚轮`** | 平滑调整手电筒聚光灯半径 |
| **`m`** | 水平镜像翻转画面 |
| **`n`** | 循环切换纹理过滤模式（自动 → 邻近像素 → 线性平滑） |
| **`r`** | 重新加载配置文件 |
| **`Ctrl + r`** | 热重载自定义片段着色器 |
| **`q` / `Esc`** | 退出程序 |

## 命令行参数

```text
goomer [OPTIONS]
```

- `-c, --config <PATH>`：指定配置文件路径（默认 `~/.config/goomer/config`）
- `--new-config`：生成默认配置文件并退出
- `-i, --interactive`：通过 Portal 打开 GNOME 交互式截图选择器
- `--backend <auto|portal|gnome-shell|grim>`：指定截图后端（默认 `auto`）
- `--image <PATH>`：直接加载本地图片文件（PNG/JPEG/BMP/PPM）而不截屏
- `--shader <PATH>`：加载自定义 GLSL 片段着色器（示例见 [examples/grayscale.frag](examples/grayscale.frag)）
- `--delay <MS>`：截图前延迟毫秒数（例如打开菜单后再截取）
- `--output <NAME>`：全屏时优先使用指定的 Wayland 显示器名称（如 `DP-1`、`eDP-1`）
- `--windowed`：以普通窗口模式打开而非全屏
- `--keep-screenshot`：保留 Portal/GNOME 返回的临时截图文件
- `-v, --verbose`：输出详细调试日志到 stderr

## 配置文件

运行以下命令生成默认配置文件：

```bash
goomer --new-config
```

默认配置路径为 `$XDG_CONFIG_HOME/goomer/config`（通常为 `~/.config/goomer/config`），采用与 `boomer` 兼容的 `key = value` 格式：

```ini
min_scale = 0.5
max_scale = 64.0
scroll_speed = 1.5
drag_friction = 6.0
scale_friction = 6.0
flashlight_radius = 200.0
flashlight_shadow = 0.8
flashlight_softness = 0.15
pixelated_zoom = true
```

## GNOME Wayland 使用提示

### 1. 绑定全局快捷键（推荐）

在 **GNOME 设置 → 键盘 → 键盘快捷键 → 自定义快捷键** 中新增一条快捷键：

- **名称**：`goomer 屏幕放大`
- **命令**：`goomer`（如未将 `~/.cargo/bin` 加入桌面环境 `PATH`，请填写完整路径如 `/home/<用户名>/.cargo/bin/goomer`）
- **快捷键**：例如 `Super + Z`

### 2. 截图权限弹窗与 PermissionStore 重置

现代 GNOME Wayland 出于安全限制，非沙盒/外部程序初次请求静默截图（`interactive = false`）时，XDG Desktop Portal 可能会拒绝请求或记录拒绝状态。

- 如果遇到权限被拒绝的提示，可以临时使用 `goomer -i`（调用 GNOME 原生交互式截图确认）；
- 若此前误点了拒绝或希望清除权限缓存，可执行以下命令重置 GNOME Screenshot PermissionStore：
  ```bash
  dbus-send --session --print-reply=literal \
    --dest=org.freedesktop.impl.portal.PermissionStore \
    /org/freedesktop/impl/portal/PermissionStore \
    org.freedesktop.impl.portal.PermissionStore.DeletePermission \
    string:'screenshot' string:'screenshot' string:''
  ```

## 自定义片段着色器

`goomer` 会向片段着色器传入以下 Uniform 变量，可参考 [examples/grayscale.frag](examples/grayscale.frag) 编写自定义视觉效果：

- `u_tex` (`sampler2D`)：屏幕纹理
- `u_resolution` (`vec2`)：窗口物理像素分辨率
- `u_image_size` (`vec2`)：截图纹理尺寸
- `u_camera_pos` (`vec2`)：相机偏移（图像像素）
- `u_camera_scale` (`float`)：当前有效缩放倍数
- `u_mirror` (`float`)：`1.0` 或 `-1.0`
- `u_mouse` (`vec2`)：鼠标物理像素坐标（左上角为原点）
- `u_fl_shadow` (`float`)：当前手电筒阴影强度
- `u_fl_radius` (`float`)：当前手电筒物理像素半径
- `u_fl_softness` (`float`)：边缘柔和度
- `u_time` (`float`)：运行时间（秒）
