//! The visualizer stream the server announced, and which frames it admits.
//!
//! The server announces the stream with `stream/start` and may announce it again in place to change
//! its types; frames delivered before stay valid. Everything here is pure: the session decides when
//! a frame is on time.

use syncspin_core::messages::{
    StreamStartVisualizer, VisualizerData, VisualizerFrame, VisualizerSpectrum,
};

/// What the server streams to this client right now.
///
/// Reported by [`Event::VisualizerStart`](crate::Event::VisualizerStart) when a stream begins and
/// whenever the server changes it in place, which is how a host learns that beats stopped (a track
/// without analysis) or began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualizerStream {
    /// Whether beat frames are streamed.
    pub beat: bool,
    /// Whether a beat frame tells a bar start apart: `downbeat` is always `false` otherwise.
    pub downbeats: bool,
    /// Whether loudness frames are streamed.
    pub loudness: bool,
    /// Whether f_peak frames are streamed.
    pub f_peak: bool,
    /// Whether peak frames are streamed.
    pub peak: bool,
    /// The layout of the streamed spectrum, if one is.
    pub spectrum: Option<VisualizerSpectrum>,
    /// Most loudness, f_peak and spectrum frames per second the server sends, per type.
    pub rate_max: u32,
}

impl VisualizerStream {
    /// Reads the server's announcement; a type this revision does not know is not streamed.
    ///
    /// A `spectrum` type without its layout cannot be checked, so it is not streamed either.
    pub(crate) fn from_start(start: &StreamStartVisualizer) -> Self {
        let has = |name: &str| start.types.iter().any(|streamed| streamed == name);
        let beat = has("beat");
        Self {
            beat,
            downbeats: beat && start.tracks_downbeats == Some(true),
            loudness: has("loudness"),
            f_peak: has("f_peak"),
            peak: has("peak"),
            spectrum: start.spectrum.filter(|_| has("spectrum")),
            rate_max: start.rate_max,
        }
    }

    /// The frame as this stream carries it, or `None` for a frame the stream does not carry: a type
    /// it does not announce, or a spectrum whose length is not its bin count.
    pub(crate) fn admit(&self, frame: VisualizerFrame) -> Option<VisualizerFrame> {
        let data = match frame.data {
            VisualizerData::Beat { downbeat } if self.beat => VisualizerData::Beat {
                downbeat: downbeat && self.downbeats,
            },
            data @ VisualizerData::Loudness(_) if self.loudness => data,
            data @ VisualizerData::FPeak { .. } if self.f_peak => data,
            data @ VisualizerData::Peak(_) if self.peak => data,
            VisualizerData::Spectrum(bins)
                if self
                    .spectrum
                    .is_some_and(|layout| bins.len() == layout.n_disp_bins as usize) =>
            {
                VisualizerData::Spectrum(bins)
            }
            _ => return None,
        };
        Some(VisualizerFrame { data, ..frame })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syncspin_core::messages::SpectrumScale;

    fn start(types: &[&str], downbeats: Option<bool>, bins: Option<u32>) -> StreamStartVisualizer {
        StreamStartVisualizer {
            types: types.iter().map(|t| (*t).to_owned()).collect(),
            rate_max: 30,
            tracks_downbeats: downbeats,
            spectrum: bins.map(|n_disp_bins| VisualizerSpectrum {
                n_disp_bins,
                scale: SpectrumScale::Lin,
                f_min: 20,
                f_max: 2000,
            }),
        }
    }

    fn frame(data: VisualizerData) -> VisualizerFrame {
        VisualizerFrame {
            timestamp_us: 7,
            data,
        }
    }

    #[test]
    fn an_announcement_names_what_is_streamed() {
        let stream =
            VisualizerStream::from_start(&start(&["beat", "peak", "unknown"], Some(true), None));
        assert!(stream.beat && stream.downbeats && stream.peak);
        assert!(!stream.loudness && !stream.f_peak && stream.spectrum.is_none());
        assert_eq!(stream.rate_max, 30);
        let stream = VisualizerStream::from_start(&start(&["beat"], None, None));
        assert!(stream.beat && !stream.downbeats);
    }

    #[test]
    fn a_spectrum_needs_its_type_and_its_layout() {
        assert!(
            VisualizerStream::from_start(&start(&["loudness"], None, Some(4)))
                .spectrum
                .is_none()
        );
        assert!(
            VisualizerStream::from_start(&start(&["spectrum"], None, None))
                .spectrum
                .is_none()
        );
        assert_eq!(
            VisualizerStream::from_start(&start(&["spectrum"], None, Some(4)))
                .spectrum
                .map(|layout| layout.n_disp_bins),
            Some(4)
        );
    }

    #[test]
    fn only_announced_frames_of_the_right_shape_are_admitted() {
        let stream = VisualizerStream::from_start(&start(&["loudness", "spectrum"], None, Some(2)));
        assert!(stream.admit(frame(VisualizerData::Loudness(5))).is_some());
        assert!(stream.admit(frame(VisualizerData::Peak(5))).is_none());
        assert!(
            stream
                .admit(frame(VisualizerData::Beat { downbeat: false }))
                .is_none()
        );
        assert!(
            stream
                .admit(frame(VisualizerData::Spectrum(vec![1, 2])))
                .is_some()
        );
        assert!(
            stream
                .admit(frame(VisualizerData::Spectrum(vec![1])))
                .is_none()
        );
    }

    #[test]
    fn a_downbeat_survives_only_a_stream_that_tracks_them() {
        let plain = VisualizerStream::from_start(&start(&["beat"], Some(false), None));
        let tracked = VisualizerStream::from_start(&start(&["beat"], Some(true), None));
        let beat = || frame(VisualizerData::Beat { downbeat: true });
        assert_eq!(
            plain.admit(beat()).map(|f| f.data),
            Some(VisualizerData::Beat { downbeat: false })
        );
        assert_eq!(
            tracked.admit(beat()).map(|f| f.data),
            Some(VisualizerData::Beat { downbeat: true })
        );
    }
}
