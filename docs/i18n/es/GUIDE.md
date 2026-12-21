# Guía de usuario

**Oblik 0.15.2 · Versión estable**

🇺🇦 [Українська](../../GUIDE.md) · 🇬🇧 [English](../en/GUIDE.md) · 🇩🇪 [Deutsch](../de/GUIDE.md) · 🇪🇸 [Español](../es/GUIDE.md) · 🇫🇷 [Français](../fr/GUIDE.md) · 🇰🇷 [한국어](../ko/GUIDE.md) · 🇯🇵 [日本語](../ja/GUIDE.md) · 🇨🇳 [简体中文](../zh-CN/GUIDE.md)

**0.15** — Nuevo: «Registro militar» en personal: carga de extractos del Registro de obligados al servicio militar (XLSX) con vista previa antes de aplicar, perfiles de personas y registro de importaciones; se traspasan a una base recién cargada.

**0.14** — Nuevo: sección «Todos los documentos»: borrador de un documento de cualquier tipo de la configuración de 1C, con campos según su tipo y referencias elegidas en los catálogos; los borradores no pasan a la contabilidad ni al archivo de 1C; escritura en 1C: si la escritura falla, `1Cv8.1CD` se restaura desde la copia de seguridad al estado anterior.

**0.13** — Nuevo: «Formulario para imprimir» en la conciliación (las mismas líneas y espacios para firmas) y saldos inicial y final de las cuentas elegidas en el informe y el análisis de cuenta.

Nuevo: Informes → Mercancías y materiales → «Existencias y movimientos»: cantidad e importe inicial, entradas, salidas y final por artículo y almacén (cuentas 20, 22, 28), con Excel. Solo lectura; no se suman cantidades de artículos distintos.

Si mueve el archivo, quite la entrada anterior de la lista. El archivo se conserva. Añada el archivo existente desde la nueva ruta. Puede registrar cada copia con un nombre distinto.

Informes → Liquidaciones → Conciliación según la contabilidad: elija contraparte y período para ver el saldo inicial, los documentos con debe y haber, los movimientos y el saldo final de las cuentas 36, 37, 63 y 68 (neto). Solo lectura; no es un acta firmada, revísela antes de enviarla. El botón «Excel (.xlsx)» guarda la misma conciliación en un libro.

ESV → XML para M.E.Doc (borrador): rellene los datos de la empresa y del firmante (JSON), elija Crear XML y una carpeta: el programa escribe el formulario principal J0500111 y el anexo 1 J0510111 del mes elegido (julio de 2026 en adelante). Importe los archivos en M.E.Doc (Archivo → Importar → Importar informes); añada el anexo al paquete del formulario principal. Solo empleadores ordinarios: las bajas por enfermedad y las personas con discapacidad requieren el permiso verified_cases porque M.E.Doc aún no los ha confirmado. Una persona debe revisar y firmar el informe antes de presentarlo. Con la casilla «Añadir IRPF (anexo 4DF)» el programa genera también el anexo 4DF J0510411 (devengado del registro del impuesto, pagado de las liquidaciones, contribución militar).

Corrección: la verificación de ESV y el estado de ESV por persona ahora funcionan cuando el campo Importe del registro tiene seis decimales, como en las bases 1C reales. Antes mostraban un error de precisión. Los importes se suman con toda la precisión y se redondean a céntimos una vez por grupo.

Informes → Informes contables estándar → Análisis de cuenta. Elija cuenta y período y genere el informe. Despliegue la contrapartida para ver los asientos. Resumen de Excel exporta totales de grupo y Excel (.xlsx) los detalles. Ambos respetan la búsqueda.

En un informe de cuenta o en el análisis de cuenta elija Al archivo. Las filas del informe se guardan en esta base como una copia independiente con fecha. Ábrala en Informes → Archivo de informes generados: los totales no cambian si se modifican los asientos y Excel (.xlsx) usa las filas guardadas sin recalcular. Tras confirmar se puede eliminar una copia; los asientos no se tocan. Es un resultado guardado, no una presentación del informe. El archivo se traslada junto con los demás datos propios de la base.

