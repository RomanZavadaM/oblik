# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Traducción; prevalece el texto en ucraniano.

Contabilidad de escritorio en Rust para Windows y macOS. Sin servidor; cada empresa es un archivo.

**[⬇ Descargar](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows: `*_windows-x64-portable.zip`, descomprima y ejecute `oblik.exe` (requiere WebView2). macOS (Apple Silicon): `*_macos-arm64-portable.zip`. Sin firma.

## En la rama de prueba · `step1-import`

**Cambios de prueba desde v0.8.1. Utilice una copia independiente de los datos.**

La empresa del balance se mantiene en la ficha y el análisis. El libro de caja permite elegir moneda, número inicial y filas por hoja y detectar números repetidos. El programa avisa si un pago deja saldo negativo en moneda nacional.

El parte señala días para revisar. Exporte a Excel el parte, la revisión de cotizaciones y los saldos antes del cierre. No se generan asientos ni se envían declaraciones. Revise formularios y cálculos por separado.

Crear un documento vacío y basarlo en otro son acciones distintas. Se comprueban los campos y la estructura del archivo antes de exportar. Falta confirmar la aceptación de documentos nuevos en 1C.

[Resumen de cambios](../releases/test-step1.md)

## Funciones · v0.8.1
- áreas contables en un panel izquierdo y la ayuda «Orden de trabajo» con la secuencia de documentos de cada área;
- importación desde 1C: exportación `.dt` o archivo `1Cv8.1CD` (8.2.14);
- balance, mayor y fichas de documentos, analítica, diarios, búsqueda;
- banco, caja, operaciones manuales, traslados, bajas, recepciones, venta de servicios (FIFO);
- principales formularios impresos (recibos de caja, orden de pago, factura, acta de servicios, albaranes, nómina y otros);
- nómina (primera versión) y diario de asientos;
- listas de pago de salarios y pago por caja y banco;
- política contable: tipos, datos de la empresa y otras variables con fecha «vigente desde»;
- registro horario con horarios; impresión del formulario P-5, vista compacta y resumen;
- órdenes de personal (contratación, traslado, permisos, servicio militar, cese) con textos e impresión; logotipo;
- traspaso de sus datos propios a una base recién importada de 1C;
- diario de asientos: filtro por cuenta, tipo de documento, empresa, contraparte e importe; búsqueda con varias palabras y `dt:361`, `ct:70`, `>500`; resúmenes, controles, CSV para Excel;
- recargos por horas nocturnas, de tarde y extraordinarias y cómputo acumulado de la jornada (opcional);
- bloqueo de periodos cerrados; interfaz en 8 idiomas.
- libro de caja (KO-4) y registro de órdenes de caja (KO-3);
- escritura y contabilización de los documentos directamente en una copia de la base 1C (`1Cv8.1CD`) y su anulación;

## Aún no disponible · v0.8.1
IVA, vacaciones y bajas, venta de mercancías, informes oficiales, otros formularios; en la base 1C solo se escriben copias de documentos existentes; la transferencia de nóminas nuevas aún no está probada. **Compruebe con una copia de sus datos.**

📘 [Guía de usuario](es/GUIDE.md)

## Compilar desde el código
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Licencia propietaria](../../LICENSE.md) · © 2026 Roman Zavada
