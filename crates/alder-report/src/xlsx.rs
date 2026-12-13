//! XLSX renderer: a Cover sheet, one sheet per table (names are the table ids), and a Figures sheet
//! with the chart data. rust_xlsxwriter sets no timestamp we do not control: the creation time is
//! fixed so identical input gives an identical file.

use crate::model::*;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook, XlsxError};

fn sheet_name(id: &str) -> String {
    let t: String = id
        .chars()
        .map(|c| if "[]:*?/\\".contains(c) { '_' } else { c })
        .take(31)
        .collect();
    t
}

pub fn render(r: &Report) -> Result<Vec<u8>, XlsxError> {
    let mut wb = Workbook::new();
    let props = rust_xlsxwriter::DocProperties::new()
        .set_title(&r.cover.title)
        .set_creation_datetime(&ExcelDateTime::from_ymd(2000, 1, 1)?);
    wb.set_properties(&props);
    let bold = Format::new().set_bold();
    {
        let ws = wb.add_worksheet().set_name("Cover")?;
        ws.write_with_format(0, 0, &r.cover.title, &bold)?;
        ws.write(1, 0, &r.cover.subtitle)?;
        ws.write(
            2,
            0,
            format!(
                "Report no. {} Revision {}",
                r.cover.report_no, r.cover.revision
            ),
        )?;
        let mut row = 4;
        for (k, v) in &r.cover.fields {
            ws.write_with_format(row, 0, k, &bold)?;
            ws.write(row, 1, v)?;
            row += 1;
        }
        ws.write_with_format(row + 1, 0, "Abstract", &bold)?;
        ws.write(row + 1, 1, &r.cover.abstract_text)?;
        ws.set_column_width(0, 22)?;
        ws.set_column_width(1, 100)?;
    }
    let mut used: Vec<String> = vec!["Cover".into(), "Figures".into()];
    for (id, cap, head, rows) in r.tables() {
        let mut name = sheet_name(id);
        let mut k = 2;
        while used.iter().any(|u| u.eq_ignore_ascii_case(&name)) {
            name = format!(
                "{}_{k}",
                sheet_name(id).chars().take(27).collect::<String>()
            );
            k += 1;
        }
        used.push(name.clone());
        let ws = wb.add_worksheet().set_name(&name)?;
        ws.write_with_format(0, 0, cap, &bold)?;
        for (c, h) in head.iter().enumerate() {
            ws.write_with_format(2, c as u16, h, &bold)?;
            ws.set_column_width(c as u16, 20)?;
        }
        for (ri, row) in rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                match v.parse::<f64>() {
                    Ok(x) if x.is_finite() && !v.starts_with('+') => {
                        ws.write(3 + ri as u32, c as u16, x)?
                    }
                    _ => ws.write(3 + ri as u32, c as u16, v)?,
                };
            }
        }
    }
    {
        let ws = wb.add_worksheet().set_name("Figures")?;
        for (i, h) in ["figure", "series", "x", "y"].iter().enumerate() {
            ws.write_with_format(0, i as u16, *h, &bold)?;
        }
        let mut row = 1;
        for (id, _, ch) in r.figures() {
            for s in &ch.series {
                for &(x, y) in &s.points {
                    ws.write(row, 0, id)?;
                    ws.write(row, 1, &s.name)?;
                    ws.write(row, 2, x)?;
                    ws.write(row, 3, y)?;
                    row += 1;
                }
            }
        }
    }
    wb.save_to_buffer()
}
