//! Line comparison for Studio. Bound work even for a full 1 MiB draft.
use crate::article::escape;
use std::fmt::Write;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn revision_diff(before: &str, after: &str) -> String {
    if before == after {
        return tr!("원문이 같습니다.", "No changes.").into();
    }
    let left = before.split('\n').collect::<Vec<_>>();
    let right = after.split('\n').collect::<Vec<_>>();
    let common = |(a, b): &(&&str, &&str)| a == b;
    let start = left.iter().zip(&right).take_while(common).count();
    let end = left[start..]
        .iter()
        .rev()
        .zip(right[start..].iter().rev())
        .take_while(common)
        .count();
    let a = &left[start..left.len() - end];
    let b = &right[start..right.len() - end];
    let mut html = String::new();
    let mut line = |tag: &str, mark: &str, value: &str| {
        writeln!(html, "<{tag}>{mark} {}</{tag}>", escape(value)).unwrap();
    };
    for s in &left[start.saturating_sub(2)..start] {
        line("span", " ", s)
    }
    // For large rewrites show two blocks instead of allocating a quadratic table.
    let cols = b.len() + 1;
    if (a.len() + 1).saturating_mul(cols) > 500_000 || a.len() + b.len() > 5000 {
        for s in a.iter().take(250) {
            line("del", "−", s)
        }
        if a.len() > 250 {
            line(
                "span",
                "…",
                tr!("이전 원문 일부 생략", "Earlier text omitted"),
            )
        }
        for s in b.iter().take(250) {
            line("ins", "+", s)
        }
        if b.len() > 250 {
            line(
                "span",
                "…",
                tr!("최신 원문 일부 생략", "Latest text omitted"),
            )
        }
    } else {
        let mut lengths = vec![0u16; (a.len() + 1) * cols];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                let k = i * cols + j;
                lengths[k] = if a[i] == b[j] {
                    1 + lengths[k + cols + 1]
                } else {
                    lengths[k + 1].max(lengths[k + cols])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            let k = i * cols + j;
            if i < a.len() && j < b.len() && a[i] == b[j] {
                line("span", " ", a[i]);
                i += 1;
                j += 1;
            } else if j == b.len() || i < a.len() && lengths[k + cols] >= lengths[k + 1] {
                line("del", "−", a[i]);
                i += 1;
            } else {
                line("ins", "+", b[j]);
                j += 1;
            }
        }
    }
    for s in left[left.len() - end..].iter().take(2) {
        line("span", " ", s)
    }
    html
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diff_escapes_html_and_handles_insertion_deletion() {
        let out = revision_diff("가\n<script>\n다", "가\n나\n다");
        assert!(out.contains("<del>− &lt;script&gt;</del>") && out.contains("<ins>+ 나</ins>"));
        assert!(revision_diff("a", "a\nb").contains("+ b"));
        assert!(revision_diff("a\nb", "a").contains("− b"));
        assert!(revision_diff(&"x\n".repeat(3000), &"y\n".repeat(3000)).contains("생략"));
    }
}
