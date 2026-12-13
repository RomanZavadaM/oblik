//! Товарні документи: переміщення, списання, надходження та реалізація.
//! Списання партій (ФІФО) спільне для всіх.
use crate::input::{
    self, entry, parse_scaled, settle, usual, values_of, Form, Input, Posting, Scheme, Side, Values,
};
use crate::meta::{self, Table};
use crate::{hex, key, scaled, shown, unhex, unkey};
use oblik_storage::rusqlite::{params_from_iter, types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

const ITEMS: &str = "Номенклатура";
const STORES: &str = "Склады";
const CONTRACTS: &str = "ДоговорыКонтрагентов";
const PARTNERS: &str = "Контрагенты";
const GOODS: &str = "Товары";
const SERVICES: &str = "Услуги";
/// Аванс постачальнику зараховується, якщо сплачений не раніше ніж за стільки днів.
/// Правило підібране звіркою з проводками 1С; старі незакриті залишки не чіпаються.
const ADVANCE_DAYS: u32 = 62;

/// Шапка товарного документа та його рядки. Посилання задаються ключами значень,
/// рахунки — ідентифікаторами.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Goods {
    pub warehouse: String,
    pub warehouse_to: String,
    pub counterparty: String,
    pub contract: String,
    /// Рахунок розрахунків з контрагентом.
    pub settlement: String,
    /// Куди списується (для списання).
    pub expense: Side,
    pub rows: Vec<Row>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    pub service: bool,
    pub item: String,
    /// Рахунок обліку товару.
    pub account: String,
    /// Рахунок обліку в отримувача; порожній — той самий.
    pub account_to: String,
    pub quantity: String,
    pub amount: String,
    /// Податкове призначення; порожнє — як в останньому такому рядку цього товару.
    pub tax: String,
    /// Рахунок витрат (придбана послуга) чи доходу (реалізація) з аналітикою.
    pub side: Side,
}

/// Рахунок із субконто, заповненими за довідником значень.
fn posting(c: &Connection, account: &str, values: &[(&str, &Value)]) -> Result<Posting> {
    let mut p = Posting::new(
        c,
        &Side {
            account: account.into(),
            ..Side::default()
        },
    )?;
    for (_, value, source) in &mut p.dims {
        if let Values::Catalog(name) = source {
            if let Some((_, v)) = values.iter().find(|(n, _)| n == name) {
                *value = (*v).clone();
            }
        }
    }
    Ok(p)
}

fn document_dim(p: &Posting) -> Option<usize> {
    p.dims.iter().position(|(_, _, s)| *s == Values::Documents)
}

fn reference(text: &str, what: &str) -> Result<Value> {
    if text.is_empty() {
        return Err(Error(format!("Вкажіть {what}.")));
    }
    unkey(text)
}

/// Чи ведеться на рахунку сума окремо по складах.
fn sums_by_store(c: &Connection, account: &[u8]) -> Result<bool> {
    let Some(id) = input::dim_table(c, account)? else {
        return Ok(true);
    };
    let t = meta::by_id(c, id, String::new())?;
    for kind in input::kinds_of(c, account)? {
        if values_of(c, &kind)? == Values::Catalog(STORES.into()) {
            let flag: Option<Option<i64>> = c
                .query_row(
                    &format!(
                        "SELECT {} FROM t{id} WHERE {} = ?1 AND {} = ?2",
                        t.sql("Суммовой"),
                        t.sql("_Owner"),
                        t.sql("DimKind")
                    ),
                    (account, &kind),
                    |r| r.get(0),
                )
                .optional()?;
            return Ok(flag.flatten() != Some(0));
        }
    }
    Ok(false)
}

