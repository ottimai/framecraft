//! The calculation: a job's bill of materials and costs, the bar optimisation, the estimate's
//! price cascade, one position's materials and its thermal transmittance.
//!
//! Nothing here edits the job; every figure is worked out again from the job and its catalog.

use framecraft_calc::{BarGroup, JobCalc, bom, calc_job, money};
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::cmd::job::to_json;
use crate::cmd::position::target;
use crate::{Result, Session, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!("calc.calculate", "Calculate", "{}", false, calculate),
        spec!("calc.optimize", "Optimize", "{}", false, optimize),
        spec!("calc.estimate", "Estimate", "{}", false, estimate),
        spec!("calc.position", "Item materials", "{id? (default: the selected position)}", false, position),
        spec!("calc.thermal", "Thermal transmittance", "{id?}", false, thermal),
    ]
}

fn job_calc(s: &Session) -> Result<JobCalc> {
    let doc = s.doc()?;
    Ok(calc_job(&doc.job, &doc.catalog)?)
}

fn group(g: &BarGroup) -> Value {
    let plan = &g.plan;
    let used = if plan.gross > 0.0 { money(plan.net / plan.gross * 100.0) } else { 0.0 };
    json!({
        "series": g.series,
        "profile": g.profile,
        "description": g.description,
        "colour": g.colour,
        "colourIn": g.colour_in,
        "barLength": plan.stock.bar_length,
        "bars": plan.bars.len(),
        "pieces": g.pieces.iter().map(|p| u64::from(p.qty)).sum::<u64>(),
        "unplaced": plan.unplaced.iter().map(|(_, n)| u64::from(*n)).sum::<u64>(),
        "net": g.net,
        "gross": g.gross,
        "scrap": g.scrap,
        "offcuts": plan.offcuts,
        "usedPct": used,
        "raw": g.raw,
        "treated": g.treated,
    })
}

fn calculate(s: &mut Session, _p: &Value) -> Result<Value> {
    let c = job_calc(s)?;
    let positions: Vec<Value> = c
        .positions
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "code": p.code,
                "qty": p.qty,
                "cuts": p.bom.cuts.iter().map(|l| l.qty).sum::<u64>(),
                "glass": p.bom.glass.iter().map(|l| l.qty).sum::<u64>(),
                "weight": p.bom.weight,
                "uw": p.bom.thermal.uw,
                "unitPrice": p.unit_price,
                "warnings": p.bom.warnings,
            })
        })
        .collect();
    Ok(json!({
        "currency": s.doc()?.catalog.currency,
        "positions": positions,
        "bars": c.bars.iter().map(|g| g.plan.bars.len()).sum::<usize>(),
        "weight": c.weight,
        "costs": to_json(c.costs)?,
        "total": c.cascade.total,
        "warnings": c.warnings,
    }))
}

fn optimize(s: &mut Session, _p: &Value) -> Result<Value> {
    let c = job_calc(s)?;
    let cutting = s.job()?.cutting;
    Ok(json!({
        "cutting": to_json(cutting)?,
        "groups": c.bars.iter().map(group).collect::<Vec<_>>(),
        "bars": c.bars.iter().map(|g| g.plan.bars.len()).sum::<usize>(),
        "warnings": c.warnings,
    }))
}

fn estimate(s: &mut Session, _p: &Value) -> Result<Value> {
    let c = job_calc(s)?;
    let positions: Vec<Value> = c
        .positions
        .iter()
        .map(|p| {
            Ok(json!({
                "id": p.id,
                "code": p.code,
                "qty": p.qty,
                "unitPrice": p.unit_price,
                "amount": money(p.unit_price * f64::from(p.qty)),
                "costs": to_json(p.costs)?,
                "labour": to_json(p.labour)?,
            }))
        })
        .collect::<Result<_>>()?;
    Ok(json!({
        "currency": s.doc()?.catalog.currency,
        "pricing": to_json(s.job()?.pricing)?,
        "positions": positions,
        "costs": to_json(c.costs)?,
        "cascade": to_json(c.cascade)?,
        "warnings": c.warnings,
    }))
}

fn position(s: &mut Session, p: &Value) -> Result<Value> {
    let id = target(s, "calc.position", p)?;
    let doc = s.doc()?;
    let b = bom(doc.job.position(id)?, &doc.catalog)?;
    Ok(json!({
        "id": id,
        "width": b.width,
        "height": b.height,
        "qty": b.qty,
        "series": b.series,
        "colour": b.colour,
        "colourIn": b.colour_in,
        "cuts": to_json(&b.cuts)?,
        "glass": to_json(&b.glass)?,
        "accessories": to_json(&b.accessories)?,
        "profiles": to_json(&b.profiles)?,
        "thermal": to_json(b.thermal)?,
        "weight": b.weight,
        "warnings": b.warnings,
    }))
}

fn thermal(s: &mut Session, p: &Value) -> Result<Value> {
    let id = target(s, "calc.thermal", p)?;
    let doc = s.doc()?;
    let b = bom(doc.job.position(id)?, &doc.catalog)?;
    let mut v = to_json(b.thermal)?;
    if let Some(o) = v.as_object_mut() {
        o.insert("id".into(), json!(id));
        o.insert("warnings".into(), json!(b.warnings));
    }
    Ok(v)
}
