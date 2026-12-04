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

/// |H| at `hz` of the RBJ cookbook notch (Robert Bristow-Johnson, "Cookbook
/// formulae for audio EQ biquad filter coefficients"), worked out here from
/// the cookbook and not from the block, so the two are compared rather than
/// one copied into the other. The cookbook states the notch's width in
/// octaves; the block takes Hz and converts it as `bw / f0`, so that is the
/// width given here.
fn rbj_magnitude(fs: f64, f0: f64, bw_hz: f64, hz: f64) -> f64 {
    let w0 = 2.0 * PI * f0 / fs;
    let octaves = bw_hz / f0;
    let alpha = w0.sin() * ((2.0_f64.ln() / 2.0) * octaves * w0 / w0.sin()).sinh();
    // H(z) = (1 - 2cos(w0) z^-1 + z^-2) / ((1 + alpha) - 2cos(w0) z^-1 + (1 - alpha) z^-2)
    let w = 2.0 * PI * hz / fs;
    let (c1, s1) = (w.cos(), -w.sin());
    let (c2, s2) = ((2.0 * w).cos(), -(2.0 * w).sin());
    let k = -2.0 * w0.cos();
    let num = (1.0 + k * c1 + c2, k * s1 + s2);
    let den = (
        1.0 + alpha + k * c1 + (1.0 - alpha) * c2,
        k * s1 + (1.0 - alpha) * s2,
    );
    num.0.hypot(num.1) / den.0.hypot(den.1)
}

/// The input the C++ reference was made from: 512 samples of a 32-bit LCG,
/// each exactly representable, so C++ and Rust start from the same bits.
fn cpp_input() -> Vec<f32> {
    let mut s: u32 = 12_345;
    (0..512)
        .map(|_| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
            let v = ((s >> 8) as i32 - (1 << 23)) as f32 / (1 << 23) as f32;
            v
        })
        .collect()
}

#[test]
fn the_same_samples_as_the_c_plus_plus_block_bit_for_bit() {
    // C++: community::NotchBlock, 1.1.4 (cpp/include/community/notch.hpp),
    // run unchanged over the same input in the same two calls.
    const CPP: [u32; 512] = include!("cpp_1_1_4.rs.in");
    let mut notch = Notch::create(&[
        (Arc::from("sample_rate"), ParamValue::F64(48_000.0)),
        (Arc::from("frequency"), ParamValue::F64(1_000.0)),
        (Arc::from("width"), ParamValue::F64(50.0)),
    ])
    .unwrap();
    let x = cpp_input();
    let (c1, mut y) = call(&mut notch, &x[..300], 300);
    let (c2, y2) = call(&mut notch, &x[300..], 212);
    assert_eq!((c1, c2), (300, 212));
    y.extend(y2);
    let differing = y.iter().zip(CPP).filter(|(r, c)| r.to_bits() != *c).count();
    assert_eq!(
        differing, 0,
        "{differing} of 512 samples differ from the C++"
    );
}

#[test]
fn the_notch_frequency_is_removed() {
    let mut notch = Notch::new(); // 50 Hz, 4 Hz wide, 48 kHz
    let out = run(&mut notch, &sine(50.0, 48_000.0, 4.0));
    // A 4 Hz notch rings for about 1 / (pi * 4) s; four seconds is ~50 time
    // constants. The cookbook's |H(f0)| is exactly zero.
    assert!(
        settled_peak(&out, 4800) < 1e-4,
        "50 Hz left at {}",
        settled_peak(&out, 4800)
    );
}

#[test]
fn a_frequency_well_away_passes_at_the_cookbooks_level() {
    let mut notch = Notch::new();
    let out = run(&mut notch, &sine(1000.0, 48_000.0, 1.0));
    let expected = rbj_magnitude(48_000.0, 50.0, 4.0, 1000.0);
    let measured = settled_peak(&out, 4800);
    // 0.999995 by the cookbook: 1 kHz is twenty times the notch frequency.
    assert!(
        (expected - 0.999_995).abs() < 1e-5,
        "cookbook says {expected}"
    );
    assert!(
        (measured - expected).abs() < 1e-4,
        "1 kHz passed at {measured}, the cookbook says {expected}"
    );
}

