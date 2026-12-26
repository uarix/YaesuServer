# Yaesu Server

[English](README.md) | [简体中文](README.zh-CN.md) | **日本語**

Yaesu Server は、Yaesu SCU-LAN10 プロトコルのサーバー側を独立して実装した Rust 製ソフトウェアです。CAT シリアルポート、USB オーディオ、スペクトラム用インターフェースで実際の無線機に接続し、SCU-LAN10 互換の UDP エンドポイントを公式・サードパーティ製クライアントに提供します。Windows、Linux、または Raspberry Pi などの安価な 64 ビット ARM シングルボードコンピューターで動作します。

![Yaesu Server 設定画面](docs/imgs/windows.png)

## プロジェクトの意義

SCU-LAN10 の環境では無線機を遠隔操作できますが、従来の構成では既存のハードウェアを十分に活用できません。本プロジェクトは、安価な SoC や Raspberry Pi から Windows / Linux PC まで、お手元のハードウェア上で動作する軽量・クロスプラットフォームなサーバー実装を提供し、既存の SCU-LAN10 クライアントとの互換性を維持します。

主な機能：

- SCU-LAN10 互換の制御、CAT、双方向オーディオ、スペクトラムチャンネル。
- シリアルポート経由の CAT、ホストのサウンドデバイスによる送受信オーディオ、スペクトラムデータの配信。
- FT-710 の内蔵スペクトラムインターフェース、および FTDX10 / FTDX101 シリーズ向け BG6HFD 外付け ACC アダプターに対応。
- 複数クライアントで 1 台の無線機を共有可能。送信権は同時に 1 セッションのみに付与され、切断、オーディオタイムアウト、出力デバイス障害時に取り消されます。
- Argon2id によるパスワードハッシュ、GUI / トレイ、ターミナルウィザード、ヘッドレスな `RadioService` モード。
- Windows x64、Linux x64、Linux ARM64 向けパッケージ。UI は英語、日本語、簡体字中国語、繁体字中国語に対応。

## 対応無線機とスペクトラム

