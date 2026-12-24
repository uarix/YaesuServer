# Linux 快速开始

## Debian 和 Ubuntu 安装版

在下载目录执行 `sudo apt install ./YaesuServer-Linux-arm64.deb`，x86_64 机器使用 `sudo apt install ./YaesuServer-Linux-x64.deb`。从应用菜单启动，或运行 `YaesuServer --cli` 和 `RadioService run`。配置默认在 ~/.config/yaesu-server，支持 XDG_CONFIG_HOME。卸载前请关闭登录自启动并退出程序，然后运行 `sudo apt remove yaesu-server`。卸载保留个人配置。

## 便携版

在可写目录中解压，保留 locales 和 libft4222.so 与程序的相对位置。x86_64 用 Linux-x64，aarch64 用 Linux-arm64。需要 64 位 glibc 系统。推荐 Debian 12 或同代发行版。

Debian 12 的后台依赖可用 sudo apt install libasound2 libstdc++6 安装。终端向导无需安装 GTK、X11、Wayland 或托盘服务。首次选择音频设备时需要同目录的 RadioService 及其后台依赖。图形界面需要 Wayland 或 X11 桌面和 libxkbcommon0。其他发行版请安装等效运行库。
KDE Plasma 通过会话 D-Bus 的 StatusNotifierItem 提供托盘。左键打开设置，菜单可查看状态、打开设置或退出。托盘不可用时保留设置窗口，此时关闭窗口会退出程序。无显示环境时直接运行 ./YaesuServer 也会进入终端向导。

先用 ldd ./RadioService 和 ldd ./YaesuServer 检查缺库。仅使用独立后台无需安装桌面组件。

- 图形桌面启动 ./YaesuServer --tray
- 终端设置 ./YaesuServer --cli
- 检查配置 ./RadioService validate
- 启动后台 ./RadioService run
- 模拟测试 ./RadioService demo
- 检查 FT4222 ./RadioService probe（请先退出使用该设备的服务）

已随包提供 FTDI libft4222.so 1.4.4.232，内含 D2XX。无需另装 libftd2xx.so。若无权限，使用 lsusb 核对设备（FTDI 默认 0403:601c），请管理员为对应设备配置 udev 权限。CAT 串口还需当前用户拥有串口访问权限。不要以 root 长期运行桌面程序。

