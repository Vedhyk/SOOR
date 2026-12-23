//! Pure-Rust building blocks for SOOR's streaming Khmer/bilingual transducer
//! pipeline: bounded-memory log-mel DSP, streaming windowed-sinc resampling,
//! zero-copy ONNX metadata inspection, Aho-Corasick hotword biasing (with
//! no-space Khmer variants), and 40 ms word-level timestamp alignment backed by
//! SOOR's offline CRF Khmer word splitter.

#![allow(dead_code)]

pub(crate) mod dsp;
pub(crate) mod hotwords;
pub(crate) mod onnx_meta;
#[cfg(feature = "onnx-benchmark")]
pub(crate) mod ort_backend;
pub(crate) mod transducer;
pub(crate) mod words;