| 無線機 | スペクトラム入力 | 備考 |
| --- | --- | --- |
| FT-710 | FT4222 USB 経由の内蔵スペクトラム | 無線機の設定メニューで **SCU-LAN10** オプションを有効にしてください。Windows インストーラーは必要に応じて FTDI ドライバーのインストールを案内します。ポータブル版では FTDI CDM ドライバーを別途インストールしてください。 |
| FTDX10 / FTDX101 シリーズ | BG6HFD 外付け ACC アダプター（SPI→USB） | [FTDX10_WF_HUB](https://github.com/SLTPLAN/FTDX10_WF_HUB) で説明されている変換ボードが必要です。FTDX101 シリーズは本バージョンでは実機未検証です。 |
| その他の Yaesu 無線機 | 無効 | `scope=off` で CAT と USB オーディオは利用できます。 |

**CAT ポート：Standard ポートではなく、無線機の Enhanced COM ポートを選択してください。** ボーレートは無線機側の設定と一致させてください。

**FT-710 のスペクトラム：** 無線機の設定メニューで **SCU-LAN10** を有効にすると、内蔵スペクトラムデータを利用できます。

**FTDX10 / FTDX101 のスペクトラム：** [FTDX10_WF_HUB](https://github.com/SLTPLAN/FTDX10_WF_HUB) の説明に従い、BG6HFD 製の SPI→USB 変換アダプターボードを無線機の ACC と PC の USB に接続します。サーバー側で「BG6HFD external ACC adapter」を選択し、デバイスを更新してアダプターのシリアルポートを選びます。**CAT ポートと共用しないでください。** ボーレートは 115200 固定で、無線機のハートビートはアダプターのファームウェアが処理します。ターミナルウィザードではスペクトラムソースに 2 を選択します。設定ファイルでは `scope=hub` とし、別の行に `hub_port=COM8`（実際のポートに置き換え）を記述します。本バージョンは USB CDC に対応していますが、FTDX101 シリーズの実機では未検証です。

## クライアントソフトウェア

本サーバーは以下のクライアントと組み合わせて利用できます（いずれも独立したプロジェクトです）。

- **Yaesu 公式 SCU-LAN10 クライアント**：SSB 運用向け。公式クライアントのインストーラーは `SCU-LAN10_Firmware_Software.zip` に含まれています。参考資料として [QST in Depth: Yaesu SCU-LAN10](https://www.arrl.org/files/file/QST%20Binaries/2021%20QST/05%20May%202021/QST%20in%20Depth%20-%20May%202021%20issue%20-%20Yaesu%20SCU-LAN10.pdf) を参照してください。
- **TX-5DR**（[https://tx5dr.com/](https://tx5dr.com/)）：FT8、FT4、RTTY などのデジタルモード、SSB、SSTV などのアナログモードを含むオールモード運用に対応。クライアント側の実装に興味がある方は、私が TX-5DR に提出した SCU-LAN10 クライアントの PR を参照してください：[commit b1ecdd12](https://github.com/boybook/tx-5dr/commit/b1ecdd120dfe169bff00c2142ed38d8baf82e138)。
- **Android**：[SCU-LAN FTDX10](https://play.google.com/store/apps/details?id=com.michele.sculanftdx10) などのサードパーティ製アプリ。
- **Apple**：[FT Control for Yaesu](https://ham-radio-apps.com/ft-control-for-yaesu/)。

SCU-LAN10 プロトコル自体には通信暗号化がありません。信頼できる LAN または VPN 経由でのみ使用してください。

本プロジェクトは Yaesu とは一切関係がなく、Yaesu による承認や保証も受けていません。また、上記のクライアントソフトウェアとも関係ありません。

## ダウンロード

ビルド済みリリースは以下で公開しています：

**https://cnb.cool/cnb-org/YaesuServer/-/releases**

リリースには以下のファイルが含まれます：

- `YaesuServer-Windows-x64-Setup.exe`、`YaesuServer-Windows-x64.zip`
- `YaesuServer-Linux-x64.tar.gz`、`YaesuServer-Linux-x64.deb`
- `YaesuServer-Linux-arm64.tar.gz`、`YaesuServer-Linux-arm64.deb`
- `SHA256SUMS.txt`

## クイックスタート

1. 上記のリリースページからお使いのプラットフォーム向けパッケージをダウンロードします。
2. インストールまたは展開します：
   - **Windows**：`Setup.exe` を実行するか、ポータブル版 ZIP を書き込み可能なディレクトリに展開します。GUI は `YaesuServer.exe`、バックグラウンドサービスは `RadioService.exe` です。
   - **Linux（Debian / Ubuntu）**：`sudo apt install ./YaesuServer-Linux-x64.deb`（ARM64 では `YaesuServer-Linux-arm64.deb`）を実行するか、tar.gz を書き込み可能なディレクトリに展開します。`locales` と `libft4222.so` を実行ファイルと同じ相対位置に置いてください。64 ビット glibc 環境が必要で、Debian 12 または同等のディストリビューションを推奨します。
3. サーバーを起動します：
   - **GUI 設定 / トレイ**：`YaesuServer`（Windows では `YaesuServer.exe`）。
   - **ターミナルウィザード**：`YaesuServer --cli`。
   - **ヘッドレスサービス**：`RadioService run`（Windows では `RadioService.exe run`）。Raspberry Pi などの SBC では systemd で管理するのがおすすめです。デスクトップ環境は不要です。
4. ウィザードまたは設定画面で、CAT ポートとボーレート、受信・送信オーディオデバイス、スペクトラムソースを選択します。監視するネットワークインターフェースまたは IP アドレスを指定し、ログインユーザーを作成します。ユーザー名は 4～32 文字、パスワードは 10～32 文字で、許可された半角文字のみ使用できます。保存して起動します。
5. クライアントにサーバーの IP アドレスを設定します。既定の UDP ポートは以下のとおりです：

   | チャンネル | 既定ポート |
   | --- | ---: |
   | 制御 | 50000 |
   | CAT | 50001 |
   | オーディオ | 50002 |
   | スペクトラム | 50003 |

   4 つのポートは重複せず、49990～50009 の範囲内である必要があります。

6. ネットワーク越しに使う場合は VPN を利用するか、必要に応じて 4 つの UDP ポートを転送します。保護なしでインターネットに直接公開しないでください。

設定ファイルの場所：

- Windows インストール版：`%APPDATA%\yaesu-server`
- Linux インストール版：`$XDG_CONFIG_HOME/yaesu-server`（既定は `~/.config/yaesu-server`）
- ポータブル版：実行ファイルと同じディレクトリの `server.conf`

ログを有効にすると、設定ディレクトリ内の `logs` フォルダーに出力されます。リリースパッケージにユーザー設定は含まれません。

### 無線機側の設定チェックリスト

- CAT には **Enhanced** ポートを選択します。
- FT-710 のスペクトラム：無線機の設定メニューで **SCU-LAN10** を有効にします。
- FTDX10 / FTDX101 のスペクトラム：BG6HFD 製 SPI→USB アダプターボードを接続し、`scope=hub` を設定して、`hub_port` を CAT ポートと別にします。
- 無線機自身の送信タイムアウト保護も設定してください。シリアルポートの停止やホストのクラッシュ時、ソフトウェアだけでは送信の即時停止を保証できません。

## コマンドラインツール

```powershell
YaesuServer.exe                    # GUI で設定して起動
YaesuServer.exe --cli              # ターミナル設定ウィザード
RadioService.exe devices           # シリアルポートとオーディオデバイスを一覧表示
RadioService.exe validate          # 保存済み設定を検証
RadioService.exe run               # バックグラウンドサービスを起動
RadioService.exe demo --debug      # ハードウェア不要の模擬無線機（demo / demo-radio、test / test-radio）
RadioService.exe offline           # スペクトラムフレームをオフライン検証
RadioService.exe probe             # FT4222 スペクトラムデバイスを確認
```

Linux と macOS では `.exe` を付けません。`RadioService run` は `--config PATH`、`--no-config`、`--ip`、`--interfaces`、`--scope`、`--cat`、`--baud`、`--input`、`--output`、各種ポートおよびログオプションに対応しています。詳細は `RadioService --help` を実行してください。`RadioService run --no-config --user NAME --password-stdin` は標準入力からパスワードを渡して一時的な設定なしインスタンスを作成します。コマンドラインに平文パスワードを書かないでください。`demo` を使う前には、同じ UDP ポートを占有しないよう既定のトレイ常駐インスタンスを終了してください。

## ビルドとリリース

CNB パイプラインがビルドとリリースを担当しています：

**https://cnb.cool/cnb-org/YaesuServer/-/releases**

- `main` へのプッシュで Linux x64、Linux ARM64、Windows x64 をビルド・検証し、Windows の ZIP と Setup.exe をコミット添付ファイルとしてアップロードします。
- `v0.2.0` などのバージョンタグをプッシュすると、6 つのパッケージをビルド・検証して `SHA256SUMS.txt` を生成し、Release を作成して 6 パッケージとチェックサムファイルをアップロードします。
- 代替として GitHub Actions のリリースワークフローも含まれています。

ローカルビルドには Rust 1.93.1 と Python 3.10 以降が必要です。Windows では Visual Studio 2022 の C++ ツールと Windows SDK、Linux ではワークフローに記載されたネイティブ開発ライブラリが必要です。ビルド、ドライバー、リリースの詳細は [docs/release.md](docs/release.md)（中国語）を参照してください。

## ディレクトリ構成

| パス | 内容 |
| --- | --- |
| `src` | `RadioService` バックエンドと、両方で共有するアカウント、言語、ネットワーク、状態モジュール |
| `desktop/src` | `YaesuServer` のエントリーポイント、ターミナルウィザード、設定、トレイ |
| `desktop/ui`、`desktop/assets` | Slint のビューとアイコン |
| `desktop/vendor` | オンデマンド字形描画パッチを適用した Slint コア |
| `locales` | 英語、日本語、簡体字中国語、繁体字中国語の JSON |
| `drivers` | プラットフォーム別の FTDI ランタイムライブラリとチェックサム |
| `scripts`、`tests` | ビルド、パッケージング、プロトコルのループバック検証 |
| `docs` | ユーザーガイド、Linux 向けメモ、スクリーンショット、リリース手順 |
| `.cnb.yml` | CNB の Windows x64、Linux x64、ARM64 ビルドおよびタグリリース設定 |
| `.github/workflows` | GitHub Actions のリリースワークフロー |

## 詳細ドキュメント

- [ユーザーガイド](docs/guide.md)（中国語）
- [Linux クイックスタート](docs/linux.md)（中国語）
- [ビルドとリリース](docs/release.md)（中国語）

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
