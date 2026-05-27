use super::rules::MatchCandidate;

/// Merges candidates from multiple sources (regex, ML, Presidio).
/// Conflict resolution: longer match wins; same length → higher confidence wins.
pub struct Merger {
    pub min_confidence: f64,
}

impl Merger {
    pub fn new(min_confidence: f64) -> Self {
        Self { min_confidence }
    }

    /// Merge candidates, filtering low-confidence and resolving overlaps.
    pub fn merge(&self, mut candidates: Vec<MatchCandidate>) -> Vec<MatchCandidate> {
        // Filter by confidence
        candidates.retain(|c| c.confidence >= self.min_confidence);

        if candidates.is_empty() {
            return Vec::new();
        }

        // Sort by start, then length descending
        Self::sort_candidates(&mut candidates);

        // Resolve overlaps: keep the best candidate at each position
        let mut result: Vec<MatchCandidate> = Vec::new();

        for candidate in candidates {
            let mut should_add = true;

            // Check overlap with existing result entries (from the end for efficiency)
            for i in (0..result.len()).rev() {
                let existing = &result[i];
                if existing.end <= candidate.start {
                    // No overlap, earlier entries won't overlap either since sorted
                    break;
                }
                if regions_overlap(existing.start, existing.end, candidate.start, candidate.end) {
                    // Conflict: pick the better one
                    let existing_len = existing.end - existing.start;
                    let candidate_len = candidate.end - candidate.start;

                    if candidate_len > existing_len {
                        // New candidate is longer → replace existing
                        result.remove(i);
                    } else if candidate_len == existing_len {
                        if candidate.confidence > existing.confidence {
                            result.remove(i);
                        } else if candidate.confidence == existing.confidence
                            && candidate.source == "regex"
                            && existing.source != "regex"
                        {
                            // At equal confidence, regex wins (more precise for structured data)
                            result.remove(i);
                        } else {
                            should_add = false;
                        }
                    } else {
                        // Existing is longer → keep existing
                        should_add = false;
                    }
                    break;
                }
            }

            if should_add {
                result.push(candidate);
            }
        }

        result
    }

    /// Sort candidates by start position ascending, then length descending.
    pub fn sort_candidates(candidates: &mut [MatchCandidate]) {
        candidates.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| b.end.cmp(&a.end)));
    }
}

fn regions_overlap(s1: usize, e1: usize, s2: usize, e2: usize) -> bool {
    s1 < e2 && s2 < e1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_candidate(start: usize, end: usize, confidence: f64, source: &str) -> MatchCandidate {
        MatchCandidate {
            start,
            end,
            original: "test".into(),
            category: "TEST".into(),
            confidence,
            source: source.into(),
            replacement_prefix: "T".into(),
        }
    }

    #[test]
    fn test_no_overlap() {
        let merger = Merger::new(0.0);
        let candidates = vec![
            make_candidate(0, 3, 1.0, "regex"),
            make_candidate(5, 8, 1.0, "regex"),
        ];
        let result = merger.merge(candidates);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn test_longer_wins() {
        let merger = Merger::new(0.0);
        let candidates = vec![
            make_candidate(0, 5, 0.8, "ml"),
            make_candidate(0, 10, 0.9, "ml"),
        ];
        let result = merger.merge(candidates);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].end - result[0].start, 10);
    }

    #[test]
    fn test_same_length_higher_confidence_wins() {
        let merger = Merger::new(0.0);
        let candidates = vec![
            make_candidate(0, 5, 0.7, "ml"),
            make_candidate(0, 5, 0.9, "ml"),
        ];
        let result = merger.merge(candidates);
        assert_eq!(result.len(), 1);
        assert!((result[0].confidence - 0.9).abs() < 1e-6);
    }

    #[test]
    fn test_same_length_same_confidence_regex_wins() {
        let merger = Merger::new(0.0);
        let candidates = vec![
            make_candidate(0, 5, 0.9, "ml"),
            make_candidate(0, 5, 0.9, "regex"),
        ];
        let result = merger.merge(candidates);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].source, "regex");
    }

    #[test]
    fn test_confidence_filter() {
        let merger = Merger::new(0.8);
        let candidates = vec![
            make_candidate(0, 5, 0.7, "ml"),
            make_candidate(3, 8, 0.9, "regex"),
        ];
        let result = merger.merge(candidates);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].source, "regex");
    }

    #[test]
    fn test_non_overlapping_adjacent() {
        let merger = Merger::new(0.0);
        let candidates = vec![
            make_candidate(0, 3, 1.0, "regex"),
            make_candidate(3, 6, 1.0, "regex"),
        ];
        let result = merger.merge(candidates);
        assert_eq!(result.len(), 2);
    }
}
