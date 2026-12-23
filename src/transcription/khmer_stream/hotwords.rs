//! Aho-Corasick hotword biasing graph with advance-and-rollback scoring and
//! dual word-start / unspaced-Khmer variants.

use std::collections::{HashMap, HashSet, VecDeque};

use super::onnx_meta::each_field;

const SPACE_PIECE: char = '▁';

/// Reads `(piece, score)` pairs from a SentencePiece `bpe.model` file.
pub(crate) fn read_bpe_pieces(bytes: &[u8]) -> Result<Vec<(String, f64)>, String> {
    let mut pieces = Vec::new();
    each_field(bytes, 0, bytes.len(), |f| {
        if f.num == 1 && f.wire == 2 {
            let mut piece = String::new();
            let mut score = 0.0_f64;
            each_field(f.bytes, 0, f.bytes.len(), |sub| {
                if sub.num == 1 && sub.wire == 2 {
                    piece = std::str::from_utf8(sub.bytes)
                        .map_err(|e| e.to_string())?
                        .to_owned();
                } else if sub.num == 2 && sub.wire == 5 {
                    score = f64::from(f32::from_le_bytes([
                        sub.bytes[0],
                        sub.bytes[1],
                        sub.bytes[2],
                        sub.bytes[3],
                    ]));
                }
                Ok(())
            })?;
            pieces.push((piece, score));
        }
        Ok(())
    })?;
    if pieces.is_empty() {
        return Err("bpe.model contains no SentencePiece pieces".into());
    }
    Ok(pieces)
}

/// Viterbi subword tokenizer over SentencePiece pieces.
pub(crate) struct Tokenizer {
    ids: HashMap<String, i32>,
    scores: HashMap<String, f64>,
    max_char_len: usize,
}

impl Tokenizer {
    pub(crate) fn new(pieces: &[(String, f64)], reserved: usize) -> Self {
        let mut ids = HashMap::new();
        let mut scores = HashMap::new();
        let mut max_char_len = 1usize;
        for (idx, (piece, score)) in pieces.iter().enumerate() {
            if idx < reserved || piece.is_empty() {
                continue;
            }
            max_char_len = max_char_len.max(piece.chars().count());
            ids.insert(piece.clone(), idx as i32);
            scores.insert(piece.clone(), *score);
        }
        Self {
            ids,
            scores,
            max_char_len,
        }
    }

    pub(crate) fn encode(&self, text: &str, word_start: bool) -> Option<Vec<i32>> {
        let collapsed: Vec<&str> = text.split_whitespace().collect();
        if collapsed.is_empty() {
            return None;
        }
        let mut s = String::new();
        if word_start {
            s.push(SPACE_PIECE);
        }
        for (i, part) in collapsed.iter().enumerate() {
            if i > 0 {
                s.push(SPACE_PIECE);
            }
            s.push_str(part);
        }
        let chars: Vec<(usize, char)> = s.char_indices().collect();
        let n = chars.len();
        let byte_at = |ci: usize| {
            if ci == n { s.len() } else { chars[ci].0 }
        };
        let mut best = vec![f64::NEG_INFINITY; n + 1];
        let mut back = vec![0usize; n + 1];
        best[0] = 0.0;
        for end in 1..=n {
            let start_min = end.saturating_sub(self.max_char_len);
            for start in start_min..end {
                if best[start] == f64::NEG_INFINITY {
                    continue;
                }
                let piece = &s[byte_at(start)..byte_at(end)];
                if let Some(&sc) = self.scores.get(piece)
                    && best[start] + sc > best[end]
                {
                    best[end] = best[start] + sc;
                    back[end] = start;
                }
            }
        }
        if best[n] == f64::NEG_INFINITY {
            return None;
        }
        let mut out = Vec::new();
        let mut end = n;
        while end > 0 {
            let start = back[end];
            let piece = &s[byte_at(start)..byte_at(end)];
            out.push(self.ids[piece]);
            end = start;
        }
        out.reverse();
        Some(out)
    }
}

struct Node {
    next: HashMap<i32, usize>,
    fail: usize,
    bonus: f64,
    total: f64,
    is_end: bool,
    final_score: f64,
    reward: f64,
}

/// Arena-backed Aho-Corasick trie for streaming beam-search hotword biasing.
pub(crate) struct ContextGraph {
    nodes: Vec<Node>,
    pub(crate) num_phrases: usize,
}