#[test]
fn the_edges_of_the_notch_are_where_the_c_plus_plus_put_them() {
    // Mains hum at 60 Hz, `width` 10. The block turns Hz into the cookbook's
    // octaves as width / frequency, as the C++ did - and that is short by a
    // factor of ln 2: an octave width B is log2((f0 + w/2) / (f0 - w/2)),
    // about w / (f0 ln 2). So the -3 dB points sit at 60 +/- 10 ln2 / 2, near
    // 56.5 and 63.5 Hz, and 55 and 65 Hz are still at -1.6 dB. Kept as the
    // C++ had it, so a design moved from 1.1.4 filters the same; this test
    // holds the behaviour so that correcting it is a decision, not an
    // accident.
    let mut notch = Notch::create(&[
        (Arc::from("frequency"), ParamValue::F64(60.0)),
        (Arc::from("width"), ParamValue::F64(10.0)),
    ])
    .unwrap();
    let half = 10.0 * 2.0_f64.ln() / 2.0;
    for hz in [60.0 - half, 60.0 + half] {
        let measured = settled_peak(&run(&mut notch, &sine(hz, 48_000.0, 3.0)), 4800);
        let expected = rbj_magnitude(48_000.0, 60.0, 10.0, hz);
        assert!(
            (measured - expected).abs() < 2e-3,
            "{hz} Hz: measured {measured}, the cookbook says {expected}"
        );
        assert!(
            // w / (f0 ln 2) is the first term of the octave width, so the
            // -3 dB point is only near here: 0.7175 at the lower edge.
            (expected - std::f64::consts::FRAC_1_SQRT_2).abs() < 0.015,
            "{hz} Hz is not a -3 dB point: {expected}"
        );
    }
    let at_55 = rbj_magnitude(48_000.0, 60.0, 10.0, 55.0);
    assert!((at_55 - 0.8333).abs() < 1e-3, "55 Hz at {at_55}");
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
    let mut notch = Notch::new();
    let before = notch.coefficients();
    let mut step = [
        ParamChange {
            name: Arc::from("frequency"),
            value: ParamValue::F64(60.0),
            accepted: false,
        },
        ParamChange {
            name: Arc::from("width"),
            value: ParamValue::F64(2.0),
            accepted: false,
        },
        ParamChange {
            name: Arc::from("unknown"),
            value: ParamValue::F64(1.0),
            accepted: false,
        },
    ];
    notch.apply(&mut step);
    assert!(step[0].accepted && step[1].accepted);
    assert!(!step[2].accepted, "a setting it does not have is not taken");
    let designed = Notch::create(&[
        (Arc::from("frequency"), ParamValue::F64(60.0)),
        (Arc::from("width"), ParamValue::F64(2.0)),
    ])
    .unwrap();
    assert_ne!(notch.coefficients(), before);
    assert_eq!(notch.coefficients(), designed.coefficients());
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
fn a_notch_it_cannot_design_keeps_the_filter_it_had() {
    // A zero width (below its declared floor, so only a direct call gets
    // here) is refused by the designer and the old filter stays, as in C++.
    let mut notch = Notch::new();
    let kept = notch.coefficients();
    let mut zero = [ParamChange {
        name: Arc::from("width"),
        value: ParamValue::F64(0.0),
        accepted: false,
    }];
    notch.apply(&mut zero);
    assert!(zero[0].accepted);
    assert_eq!(notch.coefficients(), kept);
}

#[test]
fn a_notch_at_nyquist_designs_a_filter_of_nan_as_the_c_plus_plus_did() {
    // The C++ guarded only sin(w0) == 0, and in doubles sin(pi) is 1.2e-16,
    // so a notch at exactly half the rate overflows sinh and every later
    // sample is NaN. Kept as the C++ had it and held here, so that refusing a
    // frequency at or above Nyquist is a decision, not an accident.
    let notch = Notch::create(&[(Arc::from("frequency"), ParamValue::F64(24_000.0))]).unwrap();
    assert!(notch.coefficients()[4].is_nan());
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