El archivo también sirve para registros: en Informes → Registros, tras Mostrar, elija Al archivo. Se guarda la selección actual (hasta 10 000 filas y 500 000 celdas), como en Excel. Consulta, Excel y eliminación funcionan igual que en el informe de cuenta.

Sección ESV → Estado por persona: muestra para el mes el NIF, los registros, lo devengado, la base, la cuota y el complemento de cada persona según el registro ESV, con total; Excel por persona lo guarda en un libro. Son datos de control del registro, no una declaración fiscal ni un archivo para M.E.Doc: el código de formulario y el esquema XSD de 2026 aún no están confirmados.

ESV → Estado de IRPF por persona: muestra para el mes el ingreso y el IRPF devengados por persona y tipo de ingreso según el registro, con total; Excel de IRPF por persona lo guarda en un libro. Aquí no se calculan pagos ni transferencias. Son datos de control, no el anexo 4DF ni un archivo para presentar.

La importación ahora recuerda qué columnas del registro son dimensiones y recursos (importe de nuevo la base: los archivos antiguos no lo contienen). En Informes → Registros indique la fecha «hasta» y elija Saldo o corte a la fecha: en un registro de acumulación con tipo de movimiento muestra el saldo por dimensiones (entradas menos salidas, sin grupos con saldo cero); en un registro de información, el último registro de cada combinación de dimensiones. Al archivo guarda el resultado.

En un informe de cuenta o registro elija Guardar variante y escriba un nombre. Ábrala en Informes para consultar los datos actuales de esta base. La estrella la coloca arriba. Tras confirmar, × elimina solo los ajustes. Los resultados no se archivan.

Informes → Generador de informes → Registros. Elija un registro importado de información o acumulación y aplique filtros. Puede elegir un período si hay fechas. Abra un grupo para ver sus filas. Excel exporta el detalle filtrado hasta 10 000 filas y 500 000 celdas. No se calculan saldos ni últimos valores a una fecha.

Elija la primera cuenta, pulse ＋ y elija la siguiente. Se incluyen las cuentas fijadas y la actual. Use × para desfijar. Las subcuentas no se cuentan dos veces.

Informes → Generador de informes → Informe de cuenta. En la base de la empresa elija período, cuenta y dimensión opcional. Genere el informe, elija columnas, busque, ordene, agrupe por mes y abra documentos vinculados. Excel incluye todas las filas filtradas y el total sin subtotales. Reduzca el período si supera las 50 000 filas. Pulse el subtotal para plegar o desplegar los asientos. Excel incluye las filas plegadas.

Una base por empresa. Los movimientos entre subcuentas se muestran por separado en el debe y el haber. Abra una fila vinculada y vuelva con Atrás. Genere el informe de nuevo tras los cambios.

## Verificación del origen y actualización

Para Windows x64 elija el instalador `.exe` o el ZIP portátil. Para Mac con Apple Silicon elija `.dmg` o ZIP. Los paquetes no están firmados. Compare el SHA-256 con `SHA256SUMS.txt`.

**La importación crea un archivo `.oblik` independiente. Los cambios no actualizan automáticamente `1Cv8.1CD`. Cierre 1C y trabaje con una copia separada. Nunca abra la misma base en ambas aplicaciones a la vez.**

Antes de actualizar, haga una copia de `.oblik` y conserve aparte el 1CD original. La importación compara el SHA-256 antes y después de leer el archivo. En bases grandes lleva más tiempo. Oblik vuelve a comprobarlo antes de escribir o anular una contabilización y guarda la nueva huella si la operación termina correctamente.

Si la base cambió, deténgase. Conserve ambos archivos, importe una copia actual de 1CD con otro nombre y coteje documentos y saldos. Las bases antiguas sin huella y las importaciones `.dt` se pueden consultar, pero se bloquea la escritura en 1CD. Compruebe posibles duplicados antes de transferir datos propios.

