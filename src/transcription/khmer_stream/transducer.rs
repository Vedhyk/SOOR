//! Runtime-agnostic streaming transducer decoding engine for SOOR.
//!
//! Combines `dsp` (`OnlineFbank` + `Resampler`), `hotwords` (`ContextGraph`),
//! and `words` (`build_words` backed by SOOR's CRF Khmer word splitter) into a
//! single streaming session supporting greedy search, modified beam search,
//! blank penalty, hotword biasing, 3-rule endpointing, and 40 ms word timing.

use std::collections::HashMap;

use super::dsp::{NUM_MEL, OnlineFbank, Resampler, SAMPLE_RATE};
use super::hotwords::ContextGraph;
use super::words::{FRAME_SECONDS, TimedWord, build_words};

pub(crate) const BLANK: i32 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DecodingMethod {
    GreedySearch,
    ModifiedBeamSearch,
}

#[derive(Clone, Debug)]
pub(crate) struct TransducerConfig {
    pub(crate) chunk_frames: usize,
    pub(crate) chunk_shift: usize,
    pub(crate) context_size: usize,
    pub(crate) decoding_method: DecodingMethod,
    pub(crate) blank_penalty: f32,
    pub(crate) max_active_paths: usize,
    pub(crate) endpointing: bool,
    pub(crate) rule1_min_trailing_silence: f64,
    pub(crate) rule2_min_trailing_silence: f64,
    pub(crate) rule3_min_utterance_length: f64,
}

impl Default for TransducerConfig {
    fn default() -> Self {
        Self {
            chunk_frames: 45,
            chunk_shift: 32,
            context_size: 2,
            decoding_method: DecodingMethod::ModifiedBeamSearch,
            blank_penalty: 1.5,
            max_active_paths: 4,
            endpointing: false,
            rule1_min_trailing_silence: 2.4,
            rule2_min_trailing_silence: 1.2,
            rule3_min_utterance_length: 20.0,
        }
    }
}

/// Abstract inference backend for a 3-part streaming transducer
/// (`encoder`, `decoder`, `joiner`).
pub(crate) trait TransducerBackend {
    type State;

    fn initial_state(&self) -> Self::State;

    /// Consumes `chunk_frames * NUM_MEL` features and returns `(num_frames, dim, encoder_out)`.
    fn run_encoder(
        &self,
        state: &mut Self::State,
        features: &[f32],
        chunk_frames: usize,
    ) -> Result<(usize, usize, Vec<f32>), String>;

    /// Maps `context_size` token IDs to a decoder embedding vector.
    fn run_decoder(&self, context: &[i32]) -> Result<Vec<f32>, String>;

    /// Maps one encoder frame and `batch` decoder vectors to flattened `[batch * vocab]` logits.
    fn run_joiner(
        &self,
        enc_frame: &[f32],
        dec_vectors: &[Vec<f32>],
    ) -> Result<(usize, Vec<f32>), String>;
}

/// Parses a `tokens.txt` vocabulary file (`piece id` per line).
pub(crate) fn load_tokens(text: &str) -> Result<Vec<String>, String> {
    let mut table: HashMap<usize, String> = HashMap::new();
    let mut max_id = None::<usize>;
    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        let (piece, idx_str) = line
            .rsplit_once(' ')
            .ok_or_else(|| format!("tokens.txt: invalid line {line:?}"))?;
        let idx = idx_str
            .parse::<usize>()
            .map_err(|_| format!("tokens.txt: invalid token id in {line:?}"))?;
        table.insert(idx, piece.to_owned());
        max_id = Some(max_id.map_or(idx, |m| m.max(idx)));
    }
    let Some(max_id) = max_id else {
        return Err("tokens.txt is empty".into());
    };
    Ok((0..=max_id)
        .map(|i| table.remove(&i).unwrap_or_default())
        .collect())
}

#[inline]
fn log_add_exp(a: f64, b: f64) -> f64 {
    if a == b {
        return a + std::f64::consts::LN_2;
    }
    let d = a - b;
    if d > 0.0 {
        a + (-d).exp().ln_1p()
    } else {
        b + d.exp().ln_1p()
    }
}

#[derive(Clone, Debug)]
struct Hypothesis {
    tokens: Vec<i32>,
    log_prob: f64,
    trailing_blanks: usize,
    hotword_state: usize,
    frames: Vec<usize>,
}

