//! The job's general data: code, description, dates, customer and site, the pricing percentages,
//! the saw allowances and the status.

use chrono::NaiveDate;
use framecraft_doc::{Contact, Job, JobKind, JobStatus, ProfileBasis};
use serde::Serialize;
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::params::{opt_num, opt_string, req_string};
use crate::{EngineError, Result, Session, bad, spec};

const CONTACT: &str = "{name?, address?, city?, postcode?, country?, phone?, email?, reference?}";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!("job.info", "Job", "{}", false, info),
        spec!(
            "job.set",
            "Modify general data",
            "{code?, description?, notes?, kind? (estimate|order), date? (YYYY-MM-DD, \"\" for none), delivery? (YYYY-MM-DD, \"\" for none)}",
            true,
            set
        ),
        spec!("job.setCustomer", "Set customer", CONTACT, true, set_customer),
        spec!("job.setSite", "Set site", CONTACT, true, set_site),
        spec!(
            "job.setPricing",
            "Estimate configuration",
            "{waste? (%), general? (%), profit? (%), commission? (%), misc? (%), discount? (%), vat? (%), basis? (pieces|bars), \
             cuttingRate? (per hour), machiningRate?, assemblyRate?, installationRate?}",
            true,
            set_pricing
        ),
        spec!("job.setCutting", "Optimizer configuration", "{kerf? (mm), headTrim? (mm), endTrim? (mm), minOffcut? (mm)}", true, set_cutting),
        spec!("job.setStatus", "Set job status", "{status (new|estimate|order|in_production|produced)}", true, set_status),
    ]
}

pub(crate) fn to_json(v: impl Serialize) -> Result<Value> {
    serde_json::to_value(v).map_err(|e| EngineError::Other(e.to_string()))
}

fn info(s: &mut Session, _p: &Value) -> Result<Value> {
    let ds = s.ds()?;
    let j = &ds.doc.job;
    Ok(json!({
        "uid": ds.uid,
        "code": j.code,
        "kind": to_json(j.kind)?,
        "status": j.status.name(),
        "description": j.description,
        "notes": j.notes,
        "date": j.date.map(|d| d.to_string()),
        "delivery": j.delivery.map(|d| d.to_string()),
        "customer": to_json(&j.customer)?,
        "site": to_json(&j.site)?,
        "catalog": ds.doc.catalog.id,
        "currency": ds.doc.catalog.currency,
        "pricing": to_json(j.pricing)?,
        "cutting": to_json(j.cutting)?,
        "positions": j.positions.len(),
        "pieces": j.positions.iter().map(|p| u64::from(p.qty)).sum::<u64>(),
        "path": crate::session::path_text(ds.path.as_deref()),
        "dirty": ds.dirty(),
    }))
}

/// Edit a copy of the active job with `f`, and keep it when the whole job is still valid.
fn edit_job(s: &mut Session, cmd: &str, f: impl FnOnce(&mut Job) -> Result<()>) -> Result<Value> {
    let mut job = s.job()?.clone();
    f(&mut job)?;
    job.validate().map_err(|e| bad(cmd, e.to_string()))?;
    *s.job_mut()? = job;
    crate::cmd::ok()
}

fn date(cmd: &str, p: &Value, key: &str) -> Result<Option<Option<NaiveDate>>> {
    let Some(text) = opt_string(cmd, p, key)? else { return Ok(None) };
    let text = text.trim();
    if text.is_empty() {
        return Ok(Some(None));
    }
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map(|d| Some(Some(d)))
        .map_err(|_| bad(cmd, format!("`{key}` must be a date as YYYY-MM-DD, or \"\" for none")))
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "job.set";
    let code = opt_string(cmd, p, "code")?;
    let description = opt_string(cmd, p, "description")?;
    let notes = opt_string(cmd, p, "notes")?;
    let kind = match opt_string(cmd, p, "kind")?.as_deref() {
        None => None,
        Some("estimate") => Some(JobKind::Estimate),
        Some("order") => Some(JobKind::Order),
        Some(_) => return Err(bad(cmd, "`kind` must be \"estimate\" or \"order\"")),
    };
    let (day, delivery) = (date(cmd, p, "date")?, date(cmd, p, "delivery")?);
    edit_job(s, cmd, |j| {
        if let Some(c) = code {
            j.code = c.trim().to_string();
        }
        if let Some(d) = description {
            j.description = d;
        }
        if let Some(n) = notes {
            j.notes = n;
        }
        if let Some(k) = kind {
            j.kind = k;
        }
        if let Some(d) = day {
            j.date = d;
        }
        if let Some(d) = delivery {
            j.delivery = d;
        }
        Ok(())
    })
}

