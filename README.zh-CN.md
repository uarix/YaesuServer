# Yaesu Server

[English](README.md) | **简体中文** | [日本語](README.ja.md)

Yaesu Server 是 Yaesu SCU-LAN10 协议服务端的独立 Rust 实现。它通过 CAT 串口、USB 音频和频谱接口连接真实电台，然后向官方和第三方客户端提供兼容 SCU-LAN10 的 UDP 服务。服务端可运行在 Windows、Linux，或树莓派等廉价 64 位 ARM 单板计算机上。

![Yaesu Server 设置界面](docs/imgs/windows.png)

## 项目意义

SCU-LAN10 生态可以让你远程操作 Yaesu 电台，但原有方案无法充分利用现有硬件。本项目提供一个轻量、跨平台的软件服务端实现，可以运行在从廉价 SoC、树莓派到 Windows 或 Linux 电脑等现有硬件上，同时兼容现有的 SCU-LAN10 客户端。

主要特性：

- 提供兼容 SCU-LAN10 的控制、CAT、双向音频和频谱通道。
- 通过串口连接 CAT，通过主机声卡收发音频，并提供频谱数据。
- 支持 FT-710 内置频谱接口，以及 FTDX10 / FTDX101 系列使用的 BG6HFD 外置 ACC 转接卡。
- 多客户端共享一台电台，同一时间只有一个会话能取得发射权；断线、音频超时或输出设备故障时会撤销发射许可。
- 使用 Argon2id 哈希保存密码，提供图形设置 / 托盘、终端向导和无界面的 `RadioService` 模式。
- 提供 Windows x64、Linux x64 和 Linux ARM64 安装包，界面支持英语、日语、简体中文和繁体中文。

## 支持的电台与频谱