/// One live streaming recognition session.
pub(crate) struct StreamSession<'a, B: TransducerBackend> {
    backend: &'a B,
    config: TransducerConfig,
    tokens: &'a [String],
    hotwords: Option<&'a ContextGraph>,
    resampler: Option<Resampler>,
    fbank: OnlineFbank,
    pending_frames: Vec<f32>,
    enc_state: B::State,
    hyps: HashMap<Vec<i32>, Hypothesis>,
    dec_cache: HashMap<Vec<i32>, Vec<f32>>,
    frames_decoded: usize,
    frames_total: usize,
    input_done: bool,
}

impl<'a, B: TransducerBackend> StreamSession<'a, B> {
    pub(crate) fn new(
        backend: &'a B,
        config: TransducerConfig,
        tokens: &'a [String],
        hotwords: Option<&'a ContextGraph>,
    ) -> Self {
        let enc_state = backend.initial_state();
        let mut session = Self {
            backend,
            config,
            tokens,
            hotwords,
            resampler: None,
            fbank: OnlineFbank::new(),
            pending_frames: Vec::new(),
            enc_state,
            hyps: HashMap::new(),
            dec_cache: HashMap::new(),
            frames_decoded: 0,
            frames_total: 0,
            input_done: false,
        };
        session.reset_decoding();
        session
    }

    /// Resets decoding hypotheses for a new segment while preserving encoder state.
    pub(crate) fn reset_decoding(&mut self) {
        let mut ctx = vec![-1_i32; self.config.context_size.saturating_sub(1)];
        ctx.push(BLANK);
        self.hyps.clear();
        self.hyps.insert(
            ctx.clone(),
            Hypothesis {
                tokens: ctx,
                log_prob: 0.0,
                trailing_blanks: 0,
                hotword_state: 0,
                frames: Vec::new(),
            },
        );
        self.frames_decoded = 0;
    }

    pub(crate) fn accept_waveform(&mut self, sample_rate: u32, samples: &[f32]) {
        if samples.is_empty() || self.input_done {
            return;
        }
        let feats = if sample_rate == SAMPLE_RATE {
            self.fbank.feed(samples)
        } else {
            let rs = self
                .resampler
                .get_or_insert_with(|| Resampler::new(sample_rate, SAMPLE_RATE));
            let resampled = rs.feed(samples);
            self.fbank.feed(&resampled)
        };
        self.pending_frames.extend(feats);
    }

    pub(crate) fn input_finished(&mut self) {
        if self.input_done {
            return;
        }
        if let Some(rs) = self.resampler.as_mut() {
            let tail = rs.flush();
            self.pending_frames.extend(self.fbank.feed(&tail));
        }
        self.pending_frames.extend(self.fbank.flush());
        self.input_done = true;
    }

    pub(crate) fn is_ready(&self) -> bool {
        self.pending_frames.len() >= self.config.chunk_frames * NUM_MEL
    }

    pub(crate) fn decode_ready(&mut self) -> Result<(), String> {
        while self.is_ready() {
            self.decode_one_chunk()?;
        }
        Ok(())
    }

    pub(crate) fn decode_one_chunk(&mut self) -> Result<(), String> {
        let need = self.config.chunk_frames * NUM_MEL;
        let shift = self.config.chunk_shift * NUM_MEL;
        let chunk = self.pending_frames[..need].to_vec();
        self.pending_frames
            .drain(..shift.min(self.pending_frames.len()));

        let (num_frames, dim, enc_out) =
            self.backend
                .run_encoder(&mut self.enc_state, &chunk, self.config.chunk_frames)?;
        for t in 0..num_frames {
            let frame = &enc_out[t * dim..(t + 1) * dim];
            match self.config.decoding_method {
                DecodingMethod::GreedySearch => self.greedy_step(frame)?,
                DecodingMethod::ModifiedBeamSearch => self.beam_step(frame)?,
            }
            self.frames_decoded += 1;
            self.frames_total += 1;
        }
        Ok(())
    }

