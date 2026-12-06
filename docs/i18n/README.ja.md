# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> 翻訳です。ウクライナ語の原文が正となります。

Rustで書かれた Windows・macOS 向けデスクトップ会計ソフトです。サーバー不要で、会社ごとに1ファイルです。

**[⬇ ダウンロード](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows：`*_windows-x64-portable.zip` を展開して `oblik.exe` を実行します（WebView2 が必要）。macOS（Apple Silicon）：`*_macos-arm64-portable.zip`。署名はありません。

## 機能
- 1Cからの取り込み：`.dt` エクスポートまたは `1Cv8.1CD` ファイル（8.2.14）
- 試算表、勘定元帳と伝票詳細、内訳、ジャーナル、検索
- 銀行、現金、手入力仕訳、移動、払出、受入、サービス販売（FIFO）
- 主な印刷様式（現金伝票、支払指図書、請求書、役務確認書、納品書、給与支払表など）
- 給与計算（初版）と仕訳帳
- 給与の支払一覧表と、それに基づく現金・銀行での支払
- 会計方針：税率、会社情報などの変数を「適用開始日」付きで管理
- 勤務スケジュール付き勤怠表、P-5 様式・簡易表示・集計の印刷
- 人事発令（採用、異動、休暇、兵役、退職）の文面と印刷、ロゴ
- 1Cから取り込み直したデータベースへの独自データの引き継ぎ
- 仕訳帳：勘定、書類の種類、会社、取引先、金額で絞り込み。`借方:361`、`貸方:70`、`>500` を含む複数語検索。集計、チェック、Excel 用 CSV；
- 夜間・夕方・時間外の割増と合算労働時間管理（任意）；
- 締め期間のロック、8言語の画面

## 未対応
付加価値税、休暇手当と病欠手当、商品販売、帳票、その他の印刷様式、1Cへの書き出し。**データの写しで確認してください。**

📘 [利用ガイド](ja/GUIDE.md)

## ソースからビルド
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[プロプライエタリライセンス](../../LICENSE.md) · © 2026 Roman Zavada