fn set_contact(s: &mut Session, cmd: &str, p: &Value, pick: fn(&mut Job) -> &mut Contact) -> Result<Value> {
    let mut fields = Vec::new();
    for key in ["name", "address", "city", "postcode", "country", "phone", "email", "reference"] {
        if let Some(v) = opt_string(cmd, p, key)? {
            fields.push((key, v));
        }
    }
    edit_job(s, cmd, |j| {
        let c = pick(j);
        for (key, v) in fields {
            let field = match key {
                "name" => &mut c.name,
                "address" => &mut c.address,
                "city" => &mut c.city,
                "postcode" => &mut c.postcode,
                "country" => &mut c.country,
                "phone" => &mut c.phone,
                "email" => &mut c.email,
                _ => &mut c.reference,
            };
            *field = v;
        }
        Ok(())
    })
}

fn set_customer(s: &mut Session, p: &Value) -> Result<Value> {
    set_contact(s, "job.setCustomer", p, |j| &mut j.customer)
}

fn set_site(s: &mut Session, p: &Value) -> Result<Value> {
    set_contact(s, "job.setSite", p, |j| &mut j.site)
}

fn set_pricing(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "job.setPricing";
    let basis = match opt_string(cmd, p, "basis")?.as_deref() {
        None => None,
        Some("pieces") => Some(ProfileBasis::Pieces),
        Some("bars") => Some(ProfileBasis::Bars),
        Some(_) => return Err(bad(cmd, "`basis` must be \"pieces\" or \"bars\"")),
    };
    let mut values = Vec::new();
    for key in
        ["waste", "general", "profit", "commission", "misc", "discount", "vat", "cuttingRate", "machiningRate", "assemblyRate", "installationRate"]
    {
        if let Some(v) = opt_num(cmd, p, key)? {
            values.push((key, v));
        }
    }
    edit_job(s, cmd, |j| {
        let pr = &mut j.pricing;
        if let Some(b) = basis {
            pr.profile_basis = b;
        }
        for (key, v) in values {
            let field = match key {
                "waste" => &mut pr.waste_pct,
                "general" => &mut pr.general_pct,
                "profit" => &mut pr.profit_pct,
                "commission" => &mut pr.commission_pct,
                "misc" => &mut pr.misc_pct,
                "discount" => &mut pr.discount_pct,
                "vat" => &mut pr.vat_pct,
                "cuttingRate" => &mut pr.rates.cutting,
                "machiningRate" => &mut pr.rates.machining,
                "assemblyRate" => &mut pr.rates.assembly,
                _ => &mut pr.rates.installation,
            };
            *field = v;
        }
        Ok(())
    })
}

fn set_cutting(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "job.setCutting";
    let mut values = Vec::new();
    for key in ["kerf", "headTrim", "endTrim", "minOffcut"] {
        if let Some(v) = opt_num(cmd, p, key)? {
            values.push((key, v));
        }
    }
    edit_job(s, cmd, |j| {
        let c = &mut j.cutting;
        for (key, v) in values {
            let field = match key {
                "kerf" => &mut c.kerf,
                "headTrim" => &mut c.head_trim,
                "endTrim" => &mut c.end_trim,
                _ => &mut c.min_offcut,
            };
            *field = v;
        }
        Ok(())
    })
}

fn set_status(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "job.setStatus";
    let name = req_string(cmd, p, "status")?;
    let status = JobStatus::parse(name.trim()).ok_or_else(|| {
        let names: Vec<&str> = JobStatus::ALL.iter().map(|k| k.name()).collect();
        bad(cmd, format!("`status` must be one of {}", names.join(", ")))
    })?;
    edit_job(s, cmd, |j| {
        j.status = status;
        // An estimate stays a quote; from the order on the job is a firm order.
        match status {
            JobStatus::New => {}
            JobStatus::Estimate => j.kind = JobKind::Estimate,
            JobStatus::Order | JobStatus::InProduction | JobStatus::Produced => j.kind = JobKind::Order,
        }
        Ok(())
    })
}