    fn decoder_out(&mut self, tokens: &[i32]) -> Result<Vec<f32>, String> {
        let start = tokens.len().saturating_sub(self.config.context_size);
        let ctx = tokens[start..].to_vec();
        if let Some(cached) = self.dec_cache.get(&ctx) {
            return Ok(cached.clone());
        }
        let vec = self.backend.run_decoder(&ctx)?;
        if self.dec_cache.len() > 20_000 {
            self.dec_cache.clear();
        }
        self.dec_cache.insert(ctx, vec.clone());
        Ok(vec)
    }

    fn greedy_step(&mut self, frame: &[f32]) -> Result<(), String> {
        let hyp = self.hyps.values().next().cloned().expect("beam non-empty");
        let dec = self.decoder_out(&hyp.tokens)?;
        let (_vocab, mut logits) = self.backend.run_joiner(frame, &[dec])?;
        if self.config.blank_penalty != 0.0 && !logits.is_empty() {
            logits[BLANK as usize] -= self.config.blank_penalty;
        }
        let (y_idx, _) = logits
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap_or((0, &0.0));
        let y = y_idx as i32;
        self.hyps.clear();
        if y == BLANK {
            let mut next = hyp;
            next.trailing_blanks += 1;
            self.hyps.insert(next.tokens.clone(), next);
        } else {
            let mut next = hyp;
            next.tokens.push(y);
            next.trailing_blanks = 0;
            next.frames.push(self.frames_total);
            self.hyps.insert(next.tokens.clone(), next);
        }
        Ok(())
    }

