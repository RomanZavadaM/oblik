# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Esto es una traducción; prevalece el texto en ucraniano.

Sistema contable escrito en Rust para Windows y macOS. El proyecto está en una fase inicial. Incluye:
- lista de bases (crear, añadir, renombrar, copiar, quitar);
- importación desde 1C a una base nueva: exportación `.dt` o el propio archivo `1Cv8.1CD` (formato 8.2.14; 1C debe estar cerrado al copiarlo): catálogos, documentos, registros, asientos;
- secciones por funciones (banco y caja, compras, ventas, almacén, nómina, operaciones, etc.) y diarios de documentos;
- registro de cobros y pagos de caja y banco y de operaciones manuales: asientos, analítica, imputación del pago a la deuda más antigua, libro de ingresos; copiar, editar y eliminar;
- traslados y bajas de mercancías con lotes FIFO (separados por destino fiscal), recepción de mercancías y servicios con compensación de anticipos, venta de servicios;
- bloqueo de periodos cerrados (botón arriba a la derecha);
- balance de sumas y saldos (netos) y mayor de la cuenta;
- analítica de la cuenta con saldos desglosados y acceso a los asientos;
- ficha del documento: datos, secciones tabulares, asientos, movimientos de registros;
- consulta, búsqueda, filtro por fechas y agrupación con totales en cualquier tabla importada;
- interfaz en ocho idiomas; el idioma principal del proyecto es el ucraniano.

**Versión de prueba: compruebe con una copia de sus datos.** Los documentos importados de 1C no se modifican. Los registros de IVA, personal y nómina aún no se rellenan; no se pueden introducir ventas de mercancías ni formularios de control estricto; los documentos con fecha atrasada no recontabilizan los posteriores; no hay exportación a 1C. La compensación de anticipos a proveedores solo considera pagos de los últimos 62 días. No hay versiones estables. No se transfieren usuarios, contraseñas ni certificados de 1C. La base no está cifrada.

📘 [Guía de usuario](es/GUIDE.md)

## Estructura
| Carpeta | Contenido |
|---|---|
| `app` | ventanas (Tauri); sin lógica contable |
| `crates/core` | núcleo contable: cuentas, asientos, balance, consulta |
| `crates/storage` | archivos de bases y su lista |
| `crates/import-1c` | importación desde 1C |

## Compilación
`cargo test --workspace`; la aplicación: `cd app && cargo tauri build` (requiere `tauri-cli` 2). `python3 tools/i18n_check.py` comprueba que las traducciones estén completas. GitHub Actions verifica y compila para Windows y macOS; cada compilación se publica en Releases como versión de prueba. No están firmadas.

Para probar sin instalar: `*-portable.zip`. Contiene una carpeta con el número de versión (`Oblik-0.1.0-test.N`). En Windows, descomprima y ejecute `oblik.exe` desde ella (requiere WebView2, incluido en Windows 11); la lista de bases y los datos de la ventana (`webview`) quedan junto al programa, así que basta borrar la carpeta. Debe permitir escritura. En macOS contiene `Oblik.app`; la lista de bases está en la carpeta habitual de ajustes.

Licencia: propietaria, [LICENSE.md](../../LICENSE.md). Copyright © 2026 Roman Zavada.

Reglas y punto de partida (en ucraniano): [START_HERE.md](../../START_HERE.md).