Tras una interrupción, no repita la operación de inmediato. Guarde el informe, ambos archivos y la copia `.before-oblik-…`. Verifique el resultado en otra copia. La recuperación automática y el ciclo completo entre 1C y Oblik siguen sin verificarse.

[Resumen de cambios](../../releases/v0.15.2.md)

## Idioma
Elija el idioma arriba a la derecha en la lista de bases. La elección se recuerda. Solo se traduce lo que muestra el programa: los nombres de cuentas, documentos y campos de la configuración 1C y los datos de catálogos quedan como en la base.

El **periodo de trabajo** (arriba) limita las listas de documentos y el diario: mes, trimestre, año, desde el año anterior o todos, contado desde la última fecha de la base. Las fechas de cada lista se pueden cambiar. Los **catálogos** se dividen en diarios, configuración contable, clasificadores y otros.

## Importar desde 1C
1. Cierre 1C y haga una copia del archivo `1Cv8.1CD` (o una exportación `.dt` desde el Configurador).
2. «Importar de 1C…», escriba el nombre de la empresa, elija la copia y dónde guardar la base nueva (`.oblik`).
3. Espere el mensaje con el número de tablas, filas y asientos.
4. Compare el balance de varios periodos con 1C.

## Consulta
Pulse el encabezado de columna para ordenar; el campo inferior filtra (Enter); para números admite `>100` o `100..200`. Las secciones de la izquierda agrupan los diarios por función; sobre el diario, «Orden de trabajo» muestra el orden de los documentos y abre el que pulse; «Todos los datos» muestra cada tabla importada. «Balance» → cuenta → mayor → documento. En el mayor puede elegir una analítica.

## Vínculos
Cada valor con subrayado punteado abre la ficha de su objeto. «Dónde se usa», al final, muestra catálogos, documentos, registros y asientos con ese objeto; desde allí se sigue. «Atrás» recorre la cadena.

## Formularios impresos
Los botones «Imprimir: …» de la ficha del documento abren el formulario relleno; «Imprimir» abre el diálogo del sistema, donde puede guardar un PDF. Hay: recibos KO-1 y KO-2, orden de pago, factura, acta de servicios, albarán, nota contable, compensación, conciliación, nómina y certificado de ingresos. Están en ucraniano y aún no se han cotejado con los modelos oficiales vigentes.

Plantilla propia: ponga un HTML en la carpeta `forms` junto al archivo de la base: `ko1.html` o `ko1@2027-01-01.html` (según la fecha del documento). Nombres: `ko1`, `ko2`, `payment`, `bill`, `act`, `waybill`, `note`, `offset`, `reconciliation`, `payroll`, `income`. Campos `{{…}}`: véase `crates/core/forms`.

También: informe de gastos, factura fiscal, formularios de nómina, órdenes de personal, poder, carta de porte, M-4, M-11, inventario, formularios de activos, certificados. Nombres de plantillas: `advance`, `taxinvoice`, `payslip`, `pdfo`, `timesheet`, `registry`, `registry_tax`, `benefit`, `p1`, `p4`, `person`, `proxy`, `proxy_blank`, `ttn`, `m11`, `m4`, `bill_in`, `prices`, `inventory`, `inventory_diff`, `os_inventory`, `os_diff`, `os_order`, `oz1`, `oz6`, `na1`, `na2`, `income_subsidy`, `income_social`, `income_pension`. Una plantilla propia puede usar cualquier atributo por su nombre interno: `{{doc.Name}}`, `{{#part.Name}}…{{/part.Name}}`, `{{sum.Part.Name}}`.

**Editar un formulario.** «Editar» permite corregir el texto sobre el propio formulario; se imprime lo que se ve. «Guardar cambios» (o salir) guarda la edición en la base para ese documento; «Cancelar» descarta lo no guardado; «Restaurar desde los datos» (dos clics) la elimina. Los datos contables no cambian. Si después cambia el documento, se avisa.
**Documentos de caja.** Los KO-1, KO-2 y las nóminas en efectivo contabilizados se abren con datos contables. Pulse «Mostrar mis cambios» para consultar ajustes anteriores y «Mostrar datos actuales» para volver a imprimir. Tras contabilizar no se pueden modificar ni borrar los ajustes. En otros formularios puede comparar versiones si los datos o la plantilla han cambiado.