/// Одноразово переносить податкове призначення з регістру 1С у проводки.
pub(crate) fn taxes(c: &Connection) -> Result<()> {
    let done: Option<i64> = c
        .query_row("SELECT 1 FROM settings WHERE key = 'tax.filled'", [], |r| {
            r.get(0)
        })
        .optional()?;
    if done.is_some() {
        return Ok(());
    }
    let register: Option<i64> = c
        .query_row(
            "SELECT t.id FROM src_table t JOIN src_column k ON k.table_id = t.id
             WHERE t.sql_name LIKE 'AccRg%' AND t.sql_name NOT LIKE 'AccRgED%'
                 AND k.name = 'НалоговоеНазначениеDt'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let tx = c.unchecked_transaction()?;
    if let Some(id) = register {
        let t = meta::by_id(&tx, id, String::new())?;
        let (doc, line) = (t.sql("Recorder"), t.sql("LineNo"));
        tx.execute_batch(&format!(
            "CREATE INDEX register_line ON t{id} ({doc}, {line});
             UPDATE entry SET tax_dt = r.{}, tax_ct = r.{}
                 FROM t{id} AS r WHERE r.{doc} = entry.doc AND r.{line} = entry.line;
             DROP INDEX register_line;",
            t.sql("НалоговоеНазначениеDt"),
            t.sql("НалоговоеНазначениеCt"),
        ))?;
    }
    tx.execute(
        "INSERT INTO settings (key, value) VALUES ('tax.filled', '1')",
        [],
    )?;
    tx.commit()?;
    Ok(())
}

/// Залишок партії: кількість (тисячні) та сума (копійки).
#[derive(Debug)]
struct Batch {
    document: Value,
    quantity: i64,
    amount: i64,
    date: String,
}

/// Партії товарів на складі на момент `period`, для кожного — у порядку ФІФО.
/// Залишки з іншим податковим призначенням, ніж `tax`, не беруться.
/// Рахунок переглядається один раз незалежно від кількості товарів.
fn batches(
    c: &Connection,
    from: &Posting,
    items: &[Value],
    store: &Value,
    period: &str,
    by_store: bool,
    tax: &Value,
) -> Result<Vec<Vec<Batch>>> {
    let dim = |name: &str| {
        from.dims
            .iter()
            .find(|(_, _, s)| matches!(s, Values::Catalog(n) if n == name))
            .map(|(k, ..)| k.clone())
    };
    let item_kind =
        dim(ITEMS).ok_or_else(|| Error("На рахунку немає обліку номенклатури.".into()))?;
    let store_kind = dim(STORES);
    let batch_kind = document_dim(from)
        .map(|at| from.dims[at].0.clone())
        .ok_or_else(|| Error("На рахунку немає обліку партій.".into()))?;
    // партія → кількість і сума на складі, сума й кількість усюди (партій бувають тисячі)
    let mut found: Vec<HashMap<Vec<u8>, [i64; 4]>> = vec![HashMap::new(); items.len()];
    let list: Vec<String> = (0..items.len()).map(|i| format!("?{}", i + 8)).collect();
    for (column, side, quantity, sign) in [("dt", 0, "qty_dt", 1i64), ("ct", 1, "qty_ct", -1)] {
        let here = if store_kind.is_some() {
            "w.value IS ?4"
        } else {
            "1"
        };
        let mut q = c.prepare(&format!(
            "SELECT i.value, b.value,
                    sum(CASE WHEN {here} THEN ifnull(e.{quantity}, 0) ELSE 0 END),
                    sum(CASE WHEN {here} THEN e.amount ELSE 0 END),
                    sum(e.amount), sum(ifnull(e.{quantity}, 0))
             FROM entry e
             CROSS JOIN entry_dim i ON i.doc = e.doc AND i.line = e.line AND i.side = {side}
                 AND i.kind = ?2 AND i.value IN ({})
             CROSS JOIN entry_dim b ON b.doc = e.doc AND b.line = e.line AND b.side = {side}
                 AND b.kind = ?3
             LEFT JOIN entry_dim w ON w.doc = e.doc AND w.line = e.line AND w.side = {side}
                 AND w.kind = ?5
             WHERE e.{column} = ?1 AND e.active = 1 AND e.period <= ?6
                 AND (?7 IS NULL OR e.tax_{column} IS ?7)
             GROUP BY i.value, b.value",
            list.join(",")
        ))?;
        let fixed = [
            Value::Blob(from.account.clone()),
            Value::Blob(item_kind.clone()),
            Value::Blob(batch_kind.clone()),
            store.clone(),
            store_kind.clone().map_or(Value::Null, Value::Blob),
            Value::Text(period.into()),
            tax.clone(),
        ];
        let mut rows = q.query(params_from_iter(fixed.iter().chain(items)))?;
        while let Some(r) = rows.next()? {
            let item: Value = r.get(0)?;
            let Some(slot) = items.iter().position(|i| *i == item) else {
                continue;
            };
            let Value::Blob(document) = r.get(1)? else {
                continue;
            };
            let sums: [i64; 4] = [r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?];
            let totals = found[slot].entry(document).or_default();
            for (total, s) in totals.iter_mut().zip(sums) {
                *total += sign * s;
            }
        }
    }
    let mut dated =
        c.prepare("SELECT period FROM entry WHERE doc = ?1 ORDER BY +period LIMIT 1")?;
    let mut out = Vec::new();
    for list in found {
        let mut ordered = Vec::new();
        for (document, [quantity, here, all, all_quantity]) in list {
            if quantity <= 0 {
                continue;
            }
            let document = Value::Blob(document);
            // без сумового обліку по складах сума береться з усієї партії пропорційно
            let amount = if by_store {
                here
            } else if all_quantity <= 0 {
                all
            } else {
                share(all, quantity, all_quantity)
            };
            let date: Option<String> = dated.query_row([&document], |r| r.get(0)).optional()?;
            ordered.push(Batch {
                document,
                quantity,
                amount,
                date: date.unwrap_or_default(),
            });
        }
        ordered.sort_by_cached_key(|b| match &b.document {
            Value::Blob(id) => (b.date.clone(), id.clone()),
            _ => (b.date.clone(), Vec::new()),
        });
        out.push(ordered);
    }
    Ok(out)
}

/// `amount × part / whole` з округленням до копійки.
fn share(amount: i64, part: i64, whole: i64) -> i64 {
    let (a, p, w) = (i128::from(amount), i128::from(part), i128::from(whole));
    ((2 * a * p + a.signum() * w) / (2 * w)) as i64
}

/// Забирає `quantity` з партій: (партія, кількість, сума).
fn take(batches: &mut [Batch], quantity: i64) -> Option<Vec<(Value, i64, i64)>> {
    let mut rest = quantity;
    let mut out = Vec::new();
    for b in batches.iter_mut() {
        if rest == 0 {
            break;
        }
        if b.quantity <= 0 {
            continue;
        }
        let q = rest.min(b.quantity);
        let sum = share(b.amount, q, b.quantity);
        b.quantity -= q;
        b.amount -= sum;
        rest -= q;
        out.push((b.document.clone(), q, sum));
    }
    (rest == 0).then_some(out)
}

/// Реквізити з останнього рядка такої самої номенклатури: одиниця, податкове призначення тощо.
fn like_item(
    c: &Connection,
    part: &Table,
    item: &Value,
    source: &Value,
) -> Result<HashMap<String, Value>> {
    if *source == Value::Null {
        return Ok(HashMap::new());
    }
    Ok(choose(part.rows(c, ITEMS, item)?, source))
}

/// Рядок лише з документа-підстави. Чужий рядок не є запасним варіантом.
fn choose(mut rows: Vec<HashMap<String, Value>>, source: &Value) -> HashMap<String, Value> {
    let own = rows
        .iter()
        .position(|r| *source != Value::Null && r.get("_Owner") == Some(source));
    match own {
        Some(i) => rows.swap_remove(i),
        None => HashMap::new(),
    }
}

fn add_part<'a>(
    c: &Connection,
    part: &Table,
    item: &Value,
    source: &Value,
    inherit: &[&'a str],
    mut values: Vec<(&'a str, Value)>,
) -> Result<()> {
    let old = like_item(c, part, item, source)?;
    for name in inherit {
        if let Some(v) = old.get(*name) {
            values.push((name, v.clone()));
        }
    }
    part.insert(c, values)
}

/// Реквізити товару, які можна успадкувати з підстави.
fn inherited(tax: &Value) -> Vec<&'static str> {
    let mut out = vec!["ЕдиницаИзмерения", "СтавкаНДС", "СхемаРеализации"];
    if *tax == Value::Null {
        out.push(TAX);
    }
    out
}

const TAX: &str = "НалоговоеНазначение";

/// Податкове призначення рядка.
fn tax_of(
    c: &Connection,
    part: &Option<Table>,
    item: &Value,
    row: &Row,
    source: &Value,
) -> Result<Value> {
    if !row.tax.is_empty() {
        return unkey(&row.tax);
    }
    Ok(match part {
        Some(part) => like_item(c, part, item, source)?
            .remove(TAX)
            .unwrap_or(Value::Null),
        None => Value::Null,
    })
}

/// Зміст проводки товарного документа — тими самими словами, що в 1С.
fn content(scheme: Scheme, service: bool) -> &'static str {
    match scheme {
        Scheme::Transfer => "Переміщення ТМЦ",
        Scheme::WriteOff => "Списані ТМЦ",
        Scheme::Sale => "Надання послуг",
        _ if service => "Послуги",
        _ => "Оприбутковані ТМЦ",
    }
}

