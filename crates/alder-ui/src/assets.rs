//! Static files of the page, compiled in. A new screen file or stylesheet is added here (one line).

const FILES: &[(&str, &str)] = &[
    ("shell.css", include_str!("../assets/shell.css")),
    ("shell.js", include_str!("../assets/shell.js")),
    ("chart.js", include_str!("../assets/chart.js")),
    (
        "screens/welcome.js",
        include_str!("../assets/screens/welcome.js"),
    ),
    (
        "screens/overview.js",
        include_str!("../assets/screens/overview.js"),
    ),
    (
        "screens/project.js",
        include_str!("../assets/screens/project.js"),
    ),
    (
        "screens/import.js",
        include_str!("../assets/screens/import.js"),
    ),
    ("screens/vn.js", include_str!("../assets/screens/vn.js")),
    (
        "screens/analyses.js",
        include_str!("../assets/screens/analyses.js"),
    ),
    (
        "screens/cases.js",
        include_str!("../assets/screens/cases.js"),
    ),
    (
        "screens/margins.js",
        include_str!("../assets/screens/margins.js"),
    ),
    (
        "screens/weight.js",
        include_str!("../assets/screens/weight.js"),
    ),
    (
        "screens/spanwise.js",
        include_str!("../assets/screens/spanwise.js"),
    ),
    ("screens/gust.js", include_str!("../assets/screens/gust.js")),
    ("screens/mil.js", include_str!("../assets/screens/mil.js")),
    (
        "screens/report.js",
        include_str!("../assets/screens/report.js"),
    ),
    (
        "screens/trace.js",
        include_str!("../assets/screens/trace.js"),
    ),
    (
        "screens/update.js",
        include_str!("../assets/screens/update.js"),
    ),
    (
        "screens/plugins.js",
        include_str!("../assets/screens/plugins.js"),
    ),
];

/// The file under `/assets/<path>` and its content type, or None.
pub fn get(path: &str) -> Option<(&'static str, &'static str)> {
    let (_, body) = FILES.iter().find(|(p, _)| *p == path)?;
    let ct = if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else {
        "text/javascript; charset=utf-8"
    };
    Some((ct, body))
}
