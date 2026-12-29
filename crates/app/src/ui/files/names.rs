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
    let mut latest = (0, 0);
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
        // A one-digit insertion can shift every subsequent grapheme.
        // Use each sibling's first difference, not a same-position match count.
        start = start.min(front);
        // Retain the extent of the later mismatch, not the earlier sibling's
        // possibly much longer span. Tuple ordering compares the start first.
        latest = latest.max((front, (name.len() - back).clamp(front + 1, stem)));
    }

    let balanced = |n: usize| {
        let tail = n.div_ceil(2).max(name.len() - stem).min(n);
        format!(
            "{}…{}",
            name[..n - tail].concat(),
            name[name.len() - tail..].concat()
        )
    };
    let (latest_start, end) = latest;
    if start < end {
        // Keep the whole number and its markers, not just the changed digit.
        let expand_left = |mut i: usize| {
            while i > 0 && marker(name[i - 1], &["第", "["]) {
                i -= 1;
            }
            i
        };
        let expand_right = |mut i: usize| {
            while i < stem && marker(name[i], &["卷", "巻", "集", "版", "]"]) {
                i += 1;
            }
            i
        };
        // Prefer a single gap when the prefix already distinguishes both neighbors.
        let prefix = expand_right(latest_start + 1);
        let needed = prefix + prefix.max(name.len() - stem);
        if needed < name.len() && fits(&balanced(needed)) {
            return longest(name.len(), fits, balanced);
        }
        let from = expand_left(start);
        // Keep the first mismatch against each neighbor. Only use the
        // far end (e.g. a publication year) if both need the same mismatch.
        let second = if latest_start > start {
            latest_start
        } else {
            end - 1
        };
        let to = expand_right(second + 1);
        let with_prefix = |left: usize, tail: &str| {
            (left > 0 && fits(&format!("…{tail}")))
                .then(|| longest(left, fits, |n| format!("{}…{tail}", name[..n].concat())))
        };

        // Drop a long common suffix before sacrificing the distinction itself.
        let extension = name[stem..].concat();
        let full = [(from, stem), (from, expand_right(end)), (start, end)];
        let anchors = [(from, to), (start, second + 1)];
        for (left, right) in full
            .into_iter()
            .chain(anchors.into_iter().filter(|_| second + 1 < end))
        {
            let suffix = if right < stem { "…" } else { "" };
            if right < stem {
                let label = format!("{}…{extension}", name[..right].concat().trim_end());
                if fits(&label) {
                    return label;
                }
            }
            let part = name[left..right].concat();
            let tail = format!("{}{suffix}{extension}", part.trim());
            if let Some(label) = with_prefix(left, &tail) {
                return label;
            }
        }

        // A long shared subtitle can separate a volume and an edition.
        // Elide it instead of reverting to two identical ends.
        let first_end = expand_right(start + 1);
        let last_start = expand_left(second);
        let first = name[from..first_end].concat();
        if first_end < last_start {
            let whole = expand_right(end);
            for right in [Some(whole), (to < whole).then_some(to)]
                .into_iter()
                .flatten()
            {
                let last = name[last_start..right].concat();
                let suffix = if right < stem { "…" } else { "" };
                let tail = format!("…{}{suffix}{extension}", last.trim());
                let label = format!("{}{tail}", name[..first_end].concat().trim_end());
                if fits(&label) {
                    return label;
                }
                // Drop shared digits before cutting the edition marker.
                if let Some(label) = with_prefix(from, &format!("{}{tail}", first.trim()))
                    .or_else(|| with_prefix(start, &format!("{}{tail}", name[start])))
                {
                    return label;
                }
            }
        }
        if latest_start > start + 1
            && let Some(label) = with_prefix(
                start,
                &format!("{}…{}…{extension}", name[start], name[latest_start]),
            )
        {
            return label;
        }
        for (left, part) in [(from, first.trim()), (start, name[start])] {
            if !part.is_empty()
                && let Some(label) = with_prefix(left, &format!("{part}…{extension}"))
            {
                return label;
            }
        }
    }

    longest(name.len(), fits, balanced)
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
    fn separated_differences_survive_a_long_subtitle() {
        let rows = [("01", "A"), ("02", "B")].map(|(volume, edition)| {
            row(&format!("The Midnight Express {volume} - The Voyage Across the Sea [{edition}] [Digital Deluxe Edition].cbz"))
        });
        for (i, (volume, edition)) in [("01", "[A]"), ("02", "[B]")].into_iter().enumerate() {
            let label = compact(&rows, i, 26., width);
            assert!(label.contains(volume) && label.contains(edition), "{label}");
            assert!(compact(&rows, i, 8., width).contains(volume));
            assert!(label.ends_with(".cbz") && width(&label) <= 26.);
        }
    }

    #[test]
    fn changing_digit_count_does_not_hide_a_volume_before_a_shared_subtitle() {
        let rows = [("9", "A"), ("10", "B")].map(|(n, edition)| {
            let subtitle = "The Voyage Across the Sea and the Last Night of Summer";
            row(&format!(
                "The Midnight Express {n} - {subtitle} [{edition}] Collector.cbz"
            ))
        });
        let labels = [0, 1].map(|i| compact(&rows, i, 26., width));
        assert!(
            labels[0].contains('9') && labels[1].contains("10"),
            "{labels:?}"
        );
    }

    #[test]
    fn each_neighbor_keeps_its_own_distinguishing_segment() {
        for subtitle_first in [false, true] {
            let rows = [(1, "A"), (2, "A"), (2, "B"), (3, "B")].map(|(n, edition)| {
                let subtitle = "The Voyage Across the Sea";
                let details = if subtitle_first {
                    format!("{subtitle} - [{edition}]")
                } else {
                    format!("[{edition}] - {subtitle}")
                };
                row(&format!("Saga 0{n} {details} (202{n}).cbz"))
            });
            for budget in [26., 12.] {
                let labels = [0, 1, 2, 3].map(|i| compact(&rows, i, budget, width));
                assert!(
                    labels[1].contains("[A]") && labels[2].contains("[B]"),
                    "{labels:?}"
                );
                assert!(labels[1].contains("02") && labels[2].contains("02"));
                assert!(labels.windows(2).all(|pair| pair[0] != pair[1]));
                assert!(
                    labels
                        .iter()
                        .all(|s| s.ends_with(".cbz") && width(s) <= budget)
                );
            }
        }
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
