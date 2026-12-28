use scraper::Html;

use super::util::*;
use crate::error::CoreError;
use crate::models::{Link, Metric, PlanItem, RequiredPlan, StrPair};

const PAGE: &str = "المقررات المطلوبة";

/// Parse `coursesplan.php`.
pub fn parse_plan(html: &str) -> Result<RequiredPlan, CoreError> {
    let doc = Html::parse_document(html);
    let root = doc
        .select(&sel(".required"))
        .next()
        .ok_or_else(|| CoreError::parse(PAGE, "لم يتم العثور على صفحة المقررات المطلوبة"))?;

    let mut plan = RequiredPlan::default();

    for stat in root.select(&sel(".stats .stat")) {
        let label = own_text(&stat);
        let value = stat
            .select(&sel("strong"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        plan.stats.push(Metric { label, value });
    }

    if let Some(strong) = root
        .select(&sel(".panel > strong"))
        .next()
        .or_else(|| root.select(&sel("strong")).next())
    {
        let t = text(&strong);
        if t.contains("نسبة") {
            plan.completion_text = t.clone();
            plan.completion_percent = first_number(&t);
        }
    }
    plan.remaining_text = root
        .select(&sel(".remaining"))
        .next()
        .map(|e| text(&e))
        .unwrap_or_default();

    // Identity row.
    for span in doc.select(&sel("#requiredReport .identity span")) {
        let t = text(&span);
        let (label, value) = split_colon(&t);
        plan.identity.push(StrPair { label, value });
    }

    // Items: rows the portal marks with data-state (done / open / pending).
    for tr in doc.select(&sel("#requiredReport table tbody tr[data-state]")) {
        let cells: Vec<_> = tr.select(&sel("td")).collect();
        if cells.len() < 5 {
            continue;
        }
        let index = parse_u32(&text(&cells[0])).unwrap_or(plan.items.len() as u32 + 1);
        let code = text(&cells[1]);
        let name = text(&cells[2]);
        let completion = text(&cells[3]);
        let availability = text(&cells[4]);
        let links: Vec<Link> = cells[4]
            .select(&sel("a[href]"))
            .filter_map(|a| {
                let href = attr(&a, "href")?;
                let text = text(&a);
                Some(Link { text, href })
            })
            .collect();
        plan.items.push(PlanItem {
            index,
            code,
            name,
            completion,
            availability,
            state: attr(&tr, "data-state"),
            links,
        });
    }

    plan.empty = plan.items.is_empty();
    if plan.empty {
        if let Some(empty_row) = doc.select(&sel("#emptyRow")).next() {
            let t = text(&empty_row);
            if !t.is_empty() {
                plan.empty_message = Some(t);
            }
        }
    }

    Ok(plan)
}
