# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> 번역본이며 우크라이나어 원문이 우선합니다.

Windows와 macOS용 Rust 데스크톱 회계 프로그램입니다. 서버가 필요 없고 회사마다 파일 하나를 씁니다.

**[⬇ 다운로드](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows: `*_windows-x64-portable.zip`을 풀고 `oblik.exe`를 실행합니다(WebView2 필요). macOS(Apple Silicon): `*_macos-arm64-portable.zip`. 서명되지 않았습니다.

## 기능
- 왼쪽 패널의 회계 영역과 영역별 문서 순서를 보여 주는 “작업 순서” 안내;
- 1C에서 가져오기: `.dt` 내보내기 또는 `1Cv8.1CD` 파일(8.2.14)
- 시산표, 계정 원장과 문서 상세, 분석, 대장, 검색
- 은행, 현금, 수동 분개, 이동, 폐기, 입고, 서비스 판매(FIFO)
- 주요 인쇄 양식(현금 전표, 지급 지시서, 청구서, 용역 확인서, 거래명세서, 급여 대장 등)
- 급여 계산(첫 버전)과 분개장
- 급여 지급 명세서와 현금·은행 지급
- 회계 정책: 요율, 회사 정보 등 변수를 "적용 시작일"과 함께 관리
- 근무 일정이 있는 근태표, P-5 양식·간략 보기·요약 인쇄
- 인사 발령(채용, 전보, 휴가, 군 복무, 퇴직)의 문안과 인쇄, 로고
- 1C에서 새로 가져온 데이터베이스로 자체 데이터 옮기기
- 전표 일람: 계정, 문서 종류, 회사, 거래처, 금액으로 필터링; `차변:361`, `대변:70`, `>500`을 포함한 다중 단어 검색; 요약, 점검, Excel용 CSV;
- 야간·저녁·초과 근무 수당과 합산 근무시간 관리(선택 사항);
- 마감 기간 잠금, 8개 언어 화면

## 아직 없는 기능
부가세, 휴가비와 병가 수당, 상품 판매, 보고서, 나머지 인쇄 양식, 1C로 내보내기. **데이터 사본으로 확인하세요.**

📘 [사용 설명서](ko/GUIDE.md)

## 소스에서 빌드
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[독점 라이선스](../../LICENSE.md) · © 2026 Roman Zavada
