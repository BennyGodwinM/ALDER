//! Markdown, HTML, CSV and JSON renderers.

use crate::chart;
use crate::model::*;

fn md_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn markdown(r: &Report) -> String {
    let mut o = String::new();
    let c = &r.cover;
    o.push_str(&format!("# {}\n\n*{}*\n\n", c.title, c.subtitle));
    o.push_str(&format!(
        "Report no. {} | Revision {}\n\n",
        c.report_no, c.revision
    ));
    o.push_str("| Item | Value |\n|---|---|\n");
    for (k, v) in &c.fields {
        o.push_str(&format!("| {} | {} |\n", md_cell(k), md_cell(v)));
    }
    o.push_str(&format!(
        "\n## Report documentation page\n\n**Abstract.** {}\n\n**Subject terms.** {}\n\n## Contents\n\n",
        c.abstract_text, c.subject_terms
    ));
    for t in r.contents() {
        o.push_str(&format!("- {t}\n"));
    }
    o.push('\n');
    for b in &r.blocks {
        match b {
            Block::Heading { level, text } => {
                o.push_str(&format!("{} {}\n\n", "#".repeat(*level as usize + 1), text))
            }
            Block::Para { text } => o.push_str(&format!("{text}\n\n")),
            Block::Bullets { items } => {
                for i in items {
                    o.push_str(&format!("- {i}\n"));
                }
                o.push('\n');
            }
            Block::Table {
                id,
                caption,
                head,
                rows,
            } => {
                o.push_str(&format!("**Table {id}.** {caption}\n\n"));
                o.push_str(&format!(
                    "| {} |\n|{}|\n",
                    head.iter()
                        .map(|h| md_cell(h))
                        .collect::<Vec<_>>()
                        .join(" | "),
                    vec!["---"; head.len()].join("|")
                ));
                for row in rows {
                    o.push_str(&format!(
                        "| {} |\n",
                        row.iter()
                            .map(|x| md_cell(x))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    ));
                }
                o.push('\n');
            }
            Block::Figure { id, caption, .. } => o.push_str(&format!(
                "![Figure {id}. {caption}](figures/{id}.svg)\n\n*Figure {id}. {caption}*\n\n"
            )),
            // a fence longer than any run of backticks in the text, so that the text cannot close it
            Block::Code { text } => {
                let run = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
                let fence = "`".repeat(run.max(2) + 1);
                o.push_str(&format!("{fence}toml\n{text}{fence}\n\n"));
            }
            Block::Pending { text } => o.push_str(&format!("> **Pending.** {text}\n\n")),
        }
    }
    o.push_str(&format!("---\n{}\n", r.footer));
    o
}

/// A table cell. Only cells with a very long word (a hash, a path) may break inside a word, so
/// narrow columns never split numbers.
fn td(x: &str) -> String {
    let long = x.split_whitespace().any(|w| w.chars().count() > 24);
    format!("<td{}>{}</td>", if long { " class=w" } else { "" }, esc(x))
}

