# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> 本文为译文，以乌克兰语原文为准。

用 Rust 编写的 Windows 和 macOS 记账系统。项目处于早期阶段。现有功能：
- 数据库列表（新建、添加、重命名、备份、移除）；
- 从 1C 导入到新数据库：`.dt` 导出文件或 `1Cv8.1CD` 数据库文件本身（格式 8.2.14；复制文件时须关闭 1C）：基础资料、单据、登记簿、分录；
- 按功能划分的栏目（银行与现金、采购、销售、仓库、工资、业务操作等）和单据日记账；
- 录入现金与银行收付款及手工凭证：分录、辅助核算、按最早欠款核销、收入簿；复制、修改、删除；
- 按先进先出批次（按税务用途分别核算）的货物调拨与核销，带预付款核销的货物与服务入库，服务销售；
- 禁止修改已结账期间（右上角按钮）；
- 科目余额表（净额）和科目明细账；
- 科目辅助核算（总额余额）并可跳转到分录；
- 单据详情：基本信息、表格部分、分录、登记簿记录；
- 对任意导入表进行浏览、搜索、按期间筛选和带合计的分组；
- 八种语言界面；项目的主要语言是乌克兰语。

**试用版：请在数据副本上核对。** 从 1C 导入的单据不会被修改。录入时尚不写入增值税、人事和工资登记簿；无法录入商品销售和严格管理表单；补录的单据不会使后续单据重新过账；没有向 1C 的导出。供应商预付款核销只考虑最近 62 天的付款。没有稳定版本。不迁移 1C 用户、密码和证书。数据库未加密。

📘 [使用指南](zh-CN/GUIDE.md)

## 结构
| 目录 | 内容 |
|---|---|
| `app` | 界面（Tauri）；不含会计逻辑 |
| `crates/core` | 记账核心：科目、分录、余额表、浏览 |
| `crates/storage` | 数据库文件及其列表 |
| `crates/import-1c` | 从 1C 导入 |

## 构建
`cargo test --workspace`；应用：`cd app && cargo tauri build`（需要 `tauri-cli` 2）。`python3 tools/i18n_check.py` 检查翻译是否完整。GitHub Actions 为 Windows 和 macOS 做检查并构建；每次构建都作为测试版（pre-release）发布到 Releases。构建未签名。

免安装试用请使用 `*-portable.zip`。压缩包内是带版本号的文件夹（`Oblik-0.1.0-test.N`）。在 Windows 上解压后运行其中的 `oblik.exe`（需要 WebView2，Windows 11 自带）；数据库列表和窗口数据（`webview`）保存在程序旁边，删除文件夹即可清除。该文件夹须可写。macOS 版包含 `Oblik.app`，数据库列表保存在常规设置目录。

许可证：专有，[LICENSE.md](../../LICENSE.md)。Copyright © 2026 Roman Zavada.

规则与入口（乌克兰语）：[START_HERE.md](../../START_HERE.md)。
