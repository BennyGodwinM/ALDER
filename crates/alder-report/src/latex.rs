//! LaTeX renderer: a self-contained `article` source. Tables use `longtable`; figures are the SVG
//! files that the Markdown export writes (`figures/<id>.svg`), included with the `svg` package
//! (needs Inkscape at compile time). Compile with `pdflatex --shell-escape`.

use crate::model::*;

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\textbackslash{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                o.push('\\');
                o.push(c);
            }
            '~' => o.push_str("\\textasciitilde{}"),
            '^' => o.push_str("\\textasciicircum{}"),
            '<' => o.push_str("\\textless{}"),
            '>' => o.push_str("\\textgreater{}"),
            '|' => o.push_str("\\textbar{}"),
            c => o.push(c),
        }
    }
    o
}

pub fn render(r: &Report) -> String {
    let c = &r.cover;
    let mut o = String::new();
    o.push_str("\\documentclass[10pt,a4paper]{article}\n\\usepackage[margin=2cm]{geometry}\n\\usepackage[T1]{fontenc}\n\\usepackage{longtable,array,graphicx,svg,xcolor,hyperref}\n\\definecolor{alder}{HTML}{1F3A5F}\n\\setlength{\\parindent}{0pt}\\setlength{\\parskip}{4pt}\n\\renewcommand{\\arraystretch}{1.15}\n");
    o.push_str(&format!(
        "\\title{{\\color{{alder}} {}\\\\[4pt]\\large {}}}\n\\author{{{}}}\n\\date{{{}}}\n\\begin{{document}}\n\\maketitle\n",
        escape(&c.title),
        escape(&c.subtitle),
        escape(&c.report_no),
        escape(
            c.fields
                .iter()
                .find(|(k, _)| k == "Date")
                .map(|(_, v)| v.as_str())
                .unwrap_or("")
        )
    ));
    o.push_str("\\begin{tabular}{@{}p{3.2cm}p{12.5cm}@{}}\n");
    for (k, v) in &c.fields {
        o.push_str(&format!("\\textbf{{{}}} & {} \\\\\n", escape(k), escape(v)));
    }
    o.push_str("\\end{tabular}\n\n");
    o.push_str(&format!(
        "\\section*{{Report documentation page}}\n\\textbf{{Abstract.}} {}\n\n\\textbf{{Subject terms.}} {}\n\n\\tableofcontents\n\\newpage\n",
        escape(&c.abstract_text),
        escape(&c.subject_terms)
    ));
    for b in &r.blocks {
        match b {
            Block::Heading { level: 2, text } => {
                // headings carry their own numbers, so the section is unnumbered but listed
                o.push_str(&format!(
                    "\\section*{{{0}}}\n\\addcontentsline{{toc}}{{section}}{{{0}}}\n",
                    escape(text)
                ));
            }
            Block::Heading { text, .. } => o.push_str(&format!("\\subsection*{{{}}}\n", escape(text))),
            Block::Para { text } => o.push_str(&format!("{}\n\n", escape(text))),
            Block::Bullets { items } => {
                o.push_str("\\begin{itemize}\n");
                for i in items {
                    o.push_str(&format!("\\item {}\n", escape(i)));
                }
                o.push_str("\\end{itemize}\n");
            }
            Block::Table {
                id,
                caption,
                head,
                rows,
            } => {
                let n = head.len().max(1);
                let w = 0.98 / n as f64;
                let spec = (0..n)
                    .map(|_| format!("p{{{:.3}\\linewidth}}", w - 0.02))
                    .collect::<Vec<_>>()
                    .join("");
                o.push_str(&format!(
                    "{{\\small\n\\begin{{longtable}}{{{spec}}}\n\\caption*{{\\textbf{{Table {}.}} {}}}\\\\\n\\hline\n{} \\\\\n\\hline\n\\endhead\n",
                    escape(id),
                    escape(caption),
                    head.iter().map(|h| format!("\\textbf{{{}}}", escape(h))).collect::<Vec<_>>().join(" & ")
                ));
                for row in rows {
                    o.push_str(&format!(
                        "{} \\\\\n",
                        row.iter().map(|x| escape(x)).collect::<Vec<_>>().join(" & ")
                    ));
                }
                o.push_str("\\hline\n\\end{longtable}\n}\n");
            }
            Block::Figure { id, caption, .. } => o.push_str(&format!(
                "\\begin{{figure}}[htbp]\\centering\n\\includesvg[width=\\linewidth]{{figures/{id}}}\n\\caption*{{\\textbf{{Figure {}.}} {}}}\n\\end{{figure}}\n",
                escape(id),
                escape(caption)
            )),
            // `verbatim` ends at the first `\end{verbatim}`, which a name in the contract may hold:
            // the text after it would be run as LaTeX. With a space it no longer matches.
            Block::Code { text } => o.push_str(&format!(
                "{{\\scriptsize\\begin{{verbatim}}\n{}\\end{{verbatim}}}}\n",
                text.replace("\\end{verbatim}", "\\end {verbatim}")
            )),
            Block::Pending { text } => o.push_str(&format!(
                "\\fbox{{\\parbox{{0.95\\linewidth}}{{\\textbf{{Pending.}} {}}}}}\n\n",
                escape(text)
            )),
        }
    }
    o.push_str(&format!(
        "\\vfill\\hrule\\small {}\n\\end{{document}}\n",
        escape(&r.footer)
    ));
    o
}