Revise la moneda y los totales por cuenta. Resuelva los avisos antes de emitir el documento. Incluya `{{#cash_mismatch}}…{{/cash_mismatch}}` en las plantillas propias de caja. No sustituya el número de empleado por el identificador fiscal. Las listas de efectivo se agrupan de 12 en 12 como máximo. Compruebe campos vacíos, totales, firmas y saltos de página del PDF. La lista bancaria conserva columnas separadas para identificación fiscal y cuenta.

## Introducir documentos
En un diario pulse «+ Nuevo». «Mostrar asientos» no guarda nada; «Guardar y contabilizar» guarda. Solo se editan o eliminan los documentos introducidos en este programa; cualquier documento de esos tipos se puede copiar.

## Todos los documentos (borradores)
La sección «Todos los documentos» permite introducir un documento de cualquier tipo de la configuración de 1C: la cabecera y las partes tabulares siguen los tipos de campo, y las referencias se eligen en las listas de los catálogos. Son borradores: se guardan en la base, pero no pasan a la contabilidad ni al archivo de 1C mientras no existan reglas de contabilización para el tipo. La lista de tipos se guarda en «Cargar desde 1C», así que las bases cargadas antes deben cargarse de nuevo.

## Diario de asientos
Todos los asientos del periodo por fecha. Filtre por cuenta del debe y del haber (código, con subcuentas) y por texto del concepto, documento o analítica, o por importe exacto. La fila abre el documento.

## Órdenes de personal
Pestaña «Órdenes»: permiso sin sueldo, vacaciones anuales, servicio militar, cese. Elija el tipo, pulse «+ Orden», añada empleados y plazos y guarde. El control horario y la nómina toman ausencias y ceses directamente de las órdenes. «Prorrogar al mes siguiente» prepara una orden nueva para los permisos sin sueldo que terminan en el mes elegido. «Imprimir» muestra un texto estándar en ucraniano (nombres en nominativo) que puede modificar y guardar. Orden de contratación: elija una persona del catálogo o registre una nueva (nombre completo, número fiscal, fecha de nacimiento), puesto, departamento, sueldo y primer día de trabajo. Al guardar, el empleado aparece en el control horario y en la nómina. No se puede eliminar mientras haya marcas, órdenes o devengos suyos. El programa no genera el aviso de alta a la agencia tributaria. Orden de traslado: empleado, fecha «Desde» y solo lo que cambia: puesto, departamento o sueldo. A partir de esa fecha el control horario, el P-5 y la nómina usan las nuevas condiciones; un traslado a mitad de mes da dos líneas. Los meses anteriores no cambian. La orden no sobrescribe los datos de personal de 1C. El filtro por departamento de la lista de pago aún no tiene en cuenta los traslados. Revise los textos antes del primer uso.

El logotipo de los impresos se define en «Política contable», datos de la empresa.

Las órdenes, el control horario y otros datos que 1C no tiene se guardan en la base del programa. Volver a importar de 1C crea una base nueva. Para pasar sus datos, seleccione la base nueva en la lista, pulse «Pasar mis datos…» e indique el archivo antiguo; hágalo justo después de importar, antes de introducir nada. El programa enumera lo que no se pasó (no existe el empleado, ya hay un documento parecido en 1C, etc.): revíselo a mano. Los datos de la base antigua no cambian y junto a la nueva queda una copia anterior al traspaso. Los cambios en registros de 1C hechos desde la política contable con versiones anteriores no se registraron: introdúzcalos de nuevo.

«Cargar desde tabla…» registra órdenes emitidas fuera del programa desde un CSV (UTF-8, separador «;»). Primera línea: `вид;номер;дата;працівник;з;по;підстава`; tipo: `unpaid`, `annual`, `military` o `dismiss`; nombre completo como en la base. Las órdenes ya guardadas no se repiten y las líneas no aprovechadas se enumeran.

