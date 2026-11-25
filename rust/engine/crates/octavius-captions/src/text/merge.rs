//! Order-safe merge with overlap dedup (source `chunk_merger.py`).

use crate::types::{Chunk, TimedText};

#[derive(Clone, Debug, PartialEq)]
pub struct MergedOutput {
    pub text: String,
    pub segments: Vec<TimedText>,
}

pub fn merge_chunks(processed: &[Chunk]) -> MergedOutput {
    if processed.is_empty() {
        return MergedOutput { text: String::new(), segments: Vec::new() };
    }
    let mut sorted: Vec<&Chunk> = processed.iter().collect();
    sorted.sort_by_key(|c| c.index);

    let mut full_text = String::new();
    let mut segments = Vec::new();
    for chunk in sorted {
        let mut text = chunk.final_text.clone().unwrap_or_default();
        if text.trim().is_empty() { continue; }

        if !full_text.is_empty() {
            let end_words: Vec<&str> = full_text.split_whitespace().collect();
            let end_words: Vec<&str> = end_words.into_iter().rev().take(10).collect::<Vec<_>>().into_iter().rev().collect();
            let start_words: Vec<&str> = text.split_whitespace().take(10).collect();
            for i in (1..=start_words.len()).rev() {
                let overlap = start_words[..i].join(" ").to_lowercase();
                let tail = end_words[end_words.len().saturating_sub(i)..].join(" ").to_lowercase();
                if overlap == tail {
                    text = text.split_whitespace().skip(i).collect::<Vec<_>>().join(" ");
                    break;
                }
            }
        }

        if !text.trim().is_empty() {
            segments.push(TimedText { text: text.trim().to_string(), start: chunk.start_time, end: chunk.end_time });
            if !full_text.is_empty() { full_text.push(' '); }
            full_text.push_str(text.trim());
        }
    }
    MergedOutput { text: full_text, segments }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(index: usize, text: &str, start: f64, end: f64) -> Chunk {
        let mut c = Chunk::new(index, Vec::new(), start, end);
        c.final_text = Some(text.to_string());
        c
    }

    #[test]
    fn t037_merge_order_by_index() {
        let c = [chunk(2, "third", 4.0, 6.0), chunk(0, "first", 0.0, 2.0), chunk(1, "second", 2.0, 4.0)];
        assert_eq!(merge_chunks(&c).text, "first second third");
    }

    #[test]
    fn t038_merge_overlap_10_words() {
        let a = "one two three four five six seven eight nine ten eleven";
        let b = "two three four five six seven eight nine ten eleven twelve";
        let c = [chunk(0, a, 0.0, 5.0), chunk(1, b, 5.0, 10.0)];
        let out = merge_chunks(&c);
        assert!(out.text.contains("twelve"));
        assert!(!out.text.ends_with("eleven eleven"));
        assert_eq!(out.segments[1].text, "twelve");
    }

    #[test]
    fn t039_merge_case_insensitive() {
        let c = [chunk(0, "Hello World", 0.0, 1.0), chunk(1, "hello world again", 1.0, 2.0)];
        assert_eq!(merge_chunks(&c).text, "Hello World again");
    }

    #[test]
    fn t040_merge_empty_text_skipped() {
        let c = [chunk(0, "first", 0.0, 1.0), chunk(1, "   ", 1.0, 2.0), chunk(2, "last", 2.0, 3.0)];
        let out = merge_chunks(&c);
        assert_eq!(out.text, "first last");
        assert_eq!(out.segments.len(), 2);
    }

    #[test]
    fn t041_merge_no_overlap() {
        let c = [chunk(0, "alpha", 0.0, 1.0), chunk(1, "beta", 1.0, 2.0)];
        assert_eq!(merge_chunks(&c).text, "alpha beta");
    }

    #[test]
    fn t042_merge_empty_input() {
        assert_eq!(merge_chunks(&[]), MergedOutput { text: String::new(), segments: Vec::new() });
    }

    #[test]
    fn t154_parity_merge_dedup() {
        let c = [chunk(0, "a b c d e", 0.0, 1.0), chunk(1, "d e f g", 1.0, 2.0)];
        assert_eq!(merge_chunks(&c).text, "a b c d e f g");
    }
}