    fn beam_step(&mut self, frame: &[f32]) -> Result<(), String> {
        let hyps: Vec<Hypothesis> = self.hyps.values().cloned().collect();
        let mut decs = Vec::with_capacity(hyps.len());
        for h in &hyps {
            decs.push(self.decoder_out(&h.tokens)?);
        }
        let (vocab, mut scores) = self.backend.run_joiner(frame, &decs)?;
        if vocab == 0 {
            return Ok(());
        }
        for (h_idx, hyp) in hyps.iter().enumerate() {
            let row = &mut scores[h_idx * vocab..(h_idx + 1) * vocab];
            if self.config.blank_penalty != 0.0 {
                row[BLANK as usize] -= self.config.blank_penalty;
            }
            let max_v = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let sum_exp: f32 = row.iter().map(|&v| (v - max_v).exp()).sum();
            let log_sum = sum_exp.ln();
            let base = hyp.log_prob as f32;
            for v in row.iter_mut() {
                *v = (*v - max_v) - log_sum + base;
            }
        }
        let n = self.config.max_active_paths.min(scores.len()).max(1);
        let mut ranked: Vec<(usize, f32)> = scores.iter().copied().enumerate().collect();
        if n < ranked.len() {
            ranked.select_nth_unstable_by(n, |a, b| b.1.total_cmp(&a.1));
            ranked.truncate(n);
        }
        ranked.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));

        let mut next: HashMap<Vec<i32>, Hypothesis> = HashMap::with_capacity(n);
        for (flat_idx, raw_lp) in ranked {
            let h_idx = flat_idx / vocab;
            let y = (flat_idx % vocab) as i32;
            let hyp = &hyps[h_idx];
            let mut lp = f64::from(raw_lp);
            let mut state = hyp.hotword_state;
            let (tokens, trailing_blanks, frames) = if y == BLANK {
                (
                    hyp.tokens.clone(),
                    hyp.trailing_blanks + 1,
                    hyp.frames.clone(),
                )
            } else {
                let mut t = hyp.tokens.clone();
                t.push(y);
                let mut f = hyp.frames.clone();
                f.push(self.frames_total);
                if let Some(graph) = self.hotwords {
                    let (bonus, to) = graph.step(state, y);
                    lp += bonus;
                    state = to;
                }
                (t, 0, f)
            };
            if let Some(existing) = next.get_mut(&tokens) {
                let merged_lp = log_add_exp(existing.log_prob, lp);
                if lp > existing.log_prob {
                    existing.frames = frames;
                }
                existing.log_prob = merged_lp;
                existing.trailing_blanks = existing.trailing_blanks.min(trailing_blanks);
            } else {
                next.insert(
                    tokens.clone(),
                    Hypothesis {
                        tokens,
                        log_prob: lp,
                        trailing_blanks,
                        hotword_state: state,
                        frames,
                    },
                );
            }
        }
        self.hyps = next;
        Ok(())
    }

    fn best(&self) -> &Hypothesis {
        self.hyps
            .values()
            .max_by(|a, b| {
                let pa = self.hotwords.map_or(0.0, |g| g.pending(a.hotword_state));
                let pb = self.hotwords.map_or(0.0, |g| g.pending(b.hotword_state));
                (a.log_prob - pa).total_cmp(&(b.log_prob - pb))
            })
            .expect("beam non-empty")
    }

    pub(crate) fn text(&self) -> String {
        let best = self.best();
        let mut out = String::new();
        for &tok in best.tokens.iter().skip(self.config.context_size) {
            if let Some(piece) = self.tokens.get(tok as usize) {
                out.push_str(piece);
            }
        }
        out.replace('▁', " ").trim().to_owned()
    }

    pub(crate) fn words(&self, seg_start: f64, seg_end: f64) -> Vec<TimedWord> {
        let best = self.best();
        let pairs: Vec<(&str, f64)> = best
            .tokens
            .iter()
            .skip(self.config.context_size)
            .zip(&best.frames)
            .filter_map(|(&tok, &frame)| {
                let piece = self.tokens.get(tok as usize)?;
                Some((piece.as_str(), frame as f64 * FRAME_SECONDS))
            })
            .collect();
        build_words(&pairs, seg_start, seg_end)
    }

    pub(crate) fn is_endpoint(&self) -> bool {
        if !self.config.endpointing {
            return false;
        }
        let best = self.best();
        let silence = best.trailing_blanks as f64 * FRAME_SECONDS;
        let has_text = best.tokens.len() > self.config.context_size;
        silence >= self.config.rule1_min_trailing_silence
            || (has_text && silence >= self.config.rule2_min_trailing_silence)
            || self.frames_decoded as f64 * FRAME_SECONDS >= self.config.rule3_min_utterance_length
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        script: Vec<i32>,
    }

    impl TransducerBackend for MockBackend {
        type State = usize;

        fn initial_state(&self) -> Self::State {
            0
        }

        fn run_encoder(
            &self,
            state: &mut Self::State,
            _features: &[f32],
            _chunk_frames: usize,
        ) -> Result<(usize, usize, Vec<f32>), String> {
            let n = self.script.len();
            let mut out = Vec::with_capacity(n);
            for _ in 0..n {
                out.push(*state as f32);
                *state += 1;
            }
            Ok((n, 1, out))
        }

        fn run_decoder(&self, _context: &[i32]) -> Result<Vec<f32>, String> {
            Ok(vec![0.0])
        }

        fn run_joiner(
            &self,
            enc_frame: &[f32],
            dec_vectors: &[Vec<f32>],
        ) -> Result<(usize, Vec<f32>), String> {
            let vocab = 5;
            let idx = enc_frame[0] as usize;
            let target = self.script.get(idx).copied().unwrap_or(BLANK);
            let mut logits = Vec::with_capacity(dec_vectors.len() * vocab);
            for _ in dec_vectors {
                let mut row = vec![-1.0_f32; vocab];
                row[target as usize] = 4.0;
                logits.extend(row);
            }
            Ok((vocab, logits))
        }
    }

    #[test]
    fn loads_tokens_and_decodes_with_endpointing_and_words() {
        let tokens = load_tokens("<blk> 0\n▁សួស្តី 1\nSOOR 2\n។ 3\n<eos> 4\n").unwrap();
        let backend = MockBackend {
            script: vec![1, 2, 3, 0, 0, 0, 0, 0],
        };
        let cfg = TransducerConfig {
            chunk_frames: 1,
            chunk_shift: 1,
            context_size: 2,
            decoding_method: DecodingMethod::ModifiedBeamSearch,
            blank_penalty: 0.0,
            max_active_paths: 4,
            endpointing: true,
            rule1_min_trailing_silence: 2.4,
            rule2_min_trailing_silence: 0.2,
            rule3_min_utterance_length: 20.0,
        };
        let mut session = StreamSession::new(&backend, cfg, &tokens, None);
        session.pending_frames.extend(vec![0.0_f32; NUM_MEL]);
        session.decode_ready().unwrap();
        assert_eq!(session.text(), "សួស្តីSOOR។");
        assert!(session.is_endpoint(), "5 trailing blanks = 0.20s endpoint");
        let words = session.words(0.0, 1.0);
        assert_eq!(
            words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
            vec!["សួស្តី", "SOOR។"]
        );
    }
}
