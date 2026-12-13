//! Format-neutral report document. One model, six renderers, so every format says the same thing.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Series {
    pub name: String,
    pub points: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Marker {
    pub label: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Chart {
    pub x_label: String,
    pub y_label: String,
    pub series: Vec<Series>,
    pub markers: Vec<Marker>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    /// Heading level 1..=3. Level-2 headings carry their number in `text`.
    Heading {
        level: u8,
        text: String,
    },
    Para {
        text: String,
    },
    Bullets {
        items: Vec<String>,
    },
    Table {
        id: String,
        caption: String,
        head: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Figure {
        id: String,
        caption: String,
        chart: Chart,
    },
    /// A fixed-width block (the input listing).
    Code {
        text: String,
    },
    /// A result that does not exist yet, stated honestly.
    Pending {
        text: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Cover {
    pub report_no: String,
    pub revision: String,
    pub title: String,
    pub subtitle: String,
    pub fields: Vec<(String, String)>,
    pub abstract_text: String,
    pub subject_terms: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Report {
    pub cover: Cover,
    pub blocks: Vec<Block>,
    /// Footer label, e.g. "ALDER 0.0.1 | ALDER-TR-9f2c7a41".
    pub footer: String,
}

impl Report {
    pub fn tables(&self) -> impl Iterator<Item = (&str, &str, &[String], &[Vec<String>])> {
        self.blocks.iter().filter_map(|b| match b {
            Block::Table {
                id,
                caption,
                head,
                rows,
            } => Some((
                id.as_str(),
                caption.as_str(),
                head.as_slice(),
                rows.as_slice(),
            )),
            _ => None,
        })
    }
    pub fn figures(&self) -> impl Iterator<Item = (&str, &str, &Chart)> {
        self.blocks.iter().filter_map(|b| match b {
            Block::Figure { id, caption, chart } => Some((id.as_str(), caption.as_str(), chart)),
            _ => None,
        })
    }
    /// Level-2 headings in order (the table of contents).
    pub fn contents(&self) -> Vec<&str> {
        self.blocks
            .iter()
            .filter_map(|b| match b {
                Block::Heading { level: 2, text } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }
}
