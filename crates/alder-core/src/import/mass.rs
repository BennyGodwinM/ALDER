//! Mass item list from a CSV file into `[[mass.items]]`, for lists kept in a spreadsheet.
//!
//! The first row names the columns. Required: `name`, `group`, `mass_kg`, `x_m`, `y_m`, `z_m`.
//! Optional: `variable` (true or false), `ixx`, `iyy`, `izz`, `ixz` (kg m2, give all or none),
//! `surface`, `eta_start`, `eta_end` (spanwise spread), `x_start_m`, `x_end_m` (lengthwise spread),
//! `burn_order`. SI units only. Unknown columns are an error so a misspelt one never drops data.

use crate::contract::{Contract, Lengthwise, MassGroup, MassItem, Spanwise};

const COLUMNS: [&str; 17] = [
    "name",
    "group",
    "mass_kg",
    "x_m",
    "y_m",
    "z_m",
    "variable",
    "ixx",
    "iyy",
    "izz",
    "ixz",
    "surface",
    "eta_start",
    "eta_end",
    "x_start_m",
    "x_end_m",
    "burn_order",
];

/// Split CSV text into rows of cells; quoted cells may hold commas, quotes and newlines.
fn rows(text: &str) -> Result<Vec<Vec<String>>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
            }
            ',' if !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                out.push(std::mem::take(&mut row));
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        out.push(row);
    }
    if quoted {
        // everything after the quote would be one cell, and those items would be lost
        return Err("a quoted cell is never closed. Add the missing \" character.".into());
    }
    out.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    Ok(out)
}

/// Parse the CSV text. The error names the line and column.
pub fn parse(text: &str) -> Result<Vec<MassItem>, String> {
    let rows = rows(text)?;
    let Some((head, body)) = rows.split_first() else {
        return Err("the file is empty. Give a header row and one row per item.".into());
    };
    let head: Vec<String> = head.iter().map(|h| h.trim().to_lowercase()).collect();
    for h in &head {
        if !h.is_empty() && !COLUMNS.contains(&h.as_str()) {
            return Err(format!(
                "unknown column '{h}'. Use: {}.",
                COLUMNS.join(", ")
            ));
        }
    }
    if let Some(h) = head
        .iter()
        .enumerate()
        .find(|(i, h)| !h.is_empty() && head[..*i].contains(h))
        .map(|(_, h)| h)
    {
        return Err(format!("column '{h}' is given twice. Keep one of them."));
    }
    for need in &COLUMNS[..6] {
        if !head.iter().any(|h| h == need) {
            return Err(format!(
                "column '{need}' is missing. Add it to the header row."
            ));
        }
    }
    let mut out = Vec::new();
    for (n, r) in body.iter().enumerate() {
        let line = n + 2;
        if r.iter()
            .enumerate()
            .any(|(i, c)| !c.trim().is_empty() && head.get(i).is_none_or(String::is_empty))
        {
            return Err(format!(
                "row {line} has a value in a column with no header. Add the column name, or quote a name that holds a comma."
            ));
        }
        let get = |k: &str| {
            head.iter()
                .position(|h| h == k)
                .and_then(|i| r.get(i))
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
        };
        let num = |k: &str| -> Result<Option<f64>, String> {
            get(k)
                .map(|s| {
                    s.parse::<f64>()
                        .ok()
                        .filter(|x| crate::input::unusable(*x).is_none())
                        .ok_or_else(|| format!("row {line}, {k}: '{s}' is not a number."))
                })
                .transpose()
        };
        let need = |k: &str| num(k)?.ok_or_else(|| format!("row {line}: {k} is empty."));
        let together = |keys: &[&str]| -> Result<Option<Vec<f64>>, String> {
            let v: Vec<Option<f64>> = keys.iter().map(|k| num(k)).collect::<Result<_, _>>()?;
            if v.iter().all(Option::is_none) {
                Ok(None)
            } else {
                v.into_iter()
                    .collect::<Option<Vec<_>>>()
                    .map(Some)
                    .ok_or_else(|| format!("row {line}: give all of {} or none.", keys.join(", ")))
            }
        };
        let name = get("name").ok_or_else(|| format!("row {line}: name is empty."))?;
        let group = get("group").ok_or_else(|| format!("row {line}: group is empty."))?;
        let group: MassGroup = serde_json::from_value(group.to_lowercase().into()).map_err(|_| {
            format!("row {line}: unknown group '{group}'. Use structure, propulsion, systems, equipment, fuel, payload, crew, passengers, baggage or other.")
        })?;
        let variable = match get("variable").map(str::to_lowercase).as_deref() {
            None | Some("false" | "no" | "0") => false,
            Some("true" | "yes" | "1") => true,
            Some(x) => return Err(format!("row {line}, variable: '{x}' is not true or false.")),
        };
        let spanwise = match (get("surface"), together(&["eta_start", "eta_end"])?) {
            (Some(s), Some(e)) => Some(Spanwise {
                surface: s.to_string(),
                eta_start: e[0],
                eta_end: e[1],
                pitch_radius_of_gyration_frac: None,
            }),
            (None, None) => None,
            _ => {
                return Err(format!(
                    "row {line}: give surface, eta_start and eta_end together."
                ))
            }
        };
        let burn_order = get("burn_order")
            .map(|s| {
                s.parse::<u32>()
                    .map_err(|_| format!("row {line}, burn_order: '{s}' is not a whole number."))
            })
            .transpose()?;
        let mass_kg = need("mass_kg")?;
        if mass_kg < 0.0 {
            return Err(format!(
                "row {line}, mass_kg: {mass_kg} is negative. Give the mass in kg, zero or more."
            ));
        }
        out.push(MassItem {
            name: name.to_string(),
            group,
            mass_kg,
            position_m: [need("x_m")?, need("y_m")?, need("z_m")?],
            inertia_kgm2: together(&["ixx", "iyy", "izz", "ixz"])?
                .map(|v| [v[0], v[1], v[2], v[3]]),
            variable,
            spanwise,
            lengthwise: together(&["x_start_m", "x_end_m"])?.map(|v| Lengthwise {
                x_start_m: v[0],
                x_end_m: v[1],
            }),
            burn_order,
        });
    }
    if out.is_empty() {
        return Err("no item rows under the header.".into());
    }
    Ok(out)
}