| 电台 | 频谱来源 | 说明 |
| --- | --- | --- |
| FT-710 | 内置频谱，经 FT4222 USB | 请在电台设置菜单中开启 **SCU-LAN10** 选项。Windows 安装器会按需提示安装 FTDI 驱动；便携版用户需要自行安装 FTDI CDM 驱动。 |
| FTDX10 / FTDX101 系列 | BG6HFD 外置 ACC 转接卡（SPI 转 USB） | 需要 [FTDX10_WF_HUB](https://github.com/SLTPLAN/FTDX10_WF_HUB) 说明中的转接小板。当前版本尚未在 FTDX101 系列实机上验证。 |
| 其他 Yaesu 电台 | 关闭 | 仍可使用 CAT 和 USB 音频，频谱设为 `scope=off`。 |

**CAT 串口：请选择电台的 Enhanced 端口，而不是 Standard 端口。** 波特率需要与电台设置一致。

**FT-710 频谱：** 请在电台设置菜单中开启 **SCU-LAN10** 选项，内置频谱数据才可用。

**FTDX10 / FTDX101 频谱：** 按 [FTDX10_WF_HUB](https://github.com/SLTPLAN/FTDX10_WF_HUB) 的说明，将 BG6HFD 制作的 SPI 转 USB 转接小板连接到电台 ACC 和电脑 USB。在服务端选择“BG6HFD 外置 ACC 转接卡”，刷新设备后选择转接板的串口，**不要与 CAT 共用同一条串口**。板卡串口固定为 115200，电台心跳由转接板固件处理。终端向导中频谱来源选择 2；配置文件对应 `scope=hub`，并另起一行写 `hub_port=COM8`（换成实际端口）。本版支持 USB CDC，FTDX101 系列实机尚未验证。

## 客户端软件

本服务端可与以下客户端配合使用（这些软件均为独立项目）：

- **Yaesu 官方 SCU-LAN10 客户端**：用于 SSB 通联。官方客户端安装包位于 `SCU-LAN10_Firmware_Software.zip` 中。相关资料可参考 [QST in Depth: Yaesu SCU-LAN10](https://www.arrl.org/files/file/QST%20Binaries/2021%20QST/05%20May%202021/QST%20in%20Depth%20-%20May%202021%20issue%20-%20Yaesu%20SCU-LAN10.pdf)。
- **TX-5DR**（[https://tx5dr.com/](https://tx5dr.com/)）：支持 FT8、FT4、RTTY 等数字模式，以及 SSB、SSTV 等模拟模式的全模式通联。对客户端实现感兴趣的朋友，可以参考我提交给 TX-5DR 的 SCU-LAN10 客户端 PR：[commit b1ecdd12](https://github.com/boybook/tx-5dr/commit/b1ecdd120dfe169bff00c2142ed38d8baf82e138)。
- **Android**：[SCU-LAN FTDX10](https://play.google.com/store/apps/details?id=com.michele.sculanftdx10) 等第三方 App。
- **Apple**：[FT Control for Yaesu](https://ham-radio-apps.com/ft-control-for-yaesu/)。

SCU-LAN10 协议本身没有传输加密，请只在可信局域网或 VPN 中使用本服务端。

本项目与 Yaesu 没有任何关系，也未获其认可或背书；与上述任何客户端软件也没有关联。

## 下载

已编译的发布包发布在：

**https://cnb.cool/cnb-org/YaesuServer/-/releases**

发布附件包括：

- `YaesuServer-Windows-x64-Setup.exe` 和 `YaesuServer-Windows-x64.zip`
- `YaesuServer-Linux-x64.tar.gz` 和 `YaesuServer-Linux-x64.deb`
- `YaesuServer-Linux-arm64.tar.gz` 和 `YaesuServer-Linux-arm64.deb`
- `SHA256SUMS.txt`

## 快速开始

1. 从上方发布页面下载对应平台的包。
2. 安装或解压：
   - **Windows**：运行 `Setup.exe`，或把便携版 ZIP 解压到可写目录。图形程序为 `YaesuServer.exe`，后台服务为 `RadioService.exe`。
   - **Linux（Debian / Ubuntu）**：执行 `sudo apt install ./YaesuServer-Linux-x64.deb`（ARM64 使用 `YaesuServer-Linux-arm64.deb`），或把 tar.gz 解压到可写目录。请保持 `locales` 和 `libft4222.so` 与可执行文件的相对位置。需要 64 位 glibc 系统，推荐 Debian 12 或同代发行版。
3. 启动服务端：
   - **图形设置 / 托盘**：`YaesuServer`（Windows 下为 `YaesuServer.exe`）。
   - **终端向导**：`YaesuServer --cli`。
   - **无界面后台**：`RadioService run`（Windows 下为 `RadioService.exe run`）。树莓派等单板机建议用 systemd 托管，无需桌面环境。
4. 在向导或设置界面中选择 CAT 串口与波特率、收发音声卡和频谱来源；选择监听网卡或填写 IP 地址；创建登录账号。用户名为 4–32 位，密码为 10–32 位，只能使用允许的半角字符。保存并启动。
5. 在客户端中填写服务端 IP。默认 UDP 端口如下：

   | 通道 | 默认端口 |
   | --- | ---: |
   | 控制 | 50000 |
   | CAT | 50001 |
   | 音频 | 50002 |
   | 频谱 | 50003 |

   四个端口必须互不重复，且都在 49990–50009 范围内。

6. 跨网络使用时请通过 VPN，或按需转发这四个 UDP 端口。不要把服务直接暴露在公网而不加保护。

配置文件位置：

- Windows 安装版：`%APPDATA%\yaesu-server`
- Linux 安装版：`$XDG_CONFIG_HOME/yaesu-server`（默认 `~/.config/yaesu-server`）
- 便携版：可执行文件旁的 `server.conf`

开启日志后，日志位于配置目录下的 `logs` 目录。发布包不包含用户配置。

### 电台设置检查清单

- CAT 选择 **Enhanced** 端口。
- FT-710 频谱：在电台设置菜单中开启 **SCU-LAN10**。
- FTDX10 / FTDX101 频谱：连接 BG6HFD SPI 转 USB 转接小板，设置 `scope=hub`，并让 `hub_port` 与 CAT 端口不同。
- 请同时配置电台自身的发射超时保护。串口阻塞或主机崩溃时，仅靠软件无法保证立即停止发射。

## 命令行工具

```powershell
YaesuServer.exe                    # 图形界面配置并启动
YaesuServer.exe --cli              # 终端配置向导
RadioService.exe devices           # 列出串口和音频设备
RadioService.exe validate          # 校验已保存配置
RadioService.exe run               # 启动后台服务
RadioService.exe demo --debug      # 无硬件模拟电台（demo / demo-radio，test / test-radio）
RadioService.exe offline           # 离线检查频谱帧
RadioService.exe probe             # 检查 FT4222 频谱设备
```

Linux 和 macOS 去掉 `.exe` 后缀。`RadioService run` 还支持 `--config PATH`、`--no-config`、`--ip`、`--interfaces`、`--scope`、`--cat`、`--baud`、`--input`、`--output`、端口参数和日志参数；完整列表见 `RadioService --help`。`RadioService run --no-config --user NAME --password-stdin` 可创建临时无配置实例，密码从标准输入管道传入；不要把明文密码写在命令行中。使用 `demo` 前请先退出默认托盘实例，避免占用同一 UDP 端口。

## 构建与发布

CNB 流水线负责编译发布，地址为：

**https://cnb.cool/cnb-org/YaesuServer/-/releases**

- 推送到 `main` 会构建并验证 Linux x64、Linux ARM64 和 Windows x64，并将 Windows ZIP 和 Setup.exe 作为提交附件上传。
- 推送版本标签（如 `v0.2.0`）会构建并验证全部六个包，生成 `SHA256SUMS.txt`，创建 Release 并上传六个包及校验文件。
- 仓库还提供 GitHub Actions 发布流程作为备选。

本地构建需要 Rust 1.93.1 和 Python 3.10 及以上。Windows 需要 Visual Studio 2022 C++ 工具和 Windows SDK；Linux 需要工作流中列出的原生开发库。完整构建、驱动和发布说明见 [docs/release.md](docs/release.md)。

## 项目结构

| 目录 | 内容 |
| --- | --- |
| `src` | `RadioService` 后台及两端共用的账号、语言、网络和状态模块 |
| `desktop/src` | `YaesuServer` 入口、终端向导、设置与托盘 |
| `desktop/ui`、`desktop/assets` | Slint 视图与图标 |
| `desktop/vendor` | 带按需字形绘制补丁的 Slint 核心 |
| `locales` | 英语、日语、简体中文和繁体中文 JSON |
| `drivers` | 已按平台分类的 FTDI 运行库与校验清单 |
| `scripts`、`tests` | 构建、打包和协议回环验证 |
| `docs` | 用户指南、Linux 说明、截图和发布说明 |
| `.cnb.yml` | CNB Windows x64、Linux x64 和 ARM64 构建与标签发版 |
| `.github/workflows` | GitHub Actions 发布流程 |

## 详细文档

- [使用说明](docs/guide.md)
- [Linux 安装](docs/linux.md)
- [构建与发版](docs/release.md)

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)