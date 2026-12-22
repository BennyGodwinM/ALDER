//! PDF renderer: A4, Helvetica, vector charts, deterministic (no timestamps, no random ids).
//! The contents page carries page numbers, found by laying the document out twice.

use crate::chart::{self, PALETTE};
use crate::model::*;
use crate::pdfw::{fit, text_width, Doc, Font, Page, Rgb, A4};

const MX: f64 = 40.0;
const INK: Rgb = Rgb(0.12, 0.16, 0.22);
const MUTED: Rgb = Rgb(0.42, 0.45, 0.50);
const RULE: Rgb = Rgb(0.82, 0.84, 0.86);
const STRIPE: Rgb = Rgb(0.965, 0.97, 0.98);
const AMBER: Rgb = Rgb(0.70, 0.33, 0.02);
const CW: f64 = A4.0 - 2.0 * MX;
const BOTTOM: f64 = A4.1 - 48.0;

fn accent() -> Rgb {
    Rgb::hex(0x1f5fd6)
}

/// Column widths that share the page by the length of the longest cell, but keep every column wide
/// enough for its longest word, so that numbers are not split over two lines where the page allows.
fn column_widths(head: &[String], rows: &[Vec<String>], n: usize, size: f64) -> Vec<f64> {
    let mut share = vec![0.0; n];
    let mut need = vec![0.0f64; n];
    for i in 0..n {
        let mut chars = head.get(i).map_or(4, |h| h.chars().count());
        for word in head.get(i).map_or("", String::as_str).split_whitespace() {
            need[i] = need[i].max(text_width(word, Font::Bold, size));
        }
        for cell in rows.iter().filter_map(|r| r.get(i)) {
            chars = chars.max(cell.chars().count());
            for word in cell.split_whitespace() {
                need[i] = need[i].max(text_width(word, Font::Regular, size));
            }
        }
        share[i] = (chars as f64).clamp(5.0, 70.0).sqrt();
        // a very long word (a hash, a path) is broken rather than given the page
        need[i] = (need[i] + 6.5).min(90.0);
    }
    let total: f64 = need.iter().sum();
    if total >= CW {
        return need.iter().map(|w| w / total * CW).collect();
    }
    // columns whose share is below their need get the need; the others share what is left
    let mut fixed = vec![false; n];
    loop {
        let left: f64 = CW - (0..n).filter(|&i| fixed[i]).map(|i| need[i]).sum::<f64>();
        let free: f64 = (0..n).filter(|&i| !fixed[i]).map(|i| share[i]).sum();
        let mut changed = false;
        for i in 0..n {
            if !fixed[i] && share[i] / free * left < need[i] {
                fixed[i] = true;
                changed = true;
            }
        }
        if !changed {
            return (0..n)
                .map(|i| {
                    if fixed[i] {
                        need[i]
                    } else {
                        share[i] / free * left
                    }
                })
                .collect();
        }
    }
}

/// Word wrap that also breaks words longer than the line (hashes, paths).
pub fn wrap(s: &str, font: Font, size: f64, maxw: f64) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let mut word = word.to_string();
        while text_width(&word, font, size) > maxw && word.chars().count() > 1 {
            // split the long word at the longest prefix that fits
            let mut head = String::new();
            for ch in word.chars() {
                if text_width(&format!("{head}{ch}"), font, size) > maxw {
                    break;
                }
                head.push(ch);
            }
            if head.is_empty() {
                break;
            }
            let rest: String = word.chars().skip(head.chars().count()).collect();
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            lines.push(head);
            word = rest;
        }
        let cand = if cur.is_empty() {
            word.clone()
        } else {
            format!("{cur} {word}")
        };
        if text_width(&cand, font, size) > maxw && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur = word;
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

struct Pb {
    doc: Doc,
    y: f64,
    found: Vec<(String, usize)>,
}

