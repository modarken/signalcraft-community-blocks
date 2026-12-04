use super::*;
use std::f64::consts::PI;

/// One `process` call over `input`, with `room` samples of output: what was
/// consumed and what was written.
fn call(block: &mut Notch, input: &[f32], room: usize) -> (usize, Vec<f32>) {
    // SAFETY: viewing f32s as their bytes, for the length of the call.
    let in_bytes =
        unsafe { core::slice::from_raw_parts(input.as_ptr().cast::<u8>(), input.len() * 4) };
    let mut out = vec![0.0_f32; room];
    // SAFETY: as above, mutably.
    let out_bytes =
        unsafe { core::slice::from_raw_parts_mut(out.as_mut_ptr().cast::<u8>(), room * 4) };
    let mut tags = Vec::new();
    let mut inputs = [Input::new(in_bytes, SampleType::F32, 0, &[])];
    let mut outputs = [Output::new(out_bytes, SampleType::F32, 0, &mut tags)];
    let mut messages = Vec::new();
    let mut io = Io {
        id: BlockId::from_raw(1).unwrap(),
        inputs: &mut inputs,
        outputs: &mut outputs,
        messages: &mut messages,
        rate_changed: false,
    };
    let progress = block.process(&mut io).unwrap();
    assert_eq!(progress, Progress::Continue);
    let consumed = io.inputs[0].consumed();
    let produced = io.outputs[0].produced();
    out.truncate(produced);
    (consumed, out)
}

/// The whole of `input` through the block, in calls of 4096.
fn run(block: &mut Notch, input: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(input.len());
    for chunk in input.chunks(4096) {
        let (consumed, written) = call(block, chunk, chunk.len());
        assert_eq!(consumed, chunk.len());
        out.extend(written);
    }
    out
}

/// `seconds` of a unit sine at `hz`, sampled at `fs`.
fn sine(hz: f64, fs: f64, seconds: f64) -> Vec<f32> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (fs * seconds) as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    (0..n)
        .map(|i| (2.0 * PI * hz * i as f64 / fs).sin() as f32)
        .collect()
}

/// The peak of the last `tail` samples: the steady-state amplitude, once the
/// notch has stopped ringing.
fn settled_peak(out: &[f32], tail: usize) -> f64 {
    out[out.len() - tail..]
        .iter()
        .fold(0.0_f64, |m, y| m.max(f64::from(y.abs())))
}

/// |H| at `hz` of the biquad these coefficients describe, evaluated directly
/// from the transfer function - nothing of how the block chose them.
fn magnitude(c: [f64; 5], fs: f64, hz: f64) -> f64 {
    let [b0, b1, b2, a1, a2] = c;
    let w = 2.0 * PI * hz / fs;
    let (c1, s1) = (w.cos(), -w.sin());
    let (c2, s2) = ((2.0 * w).cos(), -(2.0 * w).sin());
    let num = (b0 + b1 * c1 + b2 * c2, b1 * s1 + b2 * s2);
    let den = (1.0 + a1 * c1 + a2 * c2, a1 * s1 + a2 * s2);
    num.0.hypot(num.1) / den.0.hypot(den.1)
}