/// Проводить документ і повертає реквізити його шапки.
pub(crate) fn post<'a>(
    c: &Connection,
    form: &Form,
    table: &Table,
    input: &Input,
    id: &[u8],
    period: &str,
) -> Result<Vec<(&'a str, Value)>> {
    let goods = input
        .goods
        .as_ref()
        .ok_or_else(|| Error("Заповніть документ.".into()))?;
    if goods.rows.is_empty() {
        return Err(Error("Додайте хоча б один рядок.".into()));
    }
    let doc = Value::Blob(id.to_vec());
    let organization = usual(c, table, "Организация")?;
    let source = match input.source.as_str() {
        "" => Value::Null,
        s => Value::Blob(unhex(s)?),
    };
    let operation = match input.operation.as_str() {
        "" => Value::Null,
        o => Value::Blob(unhex(o)?),
    };
    let part = |name: &str| meta::table(c, &format!("{}.{name}", form.name), None);
    let (goods_part, services_part) = (part(GOODS)?, part(SERVICES)?);
    let optional = |text: &str| -> Result<Value> {
        Ok(match text {
            "" => Value::Null,
            t => unkey(t)?,
        })
    };
    let warehouse = optional(&goods.warehouse)?;
    let warehouse_to = optional(&goods.warehouse_to)?;
    let counterparty = optional(&goods.counterparty)?;
    let contract = optional(&goods.contract)?;

    let mut line = 0i64;
    let mut total = 0i64;
    // партії зчитуються раз на рахунок: наступні рядки бачать уже забране
    let mut stock: HashMap<(String, String, String), Vec<Batch>> = HashMap::new();
    for (index, row) in goods.rows.iter().enumerate() {
        let number = index as i64 + 1;
        let at = |message: &str| Error(format!("Рядок {number}: {message}"));
        let quantity = parse_scaled(&row.quantity, 3)?;
        match form.scheme {
            Scheme::Transfer | Scheme::WriteOff => {
                if quantity <= 0 {
                    return Err(at("вкажіть кількість."));
                }
                reference(&goods.warehouse, "склад")?;
                let item = reference(&row.item, "номенклатуру")?;
                let from = posting(c, &row.account, &[(ITEMS, &item), (STORES, &warehouse)])?;
                let by_store = sums_by_store(c, &from.account)?;
                let tax = tax_of(c, &goods_part, &item, row, &source)?;
                let tax_key = format!("{tax:?}");
                let cache = (row.account.clone(), row.item.clone(), tax_key.clone());
                if !stock.contains_key(&cache) {
                    // усі товари з цього рахунку з тим самим призначенням — одним проходом
                    let mut keys: Vec<&String> = vec![&row.item];
                    for other in &goods.rows {
                        if other.account == row.account && !other.item.is_empty() {
                            let item = unkey(&other.item)?;
                            if format!("{:?}", tax_of(c, &goods_part, &item, other, &source)?)
                                == tax_key
                            {
                                keys.push(&other.item);
                            }
                        }
                    }
                    keys.sort();
                    keys.dedup();
                    let items = keys.iter().map(|k| unkey(k)).collect::<Result<Vec<_>>>()?;
                    let found = batches(c, &from, &items, &warehouse, period, by_store, &tax)?;
                    for (key, list) in keys.into_iter().zip(found) {
                        stock.insert((row.account.clone(), key.clone(), tax_key.clone()), list);
                    }
                }
                let list = stock.get_mut(&cache).ok_or_else(|| at("немає залишків."))?;
                let have: i64 = list.iter().map(|b| b.quantity).sum();
                let Some(taken) = take(list, quantity) else {
                    return Err(at(&format!(
                        "на складі лише {} з {} («{}»).",
                        scaled(have, 3),
                        scaled(quantity, 3),
                        shown(c, (&item).into())?
                    )));
                };
                let transfer = form.scheme == Scheme::Transfer;
                let to_account = match (transfer, row.account_to.as_str()) {
                    (true, "") => row.account.clone(),
                    (true, a) => a.into(),
                    (false, _) => goods.expense.account.clone(),
                };
                if transfer {
                    reference(&goods.warehouse_to, "склад-отримувач")?;
                }
                for (batch, q, sum) in taken {
                    let mut ct = from.clone();
                    ct.quantity = Some(q);
                    ct.tax = tax.clone();
                    let batch_at = document_dim(&ct).ok_or_else(|| at("немає обліку партій."))?;
                    ct.dims[batch_at].1 = batch.clone();
                    let (dt, sum) = if transfer {
                        let mut dt =
                            posting(c, &to_account, &[(ITEMS, &item), (STORES, &warehouse_to)])?;
                        dt.quantity = Some(q);
                        dt.tax = tax.clone();
                        if let Some(at) = document_dim(&dt) {
                            dt.dims[at].1 = batch;
                        }
                        // між складами без сумового обліку сума не рухається
                        let same = dt.account == ct.account && !by_store;
                        (dt, if same { 0 } else { sum })
                    } else {
                        (Posting::new(c, &goods.expense)?, sum)
                    };
                    line += 1;
                    total += sum;
                    entry(
                        c,
                        period,
                        id,
                        line,
                        &dt,
                        &ct,
                        sum,
                        &organization,
                        content(form.scheme, false),
                    )?;
                }
                if let Some(table) = &goods_part {
                    let mut values = vec![
                        ("_Owner", doc.clone()),
                        ("LineNo", Value::Integer(number)),
                        ("Номенклатура", item.clone()),
                        ("Количество", Value::Integer(quantity)),
                        ("Коэффициент", Value::Integer(1000)),
                        ("СчетУчетаБУ", Value::Blob(from.account.clone())),
                    ];
                    if transfer {
                        values.push(("НовыйСчетУчетаБУ", Value::Blob(unhex(&to_account)?)));
                    }
                    if tax != Value::Null {
                        values.push((TAX, tax.clone()));
                    }
                    add_part(c, table, &item, &source, &inherited(&tax), values)?;
                }
            }
            Scheme::Purchase | Scheme::Sale => {
                let amount = parse_scaled(&row.amount, 2)?;
                if amount <= 0 {
                    return Err(at("вкажіть суму."));
                }
                reference(&goods.counterparty, "контрагента")?;
                reference(&goods.contract, "договір")?;
                let sale = form.scheme == Scheme::Sale;
                if sale && !row.service {
                    return Err(at("реалізація товарів ще не підтримується, лише послуг."));
                }
                let item = optional(&row.item)?;
                let settlement = posting(
                    c,
                    &goods.settlement,
                    &[(PARTNERS, &counterparty), (CONTRACTS, &contract)],
                )?;
                let other = if row.service {
                    Posting::new(c, &row.side)?
                } else {
                    reference(&goods.warehouse, "склад")?;
                    reference(&row.item, "номенклатуру")?;
                    if quantity <= 0 {
                        return Err(at("вкажіть кількість."));
                    }
                    let mut p = posting(c, &row.account, &[(ITEMS, &item), (STORES, &warehouse)])?;
                    p.quantity = Some(quantity);
                    p.tax = tax_of(c, &goods_part, &item, row, &source)?;
                    // нова партія — сам документ надходження
                    if let Some(at) = document_dim(&p) {
                        p.dims[at].1 = doc.clone();
                    }
                    p
                };
                let since: String = c.query_row(
                    "SELECT date(?1, ?2)",
                    (&period[..10], format!("-{ADVANCE_DAYS} days")),
                    |r| r.get(0),
                )?;
                // залік авансу: частина суми лягає на документи, якими платили наперед.
                // Реалізація, як і в 1С, веде борг на самому документі.
                let split = match document_dim(&settlement) {
                    Some(at) if sale => vec![(Some((at, doc.clone())), amount)],
                    Some(at) => settle(c, &settlement, at, 1, period, amount, id, &since)?
                        .into_iter()
                        .map(|(d, sum)| (Some((at, d)), sum))
                        .collect(),
                    None => vec![(None, amount)],
                };
                let mut done = 0i64;
                let mut done_quantity = 0i64;
                for (settled, sum) in split {
                    done += sum;
                    let mut s = settlement.clone();
                    if let Some((at, document)) = settled {
                        s.dims[at].1 = document;
                    }
                    let mut o = other.clone();
                    if let Some(q) = o.quantity {
                        // кількість ділиться пропорційно сумі; остання частина забирає залишок
                        let upto = share(q, done, amount);
                        o.quantity = Some(upto - done_quantity);
                        done_quantity = upto;
                    }
                    let (dt, ct) = if sale { (&s, &o) } else { (&o, &s) };
                    line += 1;
                    entry(
                        c,
                        period,
                        id,
                        line,
                        dt,
                        ct,
                        sum,
                        &organization,
                        content(form.scheme, row.service),
                    )?;
                }
                total += amount;
                let target = if row.service {
                    &services_part
                } else {
                    &goods_part
                };
                if let Some(table) = target {
                    let price = if quantity > 0 {
                        share(amount, 1000, quantity)
                    } else {
                        amount
                    };
                    let mut values = vec![
                        ("_Owner", doc.clone()),
                        ("LineNo", Value::Integer(number)),
                        ("Номенклатура", item.clone()),
                        ("Количество", Value::Integer(quantity)),
                        ("Цена", Value::Integer(price)),
                        ("Сумма", Value::Integer(amount)),
                    ];
                    if row.service {
                        values.push(("Содержание", Value::Text(shown(c, (&item).into())?)));
                        let account = Value::Blob(unhex(&row.side.account)?);
                        let field = if sale {
                            "СчетДоходовБУ"
                        } else {
                            "СчетЗатрат"
                        };
                        values.push((field, account));
                    } else {
                        values.push(("Коэффициент", Value::Integer(1000)));
                        values.push(("СчетУчетаБУ", Value::Blob(unhex(&row.account)?)));
                    }
                    let tax = tax_of(c, target, &item, row, &source)?;
                    if tax != Value::Null {
                        values.push((TAX, tax.clone()));
                    }
                    add_part(c, table, &item, &source, &inherited(&tax), values)?;
                }
            }
            Scheme::Money | Scheme::Manual | Scheme::Salary | Scheme::Sheet => {
                return Err(at("це не товарний документ."))
            }
        }
    }

    let mut header = vec![("Организация", organization), ("ВидОперации", operation)];
    match form.scheme {
        Scheme::Transfer => header.extend([
            ("СкладОтправитель", warehouse),
            ("СкладПолучатель", warehouse_to),
        ]),
        Scheme::WriteOff => header.extend([
            ("Склад", warehouse),
            ("СчетДт", Value::Blob(unhex(&goods.expense.account)?)),
        ]),
        _ => header.extend([
            ("Склад", warehouse),
            ("Контрагент", counterparty),
            ("ДоговорКонтрагента", contract),
            (
                "СчетУчетаРасчетовСКонтрагентом",
                Value::Blob(unhex(&goods.settlement)?),
            ),
            ("СуммаДокумента", Value::Integer(total)),
            ("ВалютаДокумента", usual(c, table, "ВалютаДокумента")?),
            ("КурсВзаиморасчетов", Value::Integer(10_000)),
            ("КратностьВзаиморасчетов", Value::Integer(1)),
        ]),
    }
    if form.scheme == Scheme::WriteOff {
        let values = Posting::new(c, &goods.expense)?;
        for (name, dim) in ["СубконтоДт1", "СубконтоДт2"].iter().zip(values.dims)
        {
            header.push((name, dim.1));
        }
    }
    Ok(header)
}

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::Blob(b)) if b.iter().any(|x| *x != 0) => key((&Value::Blob(b.clone())).into()),
        _ => String::new(),
    }
}