impl Pb {
    fn new_page(&mut self) {
        self.doc.pages.push(Page::new(A4.0, A4.1));
        self.y = 44.0;
    }
    fn page(&mut self) -> &mut Page {
        self.doc.pages.last_mut().expect("a page exists")
    }
    fn ensure(&mut self, h: f64) {
        if self.y + h > BOTTOM {
            self.new_page();
        }
    }
    fn para(&mut self, t: &str, size: f64, font: Font, color: Rgb, indent: f64) {
        let lh = size * 1.35;
        for line in wrap(t, font, size, CW - indent) {
            self.ensure(lh + 2.0);
            let y = self.y;
            self.page()
                .text(MX + indent, y + size, &line, font, size, color);
            self.y += lh;
        }
        self.y += 4.0;
    }
    fn heading2(&mut self, t: &str) {
        self.ensure(70.0);
        self.found.push((t.to_string(), self.doc.pages.len()));
        let y = self.y + 8.0;
        let p = self.page();
        p.text(MX, y + 8.0, &t.to_uppercase(), Font::Bold, 9.5, accent());
        p.line(MX, y + 13.0, MX + CW, y + 13.0, RULE, 0.6);
        self.y = y + 22.0;
    }
    fn heading3(&mut self, t: &str) {
        self.ensure(46.0);
        let y = self.y + 4.0;
        self.page().text(MX, y + 9.0, t, Font::Bold, 9.5, INK);
        self.y = y + 16.0;
    }
    fn pending(&mut self, t: &str) {
        let lines = wrap(&format!("Pending. {t}"), Font::Regular, 8.5, CW - 16.0);
        let h = lines.len() as f64 * 11.5 + 10.0;
        self.ensure(h + 6.0);
        let y = self.y;
        let p = self.page();
        p.rect(
            MX,
            y,
            CW,
            h,
            Some(Rgb(1.0, 0.973, 0.92)),
            Some((AMBER, 0.6)),
        );
        for (i, l) in lines.iter().enumerate() {
            p.text(
                MX + 8.0,
                y + 14.0 + i as f64 * 11.5,
                l,
                Font::Regular,
                8.5,
                AMBER,
            );
        }
        self.y = y + h + 8.0;
    }
    fn table(&mut self, id: &str, caption: &str, head: &[String], rows: &[Vec<String>]) {
        let size = 7.5;
        let lh = 9.0;
        self.ensure(56.0);
        let cap = format!("Table {id}. {caption}");
        for line in wrap(&cap, Font::Bold, 8.0, CW) {
            let y = self.y;
            self.page().text(MX, y + 8.0, &line, Font::Bold, 8.0, INK);
            self.y += 10.0;
        }
        self.y += 3.0;
        let n = head.len().max(1);
        let wts = column_widths(head, rows, n, size);
        // headings wrap rather than being cut off
        let heads: Vec<Vec<String>> = (0..n)
            .map(|i| {
                head.get(i)
                    .map_or_else(Vec::new, |h| wrap(h, Font::Bold, size, wts[i] - 6.0))
            })
            .collect();
        let head_h = heads.iter().map(Vec::len).max().unwrap_or(1).max(1) as f64 * lh + 4.0;
        let draw_head = |b: &mut Pb| {
            b.ensure(head_h + 17.0);
            let y = b.y;
            let pg = b.page();
            pg.rect(MX, y, CW, head_h, Some(STRIPE), Some((RULE, 0.4)));
            let mut x = MX;
            for (i, h) in heads.iter().enumerate() {
                for (k, line) in h.iter().enumerate() {
                    pg.text(
                        x + 3.0,
                        y + 9.5 + k as f64 * lh,
                        line,
                        Font::Bold,
                        size,
                        accent(),
                    );
                }
                x += wts[i];
            }
            b.y += head_h;
        };
        draw_head(self);
        for row in rows {
            let cells: Vec<Vec<String>> = (0..n)
                .map(|i| {
                    let t = row.get(i).map(String::as_str).unwrap_or("");
                    let mut w = wrap(t, Font::Regular, size, wts[i] - 6.0);
                    if w.is_empty() {
                        w.push(String::new());
                    }
                    w
                })
                .collect();
            let lines = cells.iter().map(Vec::len).max().unwrap_or(1);
            let h = lines as f64 * lh + 4.0;
            if self.y + h > BOTTOM {
                self.new_page();
                draw_head(self);
            }
            let y = self.y;
            let pg = self.page();
            pg.rect(MX, y, CW, h, None, Some((RULE, 0.3)));
            let mut x = MX;
            for (i, c) in cells.iter().enumerate() {
                for (k, line) in c.iter().enumerate() {
                    pg.text(
                        x + 3.0,
                        y + 8.5 + k as f64 * lh,
                        line,
                        Font::Regular,
                        size,
                        INK,
                    );
                }
                x += wts[i];
            }
            self.y += h;
        }
        self.y += 8.0;
    }
    fn figure(&mut self, id: &str, caption: &str, c: &Chart) {
        let h = 215.0;
        self.ensure(h + 34.0);
        let y = self.y;
        draw_chart(self.page(), c, MX, y, CW, h);
        let cap = format!("Figure {id}. {caption}");
        for (i, l) in wrap(&cap, Font::Italic, 8.0, CW).iter().enumerate() {
            self.page().text(
                MX,
                y + h + 11.0 + i as f64 * 10.0,
                l,
                Font::Italic,
                8.0,
                MUTED,
            );
        }
        self.y = y + h + 14.0 + wrap(&cap, Font::Italic, 8.0, CW).len() as f64 * 10.0;
    }
    fn code(&mut self, text: &str) {
        let size = 6.5;
        for line in text.lines() {
            self.ensure(9.0);
            let y = self.y;
            self.page().text(
                MX,
                y + size,
                &fit(line, Font::Regular, size, CW),
                Font::Regular,
                size,
                INK,
            );
            self.y += 8.0;
        }
        self.y += 6.0;
    }
}

