# Yaesu Server

用 Rust 实现的 SCU-LAN10 兼容服务。支持 CAT、双向音频、FT-710 内置频谱和 BG6HFD 外置 ACC 转接卡。

[使用说明](docs/guide.md) · [Linux 安装](docs/linux.md) · [构建与发版](docs/release.md)

## 运行

Windows 可运行 Setup.exe，Debian 和 Ubuntu 可安装对应架构的 deb。便携版请解压到可写目录。打开 `YaesuServer` 配置设备、网络和账号，或用 `YaesuServer --cli` 进入终端向导。独立后台用 `RadioService run` 启动。Windows 下可执行文件带 .exe 后缀。

安装版按用户保存配置，便携版保存在程序旁的 server.conf。请在可信网络或 VPN 中使用。发布包不包含用户配置。

## 项目结构

| 目录 | 内容 |
| --- | --- |
| src | RadioService 后台及两端共用的账号、语言、网络和状态模块 |
| desktop/src | YaesuServer 入口、终端向导、设置与托盘 |
| desktop/ui、desktop/assets | Slint 视图与图标 |
| desktop/vendor | 带按需字形绘制补丁的 Slint 核心 |
| locales | 英语、日语、简体中文和繁体中文 JSON |
| drivers | 已按平台分类的 FTDI 运行库与校验清单 |
| scripts、tests | 构建、归档、协议回环验证 |
| docs | 用户指南和发布说明 |
| .cnb.yml | CNB Windows x64、Linux x64 和 ARM64 构建与标签发版 |
| .github/workflows | GitHub Actions 发布流程 |

本地的 bin、dist、target、.local 和 .refs 不进入版本库。

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
