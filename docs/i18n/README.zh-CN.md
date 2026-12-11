# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> 本文为译文，以乌克兰语原文为准。

用 Rust 编写的 Windows 和 macOS 桌面记账软件。无需服务器，每个企业一个文件。

**[⬇ 下载](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows：解压 `*_windows-x64-portable.zip` 后运行 `oblik.exe`（需要 WebView2）。macOS（Apple Silicon）：`*_macos-arm64-portable.zip`。未签名。

## 功能
- 左侧面板按业务分区，并以“操作顺序”提示各分区单据的先后；
- 从 1C 导入：`.dt` 导出文件或 `1Cv8.1CD` 文件（8.2.14）；
- 科目余额表、明细账与单据详情、辅助核算、日记账、搜索；
- 银行、现金、手工凭证、调拨、核销、入库、服务销售（先进先出）；
- 主要打印表单（现金收付单、付款指令、账单、服务确认书、出入库单、工资表等）；
- 工资计提（第一版）和分录日记账；
- 工资发放表及按表现金、银行支付；
- 会计政策：税率、企业信息等变量按“生效日期”管理；
- 带班次的考勤表；打印 P-5 表、简表和汇总表；
- 人事命令（录用、调动、休假、服兵役、解聘），含文本和打印；徽标；
- 将自有数据转移到重新从 1C 导入的数据库；
- 分录日记账：按科目、凭证类型、企业、往来单位和金额筛选；支持 `借:361`、`贷:70`、`>500` 的多词搜索；汇总、检查、供 Excel 使用的 CSV；
- 夜班、晚班和加班津贴以及综合工时核算（可选）；
- 结账期间锁定；8 种语言界面。
- 现金日记账(KO-4)与现金单据登记簿(KO-3)；
- 将录入的单据直接写入1C数据库副本(`1Cv8.1CD`)并过账，或取消过账；

## 尚未支持
增值税、休假与病假工资、商品销售、法定报表、其他打印表格；写入1C数据库的仅限现有单据的复制件；新工资单据的传输尚未验证。**请在数据副本上核对。**

📘 [使用指南](zh-CN/GUIDE.md)

## 从源码构建
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[专有许可证](../../LICENSE.md) · © 2026 Roman Zavada