fn draw_chart(p: &mut Page, c: &Chart, x: f64, y: f64, w: f64, h: f64) {
    let (ml, mr, mt, mb) = (46.0, 12.0, 10.0, 50.0);
    let a = chart::axes(c);
    let pw = w - ml - mr;
    let ph = h - mt - mb;
    let px = |v: f64| x + ml + (v - a.xmin()) / (a.xmax() - a.xmin()) * pw;
    let py = |v: f64| y + mt + ph - (v - a.ymin()) / (a.ymax() - a.ymin()) * ph;
    p.rect(x, y, w, h, Some(Rgb(1.0, 1.0, 1.0)), Some((RULE, 0.5)));
    let grid = Rgb(0.93, 0.94, 0.95);
    for &t in &a.xt {
        p.line(px(t), y + mt, px(t), y + mt + ph, grid, 0.4);
        p.text_center(
            px(t),
            y + mt + ph + 10.0,
            &chart::tick_label(t),
            Font::Regular,
            7.0,
            MUTED,
        );
    }
    for &t in &a.yt {
        let zero = t == 0.0;
        p.line(
            x + ml,
            py(t),
            x + ml + pw,
            py(t),
            if zero { Rgb(0.6, 0.63, 0.67) } else { grid },
            if zero { 0.7 } else { 0.4 },
        );
        p.text_right(
            x + ml - 4.0,
            py(t) + 2.5,
            &chart::tick_label(t),
            Font::Regular,
            7.0,
            MUTED,
        );
    }
    p.rect(
        x + ml,
        y + mt,
        pw,
        ph,
        None,
        Some((Rgb(0.6, 0.63, 0.67), 0.5)),
    );
    for (i, s) in c.series.iter().enumerate() {
        let pts: Vec<(f64, f64)> = s
            .points
            .iter()
            .filter(|(a, b)| a.is_finite() && b.is_finite())
            .map(|&(a, b)| (px(a), py(b)))
            .collect();
        if pts.len() >= 2 {
            p.polyline(&pts, Rgb::hex(PALETTE[i % 8]), 1.2);
        }
    }
    for m in &c.markers {
        p.circle(px(m.x), py(m.y), 2.2, Rgb::hex(0xf28e2b), None);
        p.text(
            px(m.x) + 3.5,
            py(m.y) - 3.0,
            &m.label,
            Font::Regular,
            7.0,
            INK,
        );
    }
    p.text_center(
        x + ml + pw / 2.0,
        y + mt + ph + 24.0,
        &c.x_label,
        Font::Regular,
        7.5,
        INK,
    );
    p.text_vertical(
        x + 9.0,
        y + mt + ph / 2.0,
        &c.y_label,
        Font::Regular,
        7.5,
        INK,
    );
    let (mut lx, mut ly) = (x + ml, y + h - 12.0);
    for (i, s) in c.series.iter().enumerate() {
        let wl = 18.0 + text_width(&s.name, Font::Regular, 7.0) + 10.0;
        if lx + wl > x + w - mr {
            lx = x + ml;
            ly += 9.0;
        }
        p.line(
            lx,
            ly - 2.5,
            lx + 13.0,
            ly - 2.5,
            Rgb::hex(PALETTE[i % 8]),
            1.4,
        );
        p.text(lx + 17.0, ly, &s.name, Font::Regular, 7.0, INK);
        lx += wl;
    }
}

