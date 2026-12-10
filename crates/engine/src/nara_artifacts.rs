//! Untrusted NARA response parsing. No provider calls or private data access.
use regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value};
use std::sync::OnceLock;

#[derive(Debug, Serialize)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct Tables {
    pub summary: String,
    pub tables: Vec<Table>,
}

fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = if line.ends_with('|') && !line.ends_with("\\|") {
        &line[..line.len() - 1]
    } else {
        line
    };
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut previous = '\0';
    for c in line.chars() {
        if c == '|' && previous != '\\' {
            parts.push(current.trim().replace("\\|", "|"));
            current.clear();
        } else {
            current.push(c);
        }
        previous = c;
    }
    parts.push(current.trim().replace("\\|", "|"));
    parts
}

pub fn read_tables(text: &str) -> Tables {
    static DIVIDER: OnceLock<Regex> = OnceLock::new();
    let divider = DIVIDER.get_or_init(|| Regex::new(r"^:?-{3,}:?$").unwrap());
    let lines: Vec<_> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    let mut tables = Vec::new();
    let mut summary = Vec::new();
    let mut fenced = false;
    let mut i = 0;
    while i < lines.len() {
        let start = lines[i].trim_start();
        if start.starts_with("~~~") || start.starts_with("\x60\x60\x60") {
            fenced = !fenced;
        }
        let columns = cells(lines[i]);
        let next = cells(lines.get(i + 1).copied().unwrap_or(""));
        if !fenced
            && columns.len() > 1
            && next.len() == columns.len()
            && next.iter().all(|c| divider.is_match(c))
        {
            let mut rows = Vec::new();
            let mut end = i + 2;
            while end < lines.len() {
                let row = cells(lines[end]);
                if row.len() != columns.len() {
                    break;
                }
                rows.push(row);
                end += 1;
            }
            if !rows.is_empty() {
                tables.push(Table { columns, rows });
                i = end;
                continue;
            }
        }
        summary.push(lines[i]);
        i += 1;
    }
    Tables {
        summary: summary.join("\n").trim().to_owned(),
        tables,
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub data_key: String,
    pub label: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Visual {
    pub title: String,
    pub chart_type: String,
    pub x_key: String,
    pub y_key: String,
    pub value_key: String,
    pub series: Vec<Series>,
    pub data: Vec<Map<String, Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpretation: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Parsed {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visual: Option<Visual>,
}
fn key(v: &Value) -> Option<&str> {
    let s = v.as_str()?;
    ((1..=40).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphabetic()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_ -".contains(&c)))
    .then_some(s)
}
fn cap(v: &Value, limit: usize) -> Option<String> {
    Some(v.as_str()?.chars().take(limit).collect())
}
fn number(v: Option<&Value>) -> Option<f64> {
    v?.as_f64().filter(|n| n.is_finite())
}

pub fn validate(value: &Value) -> Option<Visual> {
    let title = value["title"].as_str().filter(|s| !s.trim().is_empty())?;
    let chart = value["chartType"]
        .as_str()
        .filter(|s| matches!(*s, "bar" | "line" | "pie" | "heatmap" | "risk_matrix"))?;
    let input = value["data"]
        .as_array()
        .filter(|r| !r.is_empty() && r.len() <= if chart == "risk_matrix" { 25 } else { 24 })?;
    let series: Vec<Series> = value["series"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            Some(Series {
                data_key: key(&s["dataKey"])?.to_owned(),
                label: cap(&s["label"], 60)?,
            })
        })
        .take(4)
        .collect();
    let x = key(&value["xKey"]).unwrap_or("label");
    let y = key(&value["yKey"]).unwrap_or("y");
    let v = key(&value["valueKey"]).unwrap_or("value");
    let data: Vec<_> = input
        .iter()
        .filter_map(Value::as_object)
        .filter(|r| {
            if !r
                .values()
                .all(|v| v.is_string() || number(Some(v)).is_some())
            {
                return false;
            }
            let string = |k: &str| r.get(k).is_some_and(Value::is_string);
            let num = |k: &str| number(r.get(k));
            match chart {
                "heatmap" => string(x) && string(y) && num(v).is_some(),
                "risk_matrix" => {
                    num("likelihood").is_some_and(|n| (1.0..=5.0).contains(&n))
                        && num("impact").is_some_and(|n| (1.0..=5.0).contains(&n))
                        && (num("count").is_some_and(|n| n >= 0.0)
                            || r.get("count")
                                .and_then(Value::as_str)
                                .is_some_and(|s| s.starts_with("disembunyikan")))
                }
                "pie" => {
                    string(x)
                        && (num(v).is_some()
                            || series.first().is_some_and(|s| num(&s.data_key).is_some()))
                }
                _ => {
                    string(x)
                        && !series.is_empty()
                        && series.iter().all(|s| num(&s.data_key).is_some())
                }
            }
        })
        .cloned()
        .collect();
    if data.is_empty() || (matches!(chart, "bar" | "line") && series.is_empty()) {
        return None;
    }
    if chart == "pie"
        && data.iter().any(|r| {
            let selected = r
                .get(v)
                .or_else(|| series.first().and_then(|s| r.get(&s.data_key)));
            number(selected)
                .or_else(|| selected.and_then(Value::as_str)?.trim().parse::<f64>().ok())
                .is_some_and(|n| n < 0.0)
        })
    {
        return None;
    }
    Some(Visual {
        title: title.chars().take(140).collect(),
        chart_type: chart.into(),
        x_key: x.into(),
        y_key: y.into(),
        value_key: v.into(),
        series,
        data,
        source: cap(&value["source"], 180),
        period: cap(&value["period"], 100),
        unit: cap(&value["unit"], 40),
        interpretation: cap(&value["interpretation"], 700),
    })
}

pub fn parse_visual(answer: &str) -> Parsed {
    static MARKER: OnceLock<Regex> = OnceLock::new();
    static JSON: OnceLock<Regex> = OnceLock::new();
    let marker = MARKER
        .get_or_init(|| Regex::new(r"(?is)\[\[NARA_VISUAL\]\](.*?)\[\[/NARA_VISUAL\]\]").unwrap());
    let Some(capture) = marker.captures(answer) else {
        return Parsed {
            text: answer.into(),
            visual: None,
        };
    };
    let m = capture.get(0).unwrap();
    let mut text = format!("{}{}", &answer[..m.start()], &answer[m.end()..])
        .trim()
        .to_owned();
    let body = JSON
        .get_or_init(|| Regex::new(r"(?i)^json\s*").unwrap())
        .replace(capture[1].trim(), "");
    let Ok(value) = serde_json::from_str::<Value>(&body) else {
        return Parsed { text, visual: None };
    };
    let visual = validate(&value);
    if visual.is_none() {
        text.push_str("\nVisualisasi tidak ditampilkan karena format atau datanya tidak valid.");
    }
    Parsed { text, visual }
}

pub fn visual_table(v: &Visual) -> Table {
    let fields: Vec<(String, String)> = match v.chart_type.as_str() {
        "risk_matrix" => [
            ("likelihood", "Kemungkinan"),
            ("impact", "Dampak"),
            ("count", "Jumlah"),
        ]
        .into_iter()
        .map(|(k, l)| (k.into(), l.into()))
        .collect(),
        "heatmap" => [&v.x_key, &v.y_key, &v.value_key]
            .into_iter()
            .map(|k| (k.clone(), k.clone()))
            .collect(),
        "pie" => vec![
            (v.x_key.clone(), v.x_key.clone()),
            (
                if v.data.first().is_some_and(|r| r.contains_key(&v.value_key)) {
                    v.value_key.clone()
                } else {
                    v.series
                        .first()
                        .map(|s| s.data_key.clone())
                        .unwrap_or_else(|| v.value_key.clone())
                },
                v.unit
                    .as_ref()
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or_else(|| "Nilai".into()),
            ),
        ],
        _ => std::iter::once((v.x_key.clone(), v.x_key.clone()))
            .chain(
                v.series
                    .iter()
                    .map(|s| (s.data_key.clone(), s.label.clone())),
            )
            .collect(),
    };
    let rows = v
        .data
        .iter()
        .map(|r| {
            fields
                .iter()
                .map(|(key, _)| match r.get(key) {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Number(n)) => n.as_f64().map(|n| n.to_string()).unwrap_or_default(),
                    _ => String::new(),
                })
                .collect()
        })
        .collect();
    Table {
        columns: fields.into_iter().map(|(_, label)| label).collect(),
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_and_invalid_visual() {
        assert_eq!(
            read_tables("Summary\n| A | B |\n| --- | --- |\n| x | 1 |")
                .tables
                .len(),
            1
        );
        assert!(
            parse_visual("[[NARA_VISUAL]]{\"chartType\":\"bar\"}[[/NARA_VISUAL]]")
                .visual
                .is_none()
        );
    }
}