## Control horario
La pestaña «Control horario» muestra el mes por empleados y días. Elija una marca (códigos del formulario P-5), si procede horas, nocturnas, vespertinas o extras, y haga clic en los días. «Rellenar según horario» copia el horario en los días laborables vacíos; esas marcas aparecen en cursiva y las anteriores se conservan.

Haga clic en el nombre para fijar el régimen con fecha «Vigente desde»: por días de la semana o ciclo de turnos (p. ej., 2/2). Sin registro rige la semana de cinco días de 8 horas.

Una ausencia prolongada (p. ej., permiso sin sueldo bajo la ley marcial) se introduce una sola vez allí mismo: «Desde», «Hasta», tipo y fundamento. «Hasta» vacío significa sin plazo; ponga la fecha final cuando la persona regrese. El control horario marca esos días solo, y una marca introducida a mano en un día concreto tiene prioridad. Quien no trabajó en todo el mes y no tiene ausencia pagada no entra en la nómina; en un mes parcial se pagan los días fuera de la ausencia.

Cuando todos los días laborables están marcados, la nómina toma del control horario los días y horas trabajados. Vacaciones, bajas, viajes, trabajo en días libres y horas nocturnas se calculan a mano; el programa avisa. Impresión: «Imprimir: formulario P-5» es el formulario estándar ucraniano con códigos y totales; «Imprimir: hoja compacta» tiene una línea por persona; «Imprimir: resumen» muestra norma, tiempo trabajado y ausencias del mes. Use A4 apaisado. Los datos salen de las marcas: rellene primero el control horario.

## Nómina
«Rellenar» toma empleados y tarifas de la base y calcula devengos, IRPF, tasa militar y contribución social. Revise los avisos, corrija líneas, pulse «Recalcular» y guarde. Un «Anticipo» no genera asientos. Aún no se calculan solos: vacaciones, bajas, indexación, complemento hasta el salario mínimo (solo aviso); el beneficio fiscal lo elige usted.

## Pago de salarios
En la lista de pago (caja o banco) elija el mes y el tipo (pago ordinario, anticipo, transferencia de cotizaciones) y pulse «Rellenar». El programa toma las deudas a la fecha de la lista, redondea, pasa los céntimos restantes al mes siguiente y muestra los impuestos. Quite las líneas sobrantes, pulse «Recalcular» y guarde. La lista no genera asientos. Para pagar, cree una orden de pago de caja (lista de caja) o un cargo bancario (lista de banco) con la operación de pago de salarios y añada la lista: de ella salen los asientos. Revise las cotizaciones antes de transferirlas; se pueden modificar.

## Registro militar
La pestaña «Registro militar» (sección «Nómina y personal») incorpora a la base los datos de un extracto del Registro de obligados al servicio militar, obtenido en la aplicación Diia como archivo XLSX. Se leen dos formularios: «Відомості персонального обліку» e «Інформація про працівників». Cualquier otro archivo se rechaza con una explicación.

1. Pulse «Elegir archivo del extracto…». Aparece una vista previa; todavía no se escribe nada en la base.
2. Revise la columna «Estado». La persona se busca por el número fiscal (RNOKPP) y, si no aparece así, por nombre completo y fecha de nacimiento. Estados posibles: «Encontrado», «No está en la base», «Varias coincidencias», «Contradicción», «Sin datos para asociar». Solo se aplican las filas «Encontrado»; las demás se omiten con su motivo, revíselas a mano.
3. Elija el modo. «Completar campos vacíos» escribe solo lo que el perfil aún no tiene. «Actualizar desde el registro y completar» además sustituye los valores distintos.
4. Pulse «Aplicar».

Más abajo están «Perfiles» y «Registro de importaciones»: fecha, archivo, modo, número de filas y el comienzo de la suma de control del archivo. El programa no crea personas nuevas, un valor vacío del extracto no borra nada, y no se guardan los datos del pasaporte, las direcciones ni el propio archivo. «Pasar mis datos…» traslada los perfiles y el registro a una base recién cargada.