fn cover_page(pb: &mut Pb, r: &Report) {
    pb.new_page();
    let c = &r.cover;
    let p = pb.page();
    p.rect(0.0, 0.0, A4.0, 24.0, Some(accent()), None);
    p.text(
        MX,
        15.5,
        "TECHNICAL REPORT  |  GENERATED BY ALDER",
        Font::Bold,
        7.5,
        Rgb(1.0, 1.0, 1.0),
    );
    p.text(
        MX,
        70.0,
        &format!("Report no. {}   Revision {}", c.report_no, c.revision),
        Font::Regular,
        8.0,
        MUTED,
    );
    let mut y = 120.0;
    for l in wrap(&c.title, Font::Bold, 24.0, CW) {
        p.text(MX, y, &l, Font::Bold, 24.0, accent());
        y += 30.0;
    }
    for l in wrap(&c.subtitle, Font::Regular, 11.0, CW) {
        p.text(MX, y + 4.0, &l, Font::Regular, 11.0, MUTED);
        y += 15.0;
    }
    pb.y = y + 36.0;
    for (k, v) in &c.fields {
        let lines = wrap(v, Font::Regular, 8.5, CW - 110.0);
        let h = lines.len() as f64 * 11.0 + 6.0;
        let yy = pb.y;
        let p = pb.page();
        p.rect(MX, yy, 100.0, h, Some(STRIPE), Some((RULE, 0.4)));
        p.rect(MX + 100.0, yy, CW - 100.0, h, None, Some((RULE, 0.4)));
        p.text(MX + 4.0, yy + 11.0, k, Font::Bold, 8.0, accent());
        for (i, l) in lines.iter().enumerate() {
            p.text(
                MX + 104.0,
                yy + 11.0 + i as f64 * 11.0,
                l,
                Font::Regular,
                8.5,
                INK,
            );
        }
        pb.y += h;
    }
    pb.y += 26.0;
    let y0 = pb.y;
    pb.page().text(
        MX,
        y0 + 8.0,
        "REPORT DOCUMENTATION PAGE",
        Font::Bold,
        9.0,
        accent(),
    );
    pb.page().line(MX, y0 + 13.0, MX + CW, y0 + 13.0, RULE, 0.6);
    pb.y = y0 + 24.0;
    pb.para("Abstract", 8.5, Font::Bold, accent(), 0.0);
    pb.para(&c.abstract_text, 8.5, Font::Regular, INK, 0.0);
    pb.para("Subject terms", 8.5, Font::Bold, accent(), 0.0);
    pb.para(&c.subject_terms, 8.5, Font::Regular, INK, 0.0);
}

