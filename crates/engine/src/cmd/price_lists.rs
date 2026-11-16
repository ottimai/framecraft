//! Price lists: what a window style sells for at each of a set of sizes. `catalog.createPriceList`
//! prices a job's position at every width and height asked for and keeps the result in the
//! catalog, optionally for one customer with that customer's discount; `catalog.priceLists` opens
//! the Database window on them.
//!
//! Each size is worked out as a job of that one position, resized, with the job's prices and
//! percentages and the catalog the list is kept in, so a price list says what an estimate of that
//! window would.

use framecraft_calc::{calc_job, money};
use framecraft_catalog::MAX_PRICE_LIST_SIZES;
use framecraft_geom::limits;
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::cmd::database::{edit, open};
use crate::cmd::position::target;
use crate::params::{get, opt_num, opt_string, req_string};
use crate::{EngineError, Result, Session, bad, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!("catalog.priceLists", "Price lists", "{catalog? (default: the active job's)}", false, |s, p| open(s, p, "catalog.priceLists")),
        spec!(
            "catalog.createPriceList",
            "Create price list",
            "{code, name?, id? (the position priced; default: the selected one), widths (mm; a list, or text such as `600 800 1000` or `600-1800/200` for 600 to 1800 every 200), heights (mm; the same way), customer? (empty: every customer), discount_pct? (the customer's discount off the list, %), catalog? (where it is kept and whose prices it uses; default: the job's, which must not be the bundled demo; the same code replaces it)}",
            false,
            create
        ),
    ]
}

/// The most prices one list holds.
const MAX_CELLS: usize = MAX_PRICE_LIST_SIZES * MAX_PRICE_LIST_SIZES;

/// Sizes from a list of numbers, or from text: numbers and `from-to/step` ranges, separated by
/// spaces, commas or semicolons. Sorted, without repeats.
fn sizes(cmd: &str, p: &Value, key: &str) -> Result<Vec<f64>> {
    let bad_size = |what: &str| bad(cmd, format!("`{key}`: {what}"));
    let mut out: Vec<f64> = Vec::new();
    let push = |v: f64, out: &mut Vec<f64>| -> Result<()> {
        if !v.is_finite() || !(1.0..=limits::MAX_LENGTH_MM).contains(&v) {
            return Err(bad_size(&format!("{v} is not a size from 1 to {} mm", limits::MAX_LENGTH_MM)));
        }
        if out.len() >= MAX_PRICE_LIST_SIZES {
            return Err(bad_size(&format!("at most {MAX_PRICE_LIST_SIZES} sizes")));
        }
        out.push(v);
        Ok(())
    };
    match get(p, key) {
        Some(Value::Array(a)) => {
            for v in a {
                let n = crate::params::f64_of(v).ok_or_else(|| bad_size("every size must be a number"))?;
                push(n, &mut out)?;
            }
        }
        Some(Value::Number(n)) => push(n.as_f64().unwrap_or(f64::NAN), &mut out)?,
        Some(Value::String(t)) => {
            for tok in t.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|x| !x.is_empty()) {
                let num = |x: &str| x.trim().trim_end_matches("mm").trim().parse::<f64>().ok().filter(|f| f.is_finite());
                match tok.split_once('-') {
                    Some((from, rest)) if !from.is_empty() => {
                        let (to, step) = rest.split_once('/').ok_or_else(|| bad_size(&format!("`{tok}`: a range is from-to/step")))?;
                        let (Some(from), Some(to), Some(step)) = (num(from), num(to), num(step)) else {
                            return Err(bad_size(&format!("`{tok}` is not a range of numbers")));
                        };
                        if step < 1.0 || to < from {
                            return Err(bad_size(&format!("`{tok}`: the step must be at least 1 and the range ascending")));
                        }
                        let mut v = from;
                        while v <= to + 1e-9 {
                            push(v, &mut out)?;
                            v += step;
                        }
                    }
                    _ => push(num(tok).ok_or_else(|| bad_size(&format!("`{tok}` is not a number")))?, &mut out)?,
                }
            }
        }
        Some(_) => return Err(bad_size("give a list of sizes or text such as `600 800 1000`")),
        None => return Err(bad(cmd, format!("`{key}` is required"))),
    }
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    if out.is_empty() {
        return Err(bad_size("no sizes"));
    }
    Ok(out)
}

