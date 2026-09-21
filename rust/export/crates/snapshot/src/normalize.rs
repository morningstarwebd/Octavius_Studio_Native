use ner_protocol::snapshot::ExportSnapshot;

pub fn normalize_snapshot(snapshot: &mut ExportSnapshot) {
    // Ensure frame range is consistent
    if snapshot.start_frame >= snapshot.end_frame {
        snapshot.end_frame = snapshot.total_frames;
    }

    // Ensure fps is positive
    if snapshot.fps <= 0.0 {
        snapshot.fps = 30.0;
    }

    // Normalize clip display/trim ranges
    for clip in &mut snapshot.clips {
        normalize_time_range(&mut clip.display);
        normalize_time_range(&mut clip.trim);

        // Ensure trim doesn't exceed display
        if clip.trim.from > clip.display.from {
            clip.trim.from = clip.display.from;
        }
        if clip.trim.to > clip.display.to {
            clip.trim.to = clip.display.to;
        }
    }
}

fn normalize_time_range(range: &mut ner_protocol::snapshot::TimeRange) {
    if range.from < 0.0 {
        range.from = 0.0;
    }
    if range.to < range.from {
        range.to = range.from;
    }
}
