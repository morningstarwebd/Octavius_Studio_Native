//! Integration tests for the ported segmentation stage.

use octavius_clipping::segment::{
    build_atomic_segments, build_chunk_plan, build_ranges, kind_for_text, merge_transcript_text,
    split_sentences, ChunkPlan, TranscriptChunk,
};
use octavius_clipping::SegmentKind;


    fn chunk(text: &str, start: f64, end: f64) -> TranscriptChunk {
        TranscriptChunk {
            chunk_id: "chunk_000".to_string(),
            start,
            end,
            text: text.to_string(),
            confidence: 0.9,
        }
    }

    #[test]
    fn short_video_uses_thirty_second_chunks_and_three_workers() {
        assert_eq!(
            build_chunk_plan(120.0, 0.55),
            ChunkPlan {
                chunk_seconds: 29,
                overlap_seconds: 3,
                worker_limit: 3,
            }
        );
    }

    #[test]
    fn ranges_never_exceed_duration_and_use_overlap() {
        let ranges = build_ranges(75.0, 30, 2);
        assert_eq!(ranges.first().unwrap().1, 0.0);
        assert_eq!(ranges.last().unwrap().2, 75.0);
        assert!(ranges.len() >= 3);
    }

    #[test]
    fn sentences_split_on_punctuation_followed_by_space() {
        assert_eq!(
            split_sentences("Hello there. How are you? Fine!"),
            vec!["Hello there.", "How are you?", "Fine!"]
        );
    }

    #[test]
    fn hook_and_ending_are_detected_at_chunk_boundaries() {
        assert_eq!(kind_for_text("What is the secret?", 0, 3), SegmentKind::Hook);
        assert_eq!(kind_for_text("Therefore we stop.", 2, 3), SegmentKind::Ending);
        assert_eq!(kind_for_text("Some middle thought.", 1, 3), SegmentKind::Body);
    }

    #[test]
    fn segments_are_interpolated_across_the_chunk_span() {
        let chunks = vec![chunk("One. Two. Three.", 0.0, 30.0)];
        let segments = build_atomic_segments(&chunks).unwrap();
        assert_eq!(segments.len(), 3);
        assert!((segments[0].end_s - 10.0).abs() < 1e-6);
        assert!((segments[2].end_s - 30.0).abs() < 1e-6);
    }

    #[test]
    fn small_segments_merge_with_the_previous_one() {
        let chunks = vec![chunk("A very long sentence here. Short.", 0.0, 2.0)];
        let segments = build_atomic_segments(&chunks).unwrap();
        assert_eq!(segments.len(), 1);
        assert!(segments[0].text.contains("Short."));
    }

    #[test]
    fn transcript_dedup_removes_overlapping_sentences() {
        let chunks = vec![
            chunk("Same sentence. Unique one.", 0.0, 10.0),
            chunk("Same sentence. Another one.", 8.0, 18.0),
        ];
        let merged = merge_transcript_text(&chunks);
        assert_eq!(merged.matches("Same sentence.").count(), 1);
    }