/// Where |H| crosses 1/sqrt(2) between `lo` and `hi`, by bisection; |H| is
/// monotonic on each side of the notch.
fn crossing(c: [f64; 5], fs: f64, mut lo: f64, mut hi: f64) -> f64 {
    let target = std::f64::consts::FRAC_1_SQRT_2;
    let below_at_lo = magnitude(c, fs, lo) < target;
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if (magnitude(c, fs, mid) < target) == below_at_lo {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn notch(fs: f64, f0: f64, w: f64) -> Notch {
    Notch::create(&[
        (Arc::from("sample_rate"), ParamValue::F64(fs)),
        (Arc::from("frequency"), ParamValue::F64(f0)),
        (Arc::from("width"), ParamValue::F64(w)),
    ])
    .unwrap()
}

fn change(name: &str, value: f64) -> ParamChange {
    ParamChange {
        name: Arc::from(name),
        value: ParamValue::F64(value),
        accepted: false,
    }
}

#[test]
fn the_notch_frequency_is_removed() {
    let mut notch = Notch::new(); // 50 Hz, 4 Hz wide, 48 kHz
    let at_f0 = magnitude(notch.coefficients(), 48_000.0, 50.0);
    assert!(at_f0 < 1e-7, "|H(50 Hz)| = {at_f0}");
    let out = run(&mut notch, &sine(50.0, 48_000.0, 4.0));
    // A 4 Hz notch rings for about 1 / (pi * 4) s; four seconds is ~50 time
    // constants.
    assert!(
        settled_peak(&out, 4800) < 1e-4,
        "50 Hz left at {}",
        settled_peak(&out, 4800)
    );
}

#[test]
fn a_frequency_well_away_passes_at_the_filters_level() {
    let mut notch = Notch::new();
    let out = run(&mut notch, &sine(1000.0, 48_000.0, 1.0));
    let expected = magnitude(notch.coefficients(), 48_000.0, 1000.0);
    let measured = settled_peak(&out, 4800);
    assert!(
        expected > 0.99999,
        "1 kHz is twenty times the notch: {expected}"
    );
    assert!(
        (measured - expected).abs() < 1e-4,
        "1 kHz passed at {measured}, the filter says {expected}"
    );
}

#[test]
fn width_is_the_distance_between_the_minus_3_db_points() {
    // Until 2.0.0, as in the C++, these were narrower by a factor of ln 2:
    // the 60 Hz, 10 Hz case was 6.93 Hz wide.
    for (fs, f0, w) in [
        (48_000.0, 60.0, 10.0),
        (48_000.0, 50.0, 4.0),
        (48_000.0, 1_000.0, 500.0),
        (250_000.0, 19_000.0, 200.0),
        (48_000.0, 20_000.0, 2_000.0),
    ] {
        let c = notch(fs, f0, w).coefficients();
        let lower = crossing(c, fs, 1e-6, f0);
        let upper = crossing(c, fs, f0, fs / 2.0 - 1e-6);
        assert!(
            ((upper - lower) - w).abs() < 1e-6,
            "{f0} Hz, width {w}, at {fs}: -3 dB at {lower} and {upper}, {} apart",
            upper - lower
        );
    }
}

#[test]
fn a_sine_at_either_edge_comes_out_3_db_down() {
    let fs = 48_000.0;
    let mut n = notch(fs, 60.0, 10.0);
    let c = n.coefficients();
    for hz in [
        crossing(c, fs, 1e-6, 60.0),
        crossing(c, fs, 60.0, fs / 2.0 - 1e-6),
    ] {
        let measured = settled_peak(&run(&mut n, &sine(hz, fs, 3.0)), 4800);
        assert!(
            (measured - std::f64::consts::FRAC_1_SQRT_2).abs() < 2e-3,
            "{hz} Hz came out at {measured}"
        );
    }
}

#[test]
fn a_frequency_at_or_above_half_the_rate_is_refused_by_name() {
    // Until 2.0.0 a notch at exactly half the rate was designed, as a filter
    // of NaN, and every sample after it was NaN.
    for f0 in [24_000.0, 30_000.0] {
        let refused = Notch::create(&[(Arc::from("frequency"), ParamValue::F64(f0))]);
        assert_eq!(
            refused.err(),
            Some(format!(
                "Notch: frequency {f0} Hz must be above zero and below half the sample rate (24000 Hz)"
            ))
        );
    }
    let wide = Notch::create(&[(Arc::from("width"), ParamValue::F64(24_000.0))]);
    assert_eq!(
        wide.err().as_deref(),
        Some("Notch: width 24000 Hz must be above zero and below half the sample rate (24000 Hz)")
    );
    let zero = Notch::create(&[(Arc::from("width"), ParamValue::F64(0.0))]);
    assert!(zero.is_err());
}

#[test]
fn a_running_change_past_half_the_rate_is_not_taken_and_changes_nothing() {
    let mut n = Notch::new();
    let before = n.coefficients();
    let mut step = [change("frequency", 24_000.0), change("width", 6.0)];
    n.apply(&mut step);
    assert!(
        !step[0].accepted && !step[1].accepted,
        "half a step is not taken"
    );
    assert_eq!(n.coefficients(), before);
    assert_eq!(n.get_param("frequency"), ParamValue::F64(50.0));
    assert!(n.coefficients().iter().all(|c| c.is_finite()));
}

#[test]
fn a_step_is_judged_whole_so_rate_and_frequency_can_move_together() {
    // 30 kHz is above half of 48 kHz but below half of 96 kHz: the step is
    // checked as a whole, whatever order its changes come in.
    let mut n = Notch::new();
    let mut step = [
        change("frequency", 30_000.0),
        change("sample_rate", 96_000.0),
    ];
    n.apply(&mut step);
    assert!(step[0].accepted && step[1].accepted);
    assert_eq!(
        n.coefficients(),
        notch(96_000.0, 30_000.0, 4.0).coefficients()
    );
}

#[test]
fn the_settings_are_read_back_as_given() {
    let notch = Notch::create(&[
        (Arc::from("sample_rate"), ParamValue::F64(250_000.0)),
        (Arc::from("frequency"), ParamValue::F64(19_000.0)),
        (Arc::from("width"), ParamValue::I32(200)),
    ])
    .unwrap();
    assert_eq!(notch.get_param("sample_rate"), ParamValue::F64(250_000.0));
    assert_eq!(notch.get_param("frequency"), ParamValue::F64(19_000.0));
    assert_eq!(notch.get_param("width"), ParamValue::F64(200.0));
    assert_eq!(notch.get_param("nonsense"), ParamValue::Empty);
}

#[test]
fn a_running_change_takes_every_setting_of_its_step_and_redesigns_once() {
    let mut n = Notch::new();
    let before = n.coefficients();
    let mut step = [
        change("frequency", 60.0),
        change("width", 2.0),
        change("unknown", 1.0),
    ];
    n.apply(&mut step);
    assert!(step[0].accepted && step[1].accepted);
    assert!(!step[2].accepted, "a setting it does not have is not taken");
    assert_ne!(n.coefficients(), before);
    assert_eq!(n.coefficients(), notch(48_000.0, 60.0, 2.0).coefficients());
}

#[test]
fn a_setting_that_is_not_a_number_is_refused_by_name() {
    let refused = Notch::create(&[(Arc::from("frequency"), ParamValue::Text(Arc::from("hum")))]);
    assert_eq!(
        refused.err().as_deref(),
        Some("Notch: frequency must be a number")
    );
}

#[test]
fn input_the_output_has_no_room_for_is_left_for_the_next_call() {
    let mut notch = Notch::new();
    let input = [1.0_f32, 0.5, 0.25, 0.125, 0.0, 0.0];
    let (consumed, out) = call(&mut notch, &input, 4);
    assert_eq!(consumed, 4);
    assert_eq!(out.len(), 4);
}

#[test]
fn the_type_describes_itself() {
    let info = Notch::info();
    assert_eq!(info.category, "Filters");
    let notch = Notch::new();
    let ids: Vec<&str> = notch.parameters().iter().map(|p| &*p.id).collect();
    assert_eq!(ids, ["sample_rate", "frequency", "width"]);
    assert!(notch.parameters().iter().all(|p| p.runtime));
    let shape = notch.shape();
    assert_eq!(shape.inputs.len(), 1);
    assert_eq!(shape.outputs.len(), 1);
    assert!(shape.fixed_rate);
}
