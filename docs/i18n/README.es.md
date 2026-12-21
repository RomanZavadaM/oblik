# Oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Traducción; prevalece el texto en ucraniano.

Contabilidad de escritorio en Rust para Windows y macOS. Cada base es un archivo `.oblik` independiente. No requiere servidor.

**[⬇ Descargar](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows: `*_windows-x64-portable.zip`, descomprima y ejecute `oblik.exe` (requiere WebView2). macOS (Apple Silicon): `*_macos-arm64-portable.zip`. Sin firma.

## Versión estable · 0.15.2

**La importación crea un archivo `.oblik` independiente. Los cambios no actualizan automáticamente `1Cv8.1CD`. Cierre 1C y trabaje con una copia separada. Nunca abra la misma base en ambas aplicaciones a la vez.**

Antes de actualizar, haga una copia de `.oblik` y conserve aparte el 1CD original. La importación compara el SHA-256 antes y después de leer el archivo. En bases grandes lleva más tiempo. Oblik vuelve a comprobarlo antes de escribir o anular una contabilización y guarda la nueva huella si la operación termina correctamente.

La empresa del balance se mantiene en la ficha y el análisis. El libro de caja permite elegir moneda, número inicial y filas por hoja y detectar números repetidos. El programa avisa si un pago deja saldo negativo en moneda nacional.

El parte señala días para revisar. Exporte a Excel el parte, la revisión de cotizaciones y los saldos antes del cierre. No se generan asientos ni se envían declaraciones. Revise formularios y cálculos por separado.

Crear un documento vacío y basarlo en otro son acciones distintas. Se comprueban los campos y la estructura del archivo antes de exportar. Falta confirmar la aceptación de documentos nuevos en 1C.

[Resumen de cambios](../releases/v0.15.2.md)

## Funciones · v0.15.2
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
- sección Informes: análisis de cuenta, constructor universal, registros, saldo o corte a una fecha, variantes guardadas y archivo de informes;
- estados ESV e IRPF por persona; corregidas las sumas ESV en bases con seis decimales;
- XML para M.E.Doc (borrador): formulario principal, anexo 1 y anexo 4DF;
- conciliación con una contraparte según la contabilidad, con Excel;
- escritura en 1C: corregida la compresión de claves de índice (chdbfl ya no señala incoherencias), se escriben los comentarios de los documentos, prueba de fallo durante la escritura;
- conciliación imprimible, saldos inicial y final en el informe de cuenta, existencias y movimientos con Excel;
- borradores de todos los tipos de documentos de la configuración de 1C; restauración del archivo de 1C desde la copia de seguridad tras una escritura fallida;
- registro militar: extractos del Registro de obligados al servicio militar (XLSX) con vista previa, perfiles de personas y registro de importaciones;

## Aún no disponible · v0.15.2
Se admiten operaciones con determinados documentos en una copia 1CD. No hay exportación completa. Revise cada resultado en el informe y en 1C. El IVA, las vacaciones, las bajas por enfermedad, las ventas de mercancías y los informes oficiales siguen incompletos.

📘 [Guía de usuario](es/GUIDE.md)

## Compilar desde el código
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Licencia propietaria](../../LICENSE.md) · © 2026 Roman Zavada
