use crate::file_tree::VisibleRow;
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn compact(
    rows: &[VisibleRow],
    index: usize,
    width: f32,
    measure: impl Fn(&str) -> f32,
) -> String {
    let row = &rows[index];
    let Some(entry) = &row.entry else {
        return String::new();
    };
    let fits = |text: &str| measure(text) <= width;
    if fits(&entry.name) {
        return entry.name.clone();
    }

    let name: Vec<_> = entry.name.graphemes(true).collect();
    let stem = name
        .iter()
        .rposition(|part| *part == ".")
        .filter(|&dot| !entry.is_directory && dot > 0)
        .unwrap_or(name.len());

    // A volume can differ from one sibling and an edition from the other.
    let mut start = stem;
    let mut end = 0;
    for sibling in [rows[..index].last(), rows.get(index + 1)]
        .into_iter()
        .flatten()
    {
        let Some(other) = &sibling.entry else {
            continue;
        };
        if sibling.path.parent() != row.path.parent() || other.is_directory != entry.is_directory {
            continue;
        }
        let parts = other.name.graphemes(true);
        let same = |(a, b): &(&str, &str)| a == b;
        let letters = name.iter().copied();
        let front = letters.clone().zip(parts.clone()).take_while(same).count();
        if front == 0 || front >= stem {
            continue;
        }
        let back = letters.rev().zip(parts.rev()).take_while(same).count();
        // Leave a boundary for insertions (e.g. volume 1 vs 10). Ignore
        // unrelated names where the changed part outweighs the shared text.
        let last = (name.len() - back).clamp(front + 1, stem);
        if front + back >= last - front {
            start = start.min(front);
            end = end.max(last);
        }
    }

    if start < end {
        // Keep the whole number and its markers, not just the changed digit.
        let mut from = start;
        let mut to = end;
        while from > 0 && marker(name[from - 1], &["第", "["]) {
            from -= 1;
        }
        while to < stem && marker(name[to], &["卷", "巻", "集", "版", "]"]) {
            to += 1;
        }

        // Drop a long common suffix before sacrificing the distinction itself.
        let extension = name[stem..].concat();
        for (left, right) in [(from, stem), (from, to), (start, end)] {
            let suffix = if right < stem { "…" } else { "" };
            if right < stem {
                let label = format!("{}…{extension}", name[..right].concat().trim_end());
                if fits(&label) {
                    return label;
                }
            }
            let part = name[left..right].concat();
            let tail = format!("{}{suffix}{extension}", part.trim());
            if left > 0 && fits(&format!("…{tail}")) {
                return longest(left, fits, |n| format!("{}…{tail}", name[..n].concat()));
            }
        }
    }

    // Without a useful difference, balance both ends but reserve the extension.
    longest(name.len(), fits, |n| {
        let tail = n.div_ceil(2).max(name.len() - stem).min(n);
        format!(
            "{}…{}",
            name[..n - tail].concat(),
            name[name.len() - tail..].concat()
        )
    })
}

fn marker(part: &str, markers: &[&str]) -> bool {
    part == " " || part.starts_with(char::is_numeric) || markers.contains(&part)
}

// Text shaping is expensive. Probe only logarithmically many lengths per visible row.
fn longest(count: usize, fits: impl Fn(&str) -> bool, label: impl Fn(usize) -> String) -> String {
    let mut low = 0;
    let mut high = count;
    let mut best = String::new();
    while low < high {
        let mid = (low + high) / 2;
        let candidate = label(mid);
        if fits(&candidate) {
            best = candidate;
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{DirectoryEntry, EntryKind};
    use crate::file_tree::RowKind;
    use std::cell::Cell;
    use std::path::Path;

    fn row(name: &str) -> VisibleRow {
        let path = Path::new("series").join(name);
        VisibleRow {
            entry: Some(DirectoryEntry {
                name: name.into(),
                entry_path: path.clone(),
                path: path.clone(),
                is_directory: false,
                kind: EntryKind::Archive,
                size: None,
                modified: None,
                created: None,
            }),
            path,
            kind: RowKind::Entry,
            depth: 0,
            expanded: false,
            cycle: false,
            error: None,
        }
    }

    fn width(text: &str) -> f32 {
        text.graphemes(true).count() as f32
    }

    #[test]
    fn keeps_both_volume_and_edition_before_a_long_common_suffix() {
        let rows = ["第03卷 [初版]", "第03卷 [修訂]", "第04卷 [修訂]"].map(|issue| {
            row(&format!(
                "[水色社] 夜行列車與海岸小鎮的四季紀行 {issue} [特裝版・全彩附錄・繁體中文版].zip"
            ))
        });
        let label = compact(&rows, 1, 20., width);
        assert_eq!(label, "[水色社]…第03卷 [修訂]….zip");
        assert!(compact(&rows, 0, 14., width).contains("[初版]"));
        assert!(compact(&rows, 2, 10., width).contains("第04卷"));
        assert!(compact(&rows, 2, 7., width).contains('4'));
    }

    #[test]
    fn omits_only_the_common_suffix_when_the_whole_prefix_fits() {
        let rows = ["1", "10"].map(|n| row(&format!("Series {n} Special Edition.cbz")));
        assert_eq!(compact(&rows, 0, 14., width), "Series 1….cbz");
        assert_eq!(compact(&rows, 1, 14., width), "Series 10….cbz");
    }

    #[test]
    fn only_adjacent_siblings_influence_the_label() {
        let book = row("Long series 01 extra notes.cbz");
        let mut other = row("Long series 02 extra notes.cbz");
        let alone = compact(std::slice::from_ref(&book), 0, 12., width);
        assert_eq!(alone, "Long …es.cbz");
        let rows = [book.clone(), row("Unrelated.zip"), other.clone()];
        assert_eq!(compact(&rows, 0, 12., width), alone);
        other.path = Path::new("elsewhere").join(&other.path);
        assert_eq!(compact(&[other, book], 1, 12., width), alone);
    }

    #[test]
    fn keeps_graphemes_whole_and_fits_even_narrow_widths() {
        let rows = [row("e\u{301}👩🏽‍🚀星空列車の旅.zip")];
        assert_eq!(compact(&rows, 0, 7., width), "e\u{301}👩🏽‍🚀….zip");
        assert_eq!(compact(&rows, 0, 5., width), "….zip");
        assert_eq!(compact(&rows, 0, 1., width), "…");
        assert_eq!(compact(&rows, 0, 0., width), "");
    }

    #[test]
    fn measures_short_names_once_and_searches_long_names_by_width() {
        let calls = Cell::new(0);
        let measure = |text: &str| {
            calls.set(calls.get() + 1);
            width(text) + text.matches('寬').count() as f32
        };
        assert_eq!(compact(&[row("01.zip")], 0, 6., measure), "01.zip");
        assert_eq!(calls.replace(0), 1);
        let rows = [row(&format!("{}.zip", "寬".repeat(80)))];
        assert_eq!(compact(&rows, 0, 10., measure), "寬寬….zip");
        assert!(calls.get() <= 9);
    }
}