Todavía no hay asociación manual, edición de perfiles, registro de actuaciones con plazos ni relación para la oficina de reclutamiento. El extracto y la base contienen datos personales: guárdelos fuera del alcance de terceros.

## Política contable
La pestaña «Política contable» reúne todo lo que cambia con el tiempo: datos de la empresa, códigos registrales, responsables, régimen fiscal e IVA, valoración de existencias, tipos, límites de cotización, salario mínimo, mínimo de subsistencia, ley marcial.

Cada registro tiene «Vigente desde». Un cambio es un registro nuevo; los anteriores quedan en el historial. A un documento se aplica lo vigente en su fecha, así que un tipo posterior no afecta a los documentos anteriores. En un periodo cerrado no se añade ni se modifica nada. En la nómina, el bloque «Vigente el …» muestra los tipos aplicables y el periodo de cada uno.

Los tipos de IVA predeterminados (20, 7, 14) proceden del Código Tributario: verifíquelos.

## Diario de asientos
La pestaña «Diario de asientos» está a la izquierda, bajo «Operaciones». Arriba están el periodo, las cuentas del debe y del haber (incluye subcuentas) y el cuadro de búsqueda. En la búsqueda se pueden escribir varias palabras (todas deben aparecer en el concepto, el nombre del documento o la analítica), cuentas `dt:361` y `ct:70` (también `dr:`/`cr:`) y límites de importe `>500`, `<1000`, `100..900`. «Más filtros» contiene el tipo de documento, la empresa (si hay varias), la contraparte, el contrato o el empleado, los límites de importe y el control de asientos sospechosos (importes cero, Debe = Haber, sin documento, extornos); los botones con contador sobre la tabla los seleccionan con un clic.

Al pulsar el encabezado de una columna se ordenan los asientos. «Vista» sustituye la lista por un resumen por documentos, cuentas del debe o del haber, meses, tipos de documento o empresas; al pulsar una fila del resumen se acota el filtro. «Correspondencia de cuentas» muestra pares Debe/Haber con importes, «A tabla (CSV)…» guarda la selección para Excel y «Quitar filtro» lo borra todo.

## Recargos y cómputo acumulado
Ambos mecanismos son opcionales. Por defecto el empleado solo tiene una tarifa; las horas nocturnas, de tarde y extraordinarias y sus recargos se activan cuando aparecen en el registro horario. Las tarifas de recargo son una sección de la política contable con fecha de vigencia: por defecto 20 % nocturnas, 0 % de tarde y 200 % extraordinarias (nunca por debajo del mínimo del Código del Trabajo). El cómputo acumulado se define con un periodo de cómputo en el régimen de trabajo (1, 2, 3, 4, 6 o 12 meses); las horas extraordinarias se cuentan por periodo.

## Periodo cerrado
El botón de arriba a la derecha fija la fecha hasta la que (inclusive) no se permiten cambios. Un campo vacío quita el bloqueo.

## Escritura y contabilización en la base 1C

Cierre 1C y seleccione solo una copia independiente de 1Cv8.1CD para contabilizar o anular. Se crea una copia de seguridad completa en la misma carpeta y se mantienen las dos últimas. «Crear a partir del documento» hereda campos del documento elegido. Falta verificar en 1C el envío de documentos sin origen y de nuevas nóminas. Revise cada resultado.

El selector de documentos para 1C muestra la empresa o su ID si falta el nombre. Antes de guardar, cada ID de empresa indicado debe tener una única coincidencia activa en la copia de 1C. De lo contrario, se detiene todo el lote. El informe distingue los documentos nuevos de los existentes en la copia de 1C y muestra aparte el resultado de contabilización.

Se admiten operaciones con determinados documentos en una copia 1CD. No hay exportación completa. Revise cada resultado en el informe y en 1C. El IVA, las vacaciones, las bajas por enfermedad, las ventas de mercancías y los informes oficiales siguen incompletos.