fn account(value: Option<&Value>) -> String {
    match value {
        Some(Value::Blob(b)) if b.iter().any(|x| *x != 0) => hex(b),
        _ => String::new(),
    }
}

fn number(value: Option<&Value>, scale: u32) -> String {
    match value {
        Some(Value::Integer(n)) if *n != 0 => scaled(*n, scale).replace('\u{a0}', ""),
        _ => String::new(),
    }
}

/// Сторона проводки наявного документа як заготовка для рядка.
fn side_of(c: &Connection, id: &Value, account: &str, side: i64) -> Result<Side> {
    let column = if side == 0 { "dt" } else { "ct" };
    let line: Option<i64> = c
        .query_row(
            &format!(
                "SELECT line FROM entry WHERE doc = ?1 AND {column} = ?2 ORDER BY line LIMIT 1"
            ),
            (id, unhex(account)?),
            |r| r.get(0),
        )
        .optional()?;
    let mut out = Side {
        account: account.into(),
        ..Side::default()
    };
    let Some(line) = line else {
        return Ok(out);
    };
    let found: Vec<(Vec<u8>, Value)> = c
        .prepare(
            "SELECT kind, value FROM entry_dim WHERE doc = ?1 AND line = ?2 AND side = ?3
             ORDER BY rowid",
        )?
        .query_map((id, line, side), |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    for (kind, value) in found {
        out.dims.push(input::Dim {
            kind: hex(&kind),
            value: text(Some(&value)),
            title: shown(c, (&value).into())?,
        });
    }
    Ok(out)
}

/// Читає наявний документ у вигляді, придатному для копіювання.
pub(crate) fn read(c: &Connection, form: &Form, table: &Table, id: &Value) -> Result<Goods> {
    let head = table.rows(c, "ID", id)?.pop().unwrap_or_default();
    let get = |name: &str| head.get(name);
    let mut goods = Goods {
        warehouse: text(get(if form.scheme == Scheme::Transfer {
            "СкладОтправитель"
        } else {
            "Склад"
        })),
        warehouse_to: text(get("СкладПолучатель")),
        counterparty: text(get("Контрагент")),
        contract: text(get("ДоговорКонтрагента")),
        settlement: account(get("СчетУчетаРасчетовСКонтрагентом")),
        ..Goods::default()
    };
    if form.scheme == Scheme::WriteOff {
        goods.expense = side_of(c, id, &account(get("СчетДт")), 0)?;
    }
    for (name, service) in [(GOODS, false), (SERVICES, true)] {
        let Some(part) = meta::table(c, &format!("{}.{name}", form.name), None)? else {
            continue;
        };
        for r in part.rows(c, "_Owner", id)? {
            let get = |name: &str| r.get(name);
            let mut row = Row {
                service,
                item: text(get(ITEMS)),
                account: account(get("СчетУчетаБУ")),
                account_to: account(get("НовыйСчетУчетаБУ")),
                tax: text(get(TAX)),
                quantity: number(get("Количество"), 3),
                amount: number(get("Сумма"), 2),
                side: Side::default(),
            };
            // кількість у документі може бути в іншій одиниці
            if let (Some(Value::Integer(q)), Some(Value::Integer(k))) =
                (get("Количество"), get("Коэффициент"))
            {
                if !service && *k > 0 && *k != 1000 {
                    row.quantity = scaled(share(*q, *k, 1000), 3).replace('\u{a0}', "");
                }
            }
            if service {
                let (field, side) = if form.scheme == Scheme::Sale {
                    ("СчетДоходовБУ", 1)
                } else {
                    ("СчетЗатрат", 0)
                };
                let mut used = account(get(field));
                if used.is_empty() {
                    // рахунок доходу визначається з проводок
                    let column = if side == 0 { "dt" } else { "ct" };
                    let found: Option<Vec<u8>> = c
                        .query_row(
                            &format!(
                                "SELECT {column} FROM entry WHERE doc = ?1 ORDER BY line LIMIT 1"
                            ),
                            [id],
                            |r| r.get(0),
                        )
                        .optional()?;
                    used = found.map_or(String::new(), |b| hex(&b));
                }
                if !used.is_empty() {
                    row.side = side_of(c, id, &used, side)?;
                }
            }
            goods.rows.push(row);
        }
    }
    Ok(goods)
}

/// Назви всіх вибраних значень.
pub(crate) fn titles(c: &Connection, goods: &Goods) -> Result<BTreeMap<String, String>> {
    let mut keys = vec![
        &goods.warehouse,
        &goods.warehouse_to,
        &goods.counterparty,
        &goods.contract,
    ];
    keys.extend(goods.rows.iter().map(|r| &r.item));
    let sides = std::iter::once(&goods.expense).chain(goods.rows.iter().map(|r| &r.side));
    keys.extend(sides.flat_map(|s| s.dims.iter().map(|d| &d.value)));
    let mut out = BTreeMap::new();
    for k in keys {
        if !k.is_empty() {
            let value = unkey(k)?;
            out.insert(k.clone(), shown(c, (&value).into())?);
        }
    }
    Ok(out)
}

/// Порожній документ зі складами та рахунками, як в останньому такому.
pub(crate) fn blank(
    c: &Connection,
    form: &Form,
    table: &Table,
) -> Result<(Goods, BTreeMap<String, String>)> {
    let last: Option<Value> = c
        .query_row(
            &format!(
                "SELECT {id} FROM t{} WHERE EXISTS
                     (SELECT 1 FROM entry WHERE doc = {id} AND active = 1)
                 ORDER BY {} DESC LIMIT 1",
                table.id,
                table.sql("Date_Time"),
                id = table.sql("ID"),
            ),
            [],
            |r| r.get(0),
        )
        .optional()?;
    let mut goods = match &last {
        Some(id) => read(c, form, table, id)?,
        None => Goods::default(),
    };
    // з останнього документа беруться звички, а не зміст
    let mut row = goods.rows.first().cloned().unwrap_or_default();
    row.item.clear();
    row.tax.clear();
    row.quantity.clear();
    row.amount.clear();
    row.service = row.service || form.scheme == Scheme::Sale;
    if matches!(form.scheme, Scheme::Purchase | Scheme::Sale) {
        goods.counterparty.clear();
        goods.contract.clear();
    }
    goods.rows = vec![row];
    let titles = titles(c, &goods)?;
    Ok((goods, titles))
}

#[cfg(test)]
mod choose_tests {
    use super::*;

    #[test]
    fn a_copy_takes_the_line_of_its_source() {
        let row = |owner: u8, rate: i64| -> HashMap<String, Value> {
            [
                ("_Owner".to_string(), Value::Blob(vec![owner])),
                ("rate".to_string(), Value::Integer(rate)),
            ]
            .into()
        };
        let rows = || vec![row(1, 0), row(2, 20)];
        let source = Value::Blob(vec![1]);
        assert_eq!(choose(rows(), &source)["rate"], Value::Integer(0));
        assert!(choose(rows(), &Value::Null).is_empty());
        assert!(choose(rows(), &Value::Blob(vec![3])).is_empty());
    }
}