fn contents_page(pb: &mut Pb, r: &Report, pages: &[(String, usize)]) {
    pb.new_page();
    let y0 = pb.y;
    pb.page()
        .text(MX, y0 + 8.0, "CONTENTS", Font::Bold, 9.5, accent());
    pb.page().line(MX, y0 + 13.0, MX + CW, y0 + 13.0, RULE, 0.6);
    pb.y = y0 + 26.0;
    for t in r.contents() {
        pb.ensure(14.0);
        let y = pb.y;
        let pg = pages
            .iter()
            .find(|(h, _)| h == t)
            .map(|(_, n)| n.to_string())
            .unwrap_or_default();
        let p = pb.page();
        p.text(MX, y + 9.0, t, Font::Regular, 9.0, INK);
        p.text_right(MX + CW, y + 9.0, &pg, Font::Regular, 9.0, INK);
        pb.y += 15.0;
    }
}

/// True when the headings starting at `i` are followed directly by a figure.
fn figure_follows(blocks: &[Block], i: usize) -> bool {
    blocks[i + 1..]
        .iter()
        .find(|b| !matches!(b, Block::Heading { .. }))
        .is_some_and(|b| matches!(b, Block::Figure { .. }))
}

fn layout(r: &Report, pages: &[(String, usize)]) -> Pb {
    let mut pb = Pb {
        doc: Doc::new(&r.cover.title),
        y: 0.0,
        found: Vec::new(),
    };
    cover_page(&mut pb, r);
    contents_page(&mut pb, r, pages);
    for (i, b) in r.blocks.iter().enumerate() {
        match b {
            Block::Heading { level: 2, text } => {
                // keep a section heading with the figure that follows it
                if figure_follows(&r.blocks, i) {
                    pb.ensure(290.0);
                }
                pb.heading2(text)
            }
            Block::Heading { text, .. } => {
                // keep a sub-heading with the figure that follows it
                if matches!(r.blocks.get(i + 1), Some(Block::Figure { .. })) {
                    pb.ensure(270.0);
                }
                pb.heading3(text)
            }
            Block::Para { text } => pb.para(text, 8.5, Font::Regular, INK, 0.0),
            Block::Bullets { items } => {
                for i in items {
                    let lines = wrap(i, Font::Regular, 8.5, CW - 14.0);
                    for (k, l) in lines.iter().enumerate() {
                        pb.ensure(14.0);
                        let y = pb.y;
                        if k == 0 {
                            pb.page()
                                .text(MX + 3.0, y + 8.5, "-", Font::Regular, 8.5, INK);
                        }
                        pb.page()
                            .text(MX + 14.0, y + 8.5, l, Font::Regular, 8.5, INK);
                        pb.y += 11.5;
                    }
                    pb.y += 1.5;
                }
                pb.y += 4.0;
            }
            Block::Table {
                id,
                caption,
                head,
                rows,
            } => pb.table(id, caption, head, rows),
            Block::Figure { id, caption, chart } => pb.figure(id, caption, chart),
            Block::Code { text } => pb.code(text),
            Block::Pending { text } => pb.pending(text),
        }
    }
    let n = pb.doc.pages.len();
    for (i, p) in pb.doc.pages.iter_mut().enumerate() {
        let y = p.h - 22.0;
        p.line(MX, y - 8.0, p.w - MX, y - 8.0, RULE, 0.5);
        p.text(MX, y, &r.footer, Font::Regular, 7.0, MUTED);
        p.text_right(
            p.w - MX,
            y,
            &format!("page {} of {n}", i + 1),
            Font::Regular,
            7.0,
            MUTED,
        );
    }
    pb
}

pub fn render(r: &Report) -> Vec<u8> {
    let first = layout(r, &[]);
    layout(r, &first.found).doc.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_words_are_broken_to_fit() {
        let hash = "a".repeat(64);
        let lines = wrap(&hash, Font::Regular, 7.5, 80.0);
        assert!(lines.len() > 1);
        assert!(lines
            .iter()
            .all(|l| text_width(l, Font::Regular, 7.5) <= 80.0));
        assert_eq!(lines.concat(), hash);
    }
}
