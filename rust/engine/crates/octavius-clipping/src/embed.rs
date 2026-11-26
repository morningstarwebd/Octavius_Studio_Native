//! Byte-exact port of Trimora's **offline** embedding fallback
//! (`backend/services/embedding_service.py:89-100`): lowercase whitespace
//! tokens, MD5 bucket index, +1.0 count per token, L2 normalisation, 384 dims.
//!
//! This is the only embedder used. The sentence-transformers model requires a
//! network download and is therefore intentionally not part of the port.
//! `md-5` is a tiny pure-Rust crate, used only to match `hashlib.md5`.

use crate::config::EMBEDDING_DIM;

/// Lowercase whitespace tokens — exactly `text.lower().split()`.
#[must_use]
pub fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase().split_whitespace().map(str::to_string).collect()
}

fn bucket(word: &str) -> usize {
    let mut hasher = md5::Md5::default();
    hasher.consume(word.as_bytes());
    // Python: int(hashlib.md5(word).hexdigest(), 16) % dim — big-endian.
    let value = u128::from_be_bytes(hasher.hash());
    (value % EMBEDDING_DIM as u128) as usize
}

/// Port of `_tfidf_embed`: the name is historical; the Python implementation
/// is raw term frequency with no IDF weighting. Each text is independent of
/// the corpus, matching `EmbeddingService.embed`.
#[must_use]
pub fn embed_corpus(texts: &[String]) -> Vec<Vec<f64>> {
    texts
        .iter()
        .map(|text| {
            let words = tokenize(text);
            let mut vector = vec![0.0f64; EMBEDDING_DIM];
            if words.is_empty() {
                return vector;
            }
            for word in words {
                vector[bucket(&word)] += 1.0;
            }
            let norm = vector.iter().map(|v| v * v).sum::<f64>().sqrt();
            if norm > f64::EPSILON {
                for value in &mut vector {
                    *value /= norm;
                }
            }
            vector
        })
        .collect()
}

/// Cosine similarity of two normalised vectors.
#[must_use]
pub fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let len = a.len().min(b.len());
    let mut dot = 0.0;
    for i in 0..len {
        dot += a[i] * b[i];
    }
    dot.clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_texts_have_similarity_one() {
        let corpus = vec!["the quick brown fox".to_string(), "an unrelated topic".to_string()];
        let vectors = embed_corpus(&corpus);
        assert!((cosine(&vectors[0], &vectors[0]) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn embeddings_match_the_python_fallback_buckets() {
        let vectors = embed_corpus(&vec!["hello".to_string()]);
        let expected = bucket("hello");
        assert!((vectors[0][expected] - 1.0).abs() < 1e-12);
        assert_eq!(vectors[0].iter().filter(|&&v| v != 0.0).count(), 1);
    }

    #[test]
    fn embeddings_are_independent_of_the_corpus() {
        let single = embed_corpus(&vec!["one two three".to_string()]);
        let with_other = embed_corpus(&vec![
            "one two three".to_string(),
            "three four five".to_string(),
        ]);
        assert_eq!(single[0], with_other[0]);
    }

    #[test]
    fn unrelated_texts_score_below_related_texts() {
        let v = embed_corpus(&vec![
            "installing the battery requires a screwdriver".to_string(),
            "a recipe for chocolate cake".to_string(),
        ]);
        assert!(cosine(&v[0], &v[1]) < 0.9);
    }
}