pub fn html(r: &Report) -> String {
    let c = &r.cover;
    let mut o = format!(
        "<!doctype html><meta charset='utf-8'><title>{}</title><style>\
body{{font:14px/1.5 Inter,Helvetica,Arial,sans-serif;max-width:980px;margin:24px auto;padding:0 14px;color:#11151b}}\
h1{{color:#1f5fd6;font-size:28px;margin:6px 0}}h2{{font-size:13px;letter-spacing:.06em;text-transform:uppercase;color:#1f5fd6;border-bottom:1px solid #d8dee7;margin:28px 0 8px;padding-bottom:3px}}h3{{font-size:14px;margin:16px 0 4px}}\
table{{border-collapse:collapse;margin:6px 0 14px;font-size:12px;width:100%}}th{{background:#eef3fc;color:#1f5fd6;text-align:left}}td,th{{border:1px solid #d8dee7;padding:3px 6px;vertical-align:top;overflow-wrap:break-word}}td.w{{overflow-wrap:anywhere}}\
.cap{{font-size:12px;color:#56606e;margin:10px 0 2px}}.pend{{background:#fff8eb;border:1px dashed #b45309;padding:8px;color:#7a4a05;font-size:13px}}\
pre{{background:#eef3fc;border:1px solid #d8dee7;padding:8px;overflow:auto;font-size:11px}}.m{{color:#56606e}}svg{{max-width:100%;height:auto}}</style>\n",
        esc(&c.title)
    );
    o.push_str(&format!(
        "<p class=m>Report no. {} | Revision {}</p><h1>{}</h1><p>{}</p><table>",
        esc(&c.report_no),
        esc(&c.revision),
        esc(&c.title),
        esc(&c.subtitle)
    ));
    for (k, v) in &c.fields {
        o.push_str(&format!("<tr><th>{}</th>{}</tr>", esc(k), td(v)));
    }
    o.push_str(&format!(
        "</table><h2>Report documentation page</h2><p><b>Abstract.</b> {}</p><p><b>Subject terms.</b> {}</p><h2>Contents</h2><ul>",
        esc(&c.abstract_text),
        esc(&c.subject_terms)
    ));
    for (i, t) in r.contents().iter().enumerate() {
        o.push_str(&format!("<li><a href='#s{i}'>{}</a></li>", esc(t)));
    }
    o.push_str("</ul>\n");
    let mut sec = 0;
    for b in &r.blocks {
        match b {
            Block::Heading { level: 2, text } => {
                o.push_str(&format!("<h2 id='s{sec}'>{}</h2>\n", esc(text)));
                sec += 1;
            }
            Block::Heading { text, .. } => o.push_str(&format!("<h3>{}</h3>\n", esc(text))),
            Block::Para { text } => o.push_str(&format!("<p>{}</p>\n", esc(text))),
            Block::Bullets { items } => {
                o.push_str("<ul>");
                for i in items {
                    o.push_str(&format!("<li>{}</li>", esc(i)));
                }
                o.push_str("</ul>\n");
            }
            Block::Table {
                id,
                caption,
                head,
                rows,
            } => {
                o.push_str(&format!(
                    "<div class=cap><b>Table {}.</b> {}</div><table><tr>",
                    esc(id),
                    esc(caption)
                ));
                for h in head {
                    o.push_str(&format!("<th>{}</th>", esc(h)));
                }
                o.push_str("</tr>");
                for row in rows {
                    o.push_str("<tr>");
                    for x in row {
                        o.push_str(&td(x));
                    }
                    o.push_str("</tr>");
                }
                o.push_str("</table>\n");
            }
            Block::Figure { id, caption, chart } => {
                o.push_str(&format!(
                    "<figure>{}<div class=cap><b>Figure {}.</b> {}</div></figure>\n",
                    chart::svg(chart),
                    esc(id),
                    esc(caption)
                ));
            }
            Block::Code { text } => o.push_str(&format!("<pre>{}</pre>\n", esc(text))),
            Block::Pending { text } => o.push_str(&format!(
                "<div class=pend><b>Pending.</b> {}</div>\n",
                esc(text)
            )),
        }
    }
    o.push_str(&format!("<hr><p class=m>{}</p>\n", esc(&r.footer)));
    o
}

pub fn json(r: &Report) -> String {
    serde_json::to_string_pretty(r).expect("report serialises")
}

fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// All tables in long form: table_id, caption, row, column, value. One parseable file.
pub fn tables_csv(r: &Report) -> String {
    let mut o = String::from("table_id,caption,row,column,value\n");
    for (id, cap, head, rows) in r.tables() {
        for (ri, row) in rows.iter().enumerate() {
            for (ci, v) in row.iter().enumerate() {
                o.push_str(&format!(
                    "{},{},{},{},{}\n",
                    csv_cell(id),
                    csv_cell(cap),
                    ri + 1,
                    csv_cell(head.get(ci).map(String::as_str).unwrap_or("")),
                    csv_cell(v)
                ));
            }
        }
    }
    o
}
