//! Notch: removes one frequency and leaves the rest.
//!
//! Ported from the C++ block this library shipped until 1.1.4
//! (`cpp/include/community/notch.hpp` at tag v1.1.4, `community::NotchBlock`):
//! a two-pole RBJ notch in double precision, its coefficients recomputed
//! whenever a setting moves. The C++ base class and parameter store became
//! `impl Block`, and the hand-written catalog row became what the block says
//! about itself through the plug-in table.
//!
//! Two defects of the C++ were corrected in 2.0.0: `width` is now exactly the
//! -3 dB width (it was narrower by a factor of ln 2), and a frequency or width
//! at or above half the sample rate is refused by name (a notch at exactly
//! half the rate was a filter of NaN). Before those corrections the port gave
//! the C++ block's samples bit for bit (commit 4cf41b9).

use crate::notch::settings::{FREQUENCY, SAMPLE_RATE, WIDTH, specs};
use signalcraft::block::*;
use std::sync::Arc;

/// Removes one frequency and leaves the rest.
///
/// The usual reason is a tone you did not ask for - mains hum at 50 or 60 Hz,
/// a pilot leaking into audio, a birdie from a mixer. `width` is the notch's
/// -3 dB width in Hz: narrower takes less of the signal with it and rings
/// longer.
pub struct Notch {
    sample_rate: f64,
    frequency: f64,
    width: f64,
    specs: Vec<ParamSpec>,

    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Notch {
    /// A notch with the defaults the C++ block had: 50 Hz, 4 Hz wide, at 48 kHz.
    #[must_use]
    pub fn new() -> Self {
        let mut n = Self {
            sample_rate: 48_000.0,
            frequency: 50.0,
            width: 4.0,
            specs: specs(),
            // Unity until designed, as the C++ initialised them.
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        };
        n.design();
        n
    }

    /// The filter's coefficients, `[b0, b1, b2, a1, a2]` with `a0` divided
    /// out.
    #[must_use]
    pub fn coefficients(&self) -> [f64; 5] {
        [self.b0, self.b1, self.b2, self.a1, self.a2]
    }

    /// The three settings as they would be with `id` set to `value`, or
    /// `None` for a setting it does not have or a value that is not a number.
    fn with(
        &self,
        (fs, f0, w): (f64, f64, f64),
        id: &str,
        value: &ParamValue,
    ) -> Option<(f64, f64, f64)> {
        let v = as_f64(value)?;
        match id {
            SAMPLE_RATE => Some((v, f0, w)),
            FREQUENCY => Some((fs, v, w)),
            WIDTH => Some((fs, f0, v)),
            _ => None,
        }
    }

    fn settings(&self) -> (f64, f64, f64) {
        (self.sample_rate, self.frequency, self.width)
    }

    /// Takes three settings that [`check`] accepted, and designs for them.
    fn take(&mut self, (fs, f0, w): (f64, f64, f64)) {
        self.sample_rate = fs;
        self.frequency = f0;
        self.width = w;
        self.design();
    }

    /// The notch, for settings [`check`] accepted.
    ///
    /// The RBJ cookbook's notch - zeros on the unit circle at `frequency`,
    /// poles just inside them - with its `alpha` from the width in Hz:
    /// `alpha = tan(pi * width / sample_rate)`. That makes `width` exactly the
    /// distance between the two -3 dB points. This filter is half of one plus
    /// an all-pass whose second coefficient is `a2 = (1 - alpha) / (1 +
    /// alpha)`, and its -3 dB width `W` (radians) satisfies `a2 = (1 -
    /// tan(W/2)) / (1 + tan(W/2))` (Regalia and Mitra, 1987).
    ///
    /// Until 2.0.0 (and in the C++ before it) `alpha` came from the cookbook's
    /// width in octaves, taken as `width / frequency`. An octave width is
    /// `log2((f0 + w/2) / (f0 - w/2))`, about `w / (f0 ln 2)`, so every notch
    /// was narrower than asked by a factor of ln 2: a 10 Hz notch was 6.9 Hz
    /// at -3 dB.
    fn design(&mut self) {
        let w0 = 2.0 * std::f64::consts::PI * self.frequency / self.sample_rate;
        let alpha = (std::f64::consts::PI * self.width / self.sample_rate).tan();
        let a0 = 1.0 + alpha;

        self.b0 = 1.0 / a0;
        self.b1 = -2.0 * w0.cos() / a0;
        self.b2 = 1.0 / a0;
        self.a1 = -2.0 * w0.cos() / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
}

/// Whether a notch can be designed for these settings, and if not, why, in
/// words naming the setting. A frequency or width at or above half the
/// sample rate is past what the samples can carry: until 2.0.0 a notch at
/// exactly half the rate was designed anyway, as a filter of NaN.
fn check((fs, f0, w): (f64, f64, f64)) -> Result<(), String> {
    let nyquist = fs / 2.0;
    if !above_zero_and_below(fs, f64::INFINITY) {
        return Err(format!("Notch: sample_rate must be above zero, not {fs}"));
    }
    if !above_zero_and_below(f0, nyquist) {
        return Err(format!(
            "Notch: frequency {f0} Hz must be above zero and below half the sample rate ({nyquist} Hz)"
        ));
    }
    if !above_zero_and_below(w, nyquist) {
        return Err(format!(
            "Notch: width {w} Hz must be above zero and below half the sample rate ({nyquist} Hz)"
        ));
    }
    Ok(())
}

/// `0 < v < hi`, and false for NaN.
fn above_zero_and_below(v: f64, hi: f64) -> bool {
    v > 0.0 && v < hi
}
impl Default for Notch {
    fn default() -> Self {
        Self::new()
    }
}

impl Block for Notch {
    fn name(&self) -> &str {
        "Notch"
    }

    fn shape(&self) -> BlockShape {
        let mut s = BlockShape::transform(
            vec![Port::new("in", SampleType::F32)],
            vec![Port::new("out", SampleType::F32)],
        );
        s.tags = TagPolicy::OneToOne;
        // Five multiply-adds a sample.
        s.macs_per_sample = 5.0;
        s
    }

    fn process(&mut self, io: &mut Io<'_, '_>) -> Result<Progress, BlockError> {
        let n = io.inputs[0].len().min(io.outputs[0].room());
        let input = io.inputs[0].samples::<f32>();
        let out = io.outputs[0].samples::<f32>();

        for (y_out, x_in) in out[..n].iter_mut().zip(&input[..n]) {
            let x = f64::from(*x_in);
            let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
                - self.a1 * self.y1
                - self.a2 * self.y2;
            self.x2 = self.x1;
            self.x1 = x;
            self.y2 = self.y1;
            self.y1 = y;
            #[allow(clippy::cast_possible_truncation)]
            {
                *y_out = y as f32;
            }
        }

        io.inputs[0].consume(n);
        io.outputs[0].produce(n);
        Ok(Progress::Continue)
    }

    fn parameters(&self) -> &[ParamSpec] {
        &self.specs
    }

    fn get_param(&self, id: &str) -> ParamValue {
        match id {
            SAMPLE_RATE => ParamValue::F64(self.sample_rate),
            FREQUENCY => ParamValue::F64(self.frequency),
            WIDTH => ParamValue::F64(self.width),
            _ => ParamValue::Empty,
        }
    }

    /// Every change of one step at once, then one redesign, so the
    /// coefficients never describe half a step. A step that would leave a
    /// notch it cannot design - a frequency moved past half the sample rate,
    /// say - is not taken at all, and the filter stays as it was.
    fn apply(&mut self, step: &mut [ParamChange]) {
        let mut next = self.settings();
        let mut mine = Vec::new();
        for (i, c) in step.iter().enumerate() {
            if let Some(s) = self.with(next, &c.name, &c.value) {
                next = s;
                mine.push(i);
            }
        }
        if mine.is_empty() || check(next).is_err() {
            return;
        }
        self.take(next);
        for i in mine {
            step[i].accepted = true;
        }
    }
}

impl Exported for Notch {
    fn create(settings: &[(Arc<str>, ParamValue)]) -> Result<Self, String> {
        let mut n = Self::new();
        let mut s = n.settings();
        for (name, value) in settings {
            s = n
                .with(s, name, value)
                .ok_or_else(|| format!("Notch: {name} must be a number"))?;
        }
        check(s)?;
        n.take(s);
        Ok(n)
    }

    fn info() -> TypeInfo {
        TypeInfo {
            category: "Filters",
            label: "Notch",
            doc: "Removes one frequency and leaves the rest - mains hum, a leaking pilot, a birdie from a mixer. A two-pole RBJ notch: frequency is its centre and width the distance between its -3 dB points, both in Hz and both below half of sample_rate.",
            needs: "",
        }
    }
}

/// The number a value holds, whichever numeric type it arrived as.
fn as_f64(value: &ParamValue) -> Option<f64> {
    match value {
        ParamValue::F64(v) => Some(*v),
        ParamValue::F32(v) => Some(f64::from(*v)),
        ParamValue::I32(v) => Some(f64::from(*v)),
        _ => None,
    }
}

mod settings {
    use signalcraft::block::{ParamSpec, ParamType};
    use std::sync::Arc;

    pub(super) const SAMPLE_RATE: &str = "sample_rate";
    pub(super) const FREQUENCY: &str = "frequency";
    pub(super) const WIDTH: &str = "width";

    /// The three settings, as the C++ block declared them - except that
    /// `frequency` and `width` no longer carry a ceiling. The C++ capped them
    /// at 1 MHz and 10 kHz, a limit that is only true at some sample rates;
    /// SignalCraft now enforces a declared range on every set, so a fixed
    /// ceiling would silently move a notch at a higher rate
    /// (docs/BLOCK_DEVELOPMENT.md, "A declared range must hold at every
    /// rate"). The floors are true everywhere and stay.
    pub(super) fn specs() -> Vec<ParamSpec> {
        let number = |id: &str, label: &str, doc: &str, min: f64, max: Option<f64>| ParamSpec {
            id: Arc::from(id),
            label: Arc::from(label),
            doc: Arc::from(doc),
            ty: ParamType::Double as u8,
            runtime: true,
            reading: false,
            min: Some(min),
            max,
        };
        vec![
            number(
                SAMPLE_RATE,
                "Sample rate",
                "Samples per second the filter is designed for",
                1.0,
                Some(100_000_000.0),
            ),
            number(
                FREQUENCY,
                "Frequency",
                "The frequency to remove, in Hz",
                1.0,
                None,
            ),
            number(
                WIDTH,
                "Width",
                "How wide the notch is, in Hz (-3 dB). Narrower takes less of the signal with it and rings longer",
                0.1,
                None,
            ),
        ]
    }
}

#[cfg(test)]
mod tests;