impl ContextGraph {
    pub(crate) fn new(phrases: &[(Vec<i32>, f64)], advance: f64) -> Self {
        let mut nodes = vec![Node {
            next: HashMap::new(),
            fail: 0,
            bonus: 0.0,
            total: 0.0,
            is_end: false,
            final_score: 0.0,
            reward: 0.0,
        }];
        let mut num_phrases = 0usize;
        for (tokens, score) in phrases {
            if tokens.is_empty() {
                continue;
            }
            num_phrases += 1;
            let mut cur = 0usize;
            let per_token = advance * score / tokens.len() as f64;
            for &tok in tokens {
                let nxt = if let Some(&id) = nodes[cur].next.get(&tok) {
                    id
                } else {
                    let id = nodes.len();
                    nodes.push(Node {
                        next: HashMap::new(),
                        fail: 0,
                        bonus: 0.0,
                        total: 0.0,
                        is_end: false,
                        final_score: 0.0,
                        reward: 0.0,
                    });
                    nodes[cur].next.insert(tok, id);
                    id
                };
                if per_token > nodes[nxt].bonus {
                    nodes[nxt].bonus = per_token;
                }
                nodes[nxt].total = nodes[cur].total + nodes[nxt].bonus;
                cur = nxt;
            }
            nodes[cur].is_end = true;
            if *score > nodes[cur].final_score {
                nodes[cur].final_score = *score;
            }
        }
        let mut queue = VecDeque::new();
        let root_children: Vec<usize> = nodes[0].next.values().copied().collect();
        for child in root_children {
            nodes[child].fail = 0;
            queue.push_back(child);
        }
        while let Some(node_id) = queue.pop_front() {
            let mut ended = nodes[node_id].is_end.then_some(node_id);
            let mut f = nodes[node_id].fail;
            while ended.is_none() && f != 0 {
                if nodes[f].is_end {
                    ended = Some(f);
                }
                f = nodes[f].fail;
            }
            nodes[node_id].reward = ended.map_or(0.0, |id| nodes[id].final_score);
            let children: Vec<(i32, usize)> =
                nodes[node_id].next.iter().map(|(&t, &c)| (t, c)).collect();
            for (tok, child) in children {
                let mut f = nodes[node_id].fail;
                while f != 0 && !nodes[f].next.contains_key(&tok) {
                    f = nodes[f].fail;
                }
                let target = nodes[f].next.get(&tok).copied().unwrap_or(0);
                nodes[child].fail = if target == child { 0 } else { target };
                queue.push_back(child);
            }
        }
        Self { nodes, num_phrases }
    }

    /// Returns `(score_delta, next_state)`.
    pub(crate) fn step(&self, state: usize, token: i32) -> (f64, usize) {
        if let Some(&nxt) = self.nodes[state].next.get(&token) {
            return (self.nodes[nxt].bonus + self.nodes[nxt].reward, nxt);
        }
        let mut node = self.nodes[state].fail;
        while node != 0 && !self.nodes[node].next.contains_key(&token) {
            node = self.nodes[node].fail;
        }
        let nxt = self.nodes[node].next.get(&token).copied().unwrap_or(0);
        let delta = self.nodes[nxt].total - self.nodes[state].total + self.nodes[nxt].reward;
        (delta, nxt)
    }

    pub(crate) fn pending(&self, state: usize) -> f64 {
        self.nodes[state].total
    }
}

pub(crate) fn parse_hotwords<'a>(
    lines: impl IntoIterator<Item = &'a str>,
    default_score: f64,
) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    for raw in lines {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut score = default_score;
        let mut text = line;
        if let Some((head, tail)) = line.rsplit_once(" :")
            && let Ok(parsed) = tail.trim().parse::<f64>()
        {
            score = parsed;
            text = head.trim();
        }
        if !text.is_empty() {
            out.push((text.to_owned(), score));
        }
    }
    out
}

/// Builds a hotword graph with both word-initial (`▁word`) and unspaced Khmer
/// (`word`) variants.
pub(crate) fn build_graph(
    hotwords: &[(String, f64)],
    tokenizer: &Tokenizer,
    advance: f64,
) -> (ContextGraph, Vec<String>) {
    let mut phrases = Vec::new();
    let mut skipped = Vec::new();
    for (text, score) in hotwords {
        let mut seen = HashSet::new();
        for start in [true, false] {
            if let Some(toks) = tokenizer.encode(text, start)
                && seen.insert(toks.clone())
            {
                phrases.push((toks, *score));
            }
        }
        if seen.is_empty() {
            skipped.push(text.clone());
        }
    }
    (ContextGraph::new(&phrases, advance), skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scores_and_rolls_back_partial_match() {
        let parsed = parse_hotwords(["SOOR :4.5", "# comment", "ភ្នំពេញ  # city"], 3.0);
        assert_eq!(
            parsed,
            vec![("SOOR".to_owned(), 4.5), ("ភ្នំពេញ".to_owned(), 3.0)]
        );
        let graph = ContextGraph::new(&[(vec![10, 20, 30], 6.0)], 0.5);
        let (b1, s1) = graph.step(0, 10);
        let (b2, s2) = graph.step(s1, 99);
        assert_eq!(s2, 0);
        assert!((b1 + b2).abs() < 1e-9, "partial bonus must roll back");
    }

    #[test]
    fn dual_variants_work_for_unspaced_khmer_hotwords() {
        let pieces = vec![
            ("<blk>".into(), 0.0),
            ("<sos>".into(), 0.0),
            ("<eos>".into(), 0.0),
            ("▁".into(), -1.0),
            ("ក".into(), -1.0),
            ("ខ".into(), -1.0),
        ];
        let tok = Tokenizer::new(&pieces, 3);
        let (graph, skipped) = build_graph(&[("កខ".into(), 4.0)], &tok, 0.5);
        assert!(skipped.is_empty());
        assert_eq!(graph.num_phrases, 2);
    }
}
