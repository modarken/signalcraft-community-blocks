//! Notch: removes one frequency and leaves the rest.
//!
//! Ported from the C++ block this library shipped until 1.1.4
//! (`cpp/include/community/notch.hpp`, `community::NotchBlock`). The filter
//! is the same, line for line: a standard two-pole RBJ notch in double
//! precision, its coefficients recomputed whenever a setting moves. What
//! changed is everything around it - the C++ base class and parameter store
//! became `impl Block`, and the hand-written catalog row became what the
//! block says about itself through the plug-in table.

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
    /// A notch with the C++ block's defaults: 50 Hz, 4 Hz wide, at 48 kHz.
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

    /// Takes a setting by name. Unknown names and values that are not
    /// numbers are not taken.
    fn take(&mut self, id: &str, value: &ParamValue) -> bool {
        let Some(v) = as_f64(value) else {
            return false;
        };
        match id {
            SAMPLE_RATE => self.sample_rate = v,
            FREQUENCY => self.frequency = v,
            WIDTH => self.width = v,
            _ => return false,
        }
        true
    }

    /// The standard RBJ notch. A combination it cannot design - a value of
    /// zero or below, or a notch exactly at DC or Nyquist - keeps the
    /// coefficients it had, as the C++ did.
    fn design(&mut self) {
        let fs = self.sample_rate;
        let f0 = self.frequency;
        let bw = self.width;
        if fs <= 0.0 || f0 <= 0.0 || bw <= 0.0 {
            return;
        }

        let w0 = 2.0 * std::f64::consts::PI * f0 / fs;
        let sin_w0 = w0.sin();
        if sin_w0 == 0.0 {
            return;
        }
        let alpha = sin_w0 * (2.0_f64.ln() / 2.0 * (bw / f0) * (w0 / sin_w0)).sinh();
        let a0 = 1.0 + alpha;

        self.b0 = 1.0 / a0;
        self.b1 = -2.0 * w0.cos() / a0;
        self.b2 = 1.0 / a0;
        self.a1 = -2.0 * w0.cos() / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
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
    /// coefficients never describe half a step.
    fn apply(&mut self, step: &mut [ParamChange]) {
        let mut any = false;
        for c in step.iter_mut() {
            if self.take(&c.name, &c.value) {
                c.accepted = true;
                any = true;
            }
        }
        if any {
            self.design();
        }
    }
}

impl Exported for Notch {
    fn create(settings: &[(Arc<str>, ParamValue)]) -> Result<Self, String> {
        let mut n = Self::new();
        for (name, value) in settings {
            if !n.take(name, value) {
                return Err(format!("Notch: {name} must be a number"));
            }
        }
        n.design();
        Ok(n)
    }

    fn info() -> TypeInfo {
        TypeInfo {
            category: "Filters",
            label: "Notch",
            doc: "Removes one frequency and leaves the rest - mains hum, a leaking pilot, a birdie from a mixer. A two-pole RBJ notch: frequency is its centre, width its -3 dB width, both in Hz, at sample_rate.",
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
