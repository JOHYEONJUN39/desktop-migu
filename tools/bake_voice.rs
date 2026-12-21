//! Bake the checked-in takes into the binary. No decoder or filesystem
//! access is needed when the animation or the audio callback starts a line.
#[path = "../src/timing.rs"]
mod timing;
use std::{
    collections::HashSet,
    env, fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

pub fn bake(root: &Path) {
    let voice = root.join("assets/voice");
    let clips_path = voice.join("clips.csv");
    let wav_dir = voice.join("wav");
    for input in [&root.join("src/timing.rs"), &clips_path, &wav_dir] {
        println!("cargo:rerun-if-changed={}", input.display());
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut samples = BufWriter::new(fs::File::create(out.join("voice.f32")).unwrap());
    let mut table = String::from("pub static TAKES: &[Take] = &[\n");
    let mut ids = String::from("mod id {\n");
    let mut names = HashSet::new();
    let mut offset = 0usize;
    let mut clips = csv::Reader::from_path(&clips_path)
        .unwrap_or_else(|e| panic!("{}: {e}", clips_path.display()));
    assert!(
        clips
            .headers()
            .unwrap()
            .iter()
            .eq(["name", "situation", "text"])
    );
    for (i, row) in clips.records().enumerate() {
        let row = row.unwrap();
        let (name, text) = (&row[0], &row[2]);
        assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
        assert!(names.insert(name.to_owned()), "Duplicate take {name}");
        let path = wav_dir.join(format!("{name}.wav"));
        let mut wav =
            hound::WavReader::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let fmt = wav.spec();
        assert_eq!(
            (
                fmt.channels,
                fmt.sample_rate,
                fmt.bits_per_sample,
                fmt.sample_format
            ),
            (1, timing::SAMPLE_RATE, 24, hound::SampleFormat::Int),
            "{}",
            path.display()
        );
        let pcm: Vec<_> = wav
            .samples::<i32>()
            .map(|s| s.unwrap() as f32 / 8_388_608.)
            .collect();
        let rms = |p: &[f32]| (p.iter().map(|v| v * v).sum::<f32>() / p.len() as f32).sqrt();
        let level = rms(&pcm);
        assert!(level > 0.0001, "Empty or silent take {name}");
        // Gently trim loud calls. Do not lift the noise floor or amplify breaths.
        let trim = (0.10 / level).powf(0.7).min(1.);
        for s in &pcm {
            samples.write_all(&(s * trim).to_le_bytes()).unwrap();
        }
        // One envelope value per animation frame, before the volume control.
        let mouth: Vec<u8> = pcm
            .chunks(timing::AUDIO_FRAME)
            .map(|p| {
                let amount = ((rms(p) - 0.005) / (level * 1.65).max(0.09)).clamp(0., 1.);
                (amount * 255.).round() as u8
            })
            .collect();
        let len = pcm.len();
        ids.push_str(&format!(
            "pub const {}: usize = {i};\n",
            name.to_uppercase()
        ));
        table.push_str(&format!(
            "Take {{#[cfg(test)] name:{name:?}, #[cfg(test)] text:{text:?}, start:{offset}, len:{len}, mouth:&{mouth:?}}},\n"
        ));
        offset += len;
    }
    samples.flush().unwrap();
    ids.push_str("}\n");
    table.push_str("];\n");
    fs::write(out.join("takes.rs"), ids + &table).unwrap();
}
