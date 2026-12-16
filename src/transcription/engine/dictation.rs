#[cfg(not(target_os = "macos"))]
use super::*;
#[cfg(not(target_os = "macos"))]
impl TranscriptionEngine {
    /// Finishes a capture with its complete 16 kHz clip. Without a stream,
    /// or when the stream is unusable, the clip is transcribed offline (using
    /// any pre-encoded pause chunks for long captures).
    #[cfg(not(target_os = "macos"))]
    pub fn finish(
        &self,
        stream: Option<LiveStream>,
        pause_chunks: Option<PauseChunks>,
        clip: Vec<f32>,
    ) -> Result<PendingTranscript> {
        self.finish_in(stream, pause_chunks, clip, None)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn finish_in(
        &self,
        stream: Option<LiveStream>,
        pause_chunks: Option<PauseChunks>,
        clip: Vec<f32>,
        hint: Option<&'static str>,
    ) -> Result<PendingTranscript> {
        let cloud = crate::cloud::requested(hint);
        let reroute = hint == Some("en") || cloud;
        self.finish_with_chunks(
            stream.filter(|_| !reroute),
            pause_chunks.filter(|_| !reroute),
            clip,
            Box::new(move |model, clip| {
                if cloud && let Some(result) = crate::cloud::transcribe(&clip) {
                    return Ok(result);
                }
                // Labs › Skip long pauses, asked as the run starts, then
                // padding that follows the cut rather than being trimmed by
                // a trailing pause (#1629).
                let clip =
                    padded_whole_clip(clip, crate::labs::skip_pauses(), Some(model.model_id()));
                model
                    .transcribe_dictation(&clip, hint)
                    .map_err(|error| format!("{error:#}"))
            }),
        )
    }
}