Seleccione uno o varios documentos. No hay selección inicial. Revise la lista antes de confirmar, también al anular. Las órdenes de personal, los partes horarios y los ajustes quedan en Oblik. No se sobrescriben documentos existentes. Si difieren los campos de cabecera admitidos, se omite la contabilización. Compruebe el informe, los importes y las líneas en la copia de prueba.

## Libro de caja

En Banco y caja elija moneda y período para KO-4 o KO-3. Para divisas se usan los importes en moneda extranjera de las cuentas 302. Indique la primera hoja del año y el límite de filas de KO-4. Cero equivale a una hoja diaria. El saldo pasa a la hoja siguiente. Puede imprimir tras el aviso de saldo negativo. Compare el formulario con el vigente.

Antes de guardar un comprobante de pago, se comprueba el saldo de caja de la empresa en moneda nacional en ese momento. Si es negativo, puede cancelar o confirmar el saldo mostrado.

## Copias
«Copia…» en la lista de bases guarda un archivo aparte. «Quitar de la lista» no borra el archivo.

## Revisión de cotizaciones

En Nóminas y personal, abra la revisión de cotizaciones, elija un mes y genere la tabla. Las entradas activas se agrupan por empresa, partida y tipo de devengo. Se muestran la base y la cotización con y sin complemento. Las correcciones se mantienen separadas. No se crea XML ni se envían datos a M.E.Doc.

## Excel

Elija un mes en el parte de horas o en la revisión de cotizaciones y pulse Excel (.xlsx). El parte incluye resumen, registros diarios con su origen y códigos. Se exportan los datos guardados en ese momento. Para imprimir P-5 use el botón específico. La edición del libro no modifica la base. Proteja los archivos de personal.

En la hoja mensual, las horas van debajo de los códigos y los totales a la derecha. El Excel previo al cierre guarda saldos, movimientos y la opción de 91. Son libros separados para análisis.

## Empresas y caja

Si hay varias empresas, seleccione una antes de imprimir el libro de caja. Los movimientos sin empresa se separan. Las salidas y la aplicación de pagos solo consideran la empresa elegida. También debe coincidir el destino fiscal del lote.

En el libro de caja seleccione la fecha inicial y revise los números. Se usa todo el año inicial, todas las cajas, por empresa y sentido. 001 y 1 son iguales. Se buscan saltos del 1 al mayor número. Abra el comprobante por número o fecha. No se renumera.

## Revisión previa al cierre

En Operaciones abra la vista previa al cierre mensual. Elija el mes y, si procede, incluya 91. Compare saldos iniciales, movimientos y saldos finales por empresa. 79 y 443 sirven para revisar. La cuenta de resultados es orientativa. No se crean asientos.

## Balance por empresa

Seleccione una empresa, todas o los asientos sin empresa en el balance de comprobación. La selección se aplica a saldos, movimientos, ficha abierta desde la fila y su análisis. El diario tiene filtros propios.

## Revisión de horas

Antes de la nómina abra ⚠ en el parte. Revise con los originales las marcas ausentes, conflictos de ausencias, cambios de horario y diferencias de horas. La hoja diaria de Excel los muestra sin corregirlos.

## Cómo interpretar los resultados

### ¿Por qué se repite un número?

En Banco y caja abra el libro de caja, elija la fecha inicial y revise los números. Aunque elija marzo se comprueba todo el año por empresa y tipo. Con 001, 1 y 4 aparecen dos números 1 y un posible salto 2–3. Pulse el número o la fecha y compare con el papel. No se renumera.

### ¿Qué significa ⚠ en el parte?

El lunes se anotaron seis horas y después se registraron vacaciones ese día. Despliegue la lista superior para ver la persona, el motivo y los días. Compare la autorización con la marca antes de la nómina. No se borra nada. La hoja diaria de Excel indica el origen de las horas.

### ¿Qué indica el saldo antes del cierre?

En Operaciones abra la vista previa al cierre. Un saldo inicial de 100 sin movimientos sigue siendo 100 al final. Procede de un periodo anterior. La consulta solo lee los datos y no contabiliza ingresos nuevos.