/// Put the items into the contract: they replace `mass.items`, or are added after them (`append`).
/// Returns a summary of what the contract now holds.
pub fn apply(c: &mut Contract, items: Vec<MassItem>, append: bool) -> String {
    let n = items.len();
    if !append {
        c.mass.items.clear();
    }
    c.mass.items.extend(items);
    let total: f64 = c.mass.items.iter().map(|i| i.mass_kg).sum();
    format!(
        "{n} items read, {} in the contract, {total:.1} kg",
        c.mass.items.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_optional_columns_and_quoted_names() {
        let t = "name,group,mass_kg,x_m,y_m,z_m,variable,surface,eta_start,eta_end,burn_order\n\
                 \"seat, row 1\",passengers,85,2.1,0,0,yes,,,,\n\
                 tank,fuel,120,0.6,0,0,true,wing,0.1,0.5,2\n";
        let v = parse(t).unwrap();
        assert_eq!(v[0].name, "seat, row 1");
        assert!(v[0].variable && v[0].spanwise.is_none());
        assert_eq!(v[1].burn_order, Some(2));
        assert_eq!(v[1].spanwise.as_ref().unwrap().eta_end, 0.5);
    }

    #[test]
    fn errors_name_the_row_and_the_column() {
        let t = "name,group,mass_kg,x_m,y_m,z_m\na,structure,ten,0,0,0\n";
        assert_eq!(
            parse(t).unwrap_err(),
            "row 2, mass_kg: 'ten' is not a number."
        );
        let t = "name,group,mass_kg,x_m,y_m,z_m,xx\n";
        assert!(parse(t).unwrap_err().starts_with("unknown column 'xx'"));
        let t = "name,group,mass_kg,x_m,y_m,z_m,ixx\na,structure,1,0,0,0,3\n";
        assert!(parse(t).unwrap_err().contains("give all of ixx, iyy"));
    }
}