fn create(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "catalog.createPriceList";
    let code = req_string(cmd, p, "code")?.trim().to_string();
    if code.is_empty() {
        return Err(bad(cmd, "`code` is empty"));
    }
    let widths = sizes(cmd, p, "widths")?;
    let heights = sizes(cmd, p, "heights")?;
    if widths.len() * heights.len() > MAX_CELLS {
        return Err(bad(cmd, format!("at most {MAX_CELLS} prices")));
    }
    let customer = opt_string(cmd, p, "customer")?.map(|c| c.trim().to_string()).unwrap_or_default();
    let discount = opt_num(cmd, p, "discount_pct")?.unwrap_or(0.0);
    if !(0.0..=100.0).contains(&discount) {
        return Err(bad(cmd, "`discount_pct` must be from 0 to 100"));
    }
    let id = target(s, cmd, p)?;
    let doc = s.doc()?;
    let position = doc.job.position(id)?.clone();
    let mut job = doc.job.clone();
    // Priced with the catalog it is kept in: the job's unless another is named.
    let target_catalog = match opt_string(cmd, p, "catalog")? {
        Some(c) if !c.trim().is_empty() => c.trim().to_string(),
        _ => doc.catalog.id.clone(),
    };
    let catalog = s.catalog(&target_catalog)?;
    if catalog.series(&position.series).is_err() {
        return Err(bad(cmd, format!("catalog `{target_catalog}` has no series `{}`", position.series)));
    }
    let name = match opt_string(cmd, p, "name")? {
        Some(n) if !n.trim().is_empty() => n.trim().to_string(),
        _ => format!("{} {}", position.series, position.code),
    };

    // Each size: the job with only this window, once, at that size.
    let mut prices = Vec::with_capacity(heights.len());
    for h in &heights {
        let mut row = Vec::with_capacity(widths.len());
        for w in &widths {
            let mut one = position.clone();
            one.qty = 1;
            one.style.resize(*w, *h).map_err(|e| bad(cmd, format!("{w} × {h} mm: {e}")))?;
            job.positions = std::iter::once(one).collect();
            let c = calc_job(&job, &catalog).map_err(|e| bad(cmd, format!("{w} × {h} mm: {e}")))?;
            let unit = c.positions.first().map(|pc| pc.unit_price).ok_or_else(|| EngineError::Other("nothing was priced".into()))?;
            row.push(money(unit));
        }
        prices.push(row);
    }

    // A note for the fabricator, in the interface language like a default name; the CLI and
    // scripts write it in English.
    let default = framecraft_i18n::tr("(default)");
    let pick = |v: &str| if v.is_empty() { default.to_string() } else { v.to_string() };
    let source = framecraft_i18n::trf(
        "position {code} ({width} × {height} mm): series {series}, colour {colour}, glass {glass}",
        &[
            ("code", &position.code),
            ("width", &position.style.width),
            ("height", &position.style.height),
            ("series", &position.series),
            ("colour", &pick(&position.colour)),
            ("glass", &pick(&position.glass)),
        ],
    );
    let record = json!({
        "code": code,
        "name": name,
        "series": position.series,
        "source": source,
        "customer": customer,
        "discount_pct": discount,
        "widths": widths,
        "heights": heights,
        "prices": prices,
    });

    // The same code is priced again.
    let ep = json!({"catalog": target_catalog});
    let replaced = edit(s, cmd, &ep, |cat| {
        let obj = cat.as_object_mut().ok_or_else(|| EngineError::Other("a catalog is not an object".into()))?;
        let list = obj.entry("price_lists").or_insert_with(|| Value::Array(Vec::new()));
        let list = list.as_array_mut().ok_or_else(|| EngineError::Other("`price_lists` is not a list".into()))?;
        match list.iter_mut().find(|r| r.get("code").and_then(Value::as_str) == Some(code.as_str())) {
            Some(slot) => {
                *slot = record.clone();
                Ok(json!(true))
            }
            None => {
                if list.len() >= limits::MAX_CATALOG_ITEMS {
                    return Err(bad(cmd, "price_lists is full"));
                }
                list.push(record.clone());
                Ok(json!(false))
            }
        }
    })?;
    Ok(json!({
        "catalog": target_catalog,
        "code": code,
        "name": name,
        "currency": catalog.currency,
        "replaced": replaced,
        "customer": customer,
        "discount_pct": discount,
        "widths": widths,
        "heights": heights,
        "prices": prices,
    }))
}
