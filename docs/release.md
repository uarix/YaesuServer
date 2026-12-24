# 构建与发版

## GitHub Actions

把项目根目录作为仓库根目录。提交两个 Cargo.lock、desktop/vendor、drivers、语言文件和工作流。需要启用 Actions，并允许发布任务使用 contents 写权限。

1. 首次建议在默认分支的 Actions → Release → Run workflow 手动试跑。三个构建任务各自生成一个可下载的 artifact。
2. 在 GitHub Releases 中创建并发布版本。正式版和预发布版的 published 事件都会触发。单独推送标签或保存草稿不会触发。
3. 三个目标都通过测试和打包后，publish 任务上传 Windows x64 ZIP、Linux x64 和 ARM64 tar.gz，对应的 EXE 和两个 deb 安装包，以及 SHA256SUMS.txt。同名附件在重跑时会被覆盖。可在下载目录执行 sha256sum -c SHA256SUMS.txt。

使用 Windows Server 2022 和 Ubuntu 22.04 的 x64、原生 ARM64 运行器。ARMv8 目标要求 64 位用户空间。若仓库没有 GitHub 托管 ARM64 运行器额度，需要将矩阵中的 ARM64 标签改成可用的 ARM64 Linux 运行器。发版后构建需要时间，Release 页面可能暂时只有源码。

## 本地构建

需要 Rust 1.93.1 和 Python 3.10 或以上。以下命令均从仓库根目录执行。

Windows x64 需 Visual Studio 2022 C++ 工具和 Windows SDK。在 PowerShell 中执行

~~~powershell
./scripts/build.ps1
python tests/loopback.py
python scripts/package.py windows-x64 bin
~~~

Linux 在对应架构安装工作流列出的开发库，执行

~~~sh
export CARGO_TARGET_DIR="$PWD/target"
cargo +1.93.1 test --locked --release
cargo +1.93.1 build --locked --release
cargo +1.93.1 build --locked --release --manifest-path desktop/Cargo.toml
YAESU_BIN=target/release python3 tests/loopback.py
python3 scripts/package.py linux-x64 target/release
~~~

ARM64 将最后一行的平台改为 linux-arm64。打包脚本仅使用 Python 标准库，默认写入 dist。测试前请关闭占用回环端口的实例。自动测试使用模拟设备，真实电台与桌面托盘需另行验证。

## 安装包

生成便携包后，Windows 使用 Inno Setup 6 和 PowerShell 7 执行 `./packaging/windows.ps1`。Linux 使用 dpkg-deb 和 binutils 执行 `sh packaging/deb.sh linux-arm64` 或 `sh packaging/deb.sh linux-x64`。版本取自根目录 Cargo.toml，发版前同步更新。说明和许可文件只保留在源代码仓库中。

## 驱动来源

Windows 使用 LibFT4222 1.4.8 的 amd64 DLL 和 CDM 2.12.36.20 的 amd64/FTD2XX64.dll，后者打包为 ftd2XX.dll。Linux 使用 LibFT4222 1.4.4.232 的 build-x86_64 和 build-arm-v8 动态库，已包含 D2XX。更新时核对官方来源、许可和架构，再更新 drivers/SHA256SUMS.txt。保留 FTDI 及 Slint 许可，公开分发前核对署名及第三方库分发条款。

Windows 安装器和应用的 D2XX 运行库统一使用 drivers/windows-x64 下的 CDM 2.12.36.20 Desktop WHQL 包。构建时校验原始 ZIP 的 SHA-256 和便携包中 x64 DLL 的一致性。按 ftdibus.inf 的 SourceDisksFiles.amd64 清单嵌入总线驱动，包括 Windows 兼容层需要的 i386/ftd2xx.dll。已有兼容驱动或静默安装时跳过提示。仅在用户同意后提权运行 PnPUtil。卸载保留共享驱动。

## CNB 云构建

推送到 main 会在 Linux x64 和 ARM64 原生节点分别运行 Rust 测试、桌面构建、无显示环境测试、UDP 回环及 deb 安装布局检查。推送版本标签前，请确认这两个任务通过。

发版时让根目录和 desktop 的 Cargo.toml 版本一致，再推送对应标签，例如 v0.2.0。标签流水线在 x64 节点完成原生测试和 ARM64 交叉编译，检查包架构后创建 CNB Release，上传两个架构的 tar.gz、deb 和 SHA256SUMS.txt。其他格式的标签会在版本检查时失败。Windows 安装包仍使用 GitHub Actions 或本地 Windows 构建流程。
