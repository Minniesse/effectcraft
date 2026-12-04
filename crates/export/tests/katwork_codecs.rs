//! Exercise the shipping media and render paths with generated fixtures.
#![cfg(not(feature = "patent-codecs"))]

use std::path::{Path, PathBuf};
use std::process::Command;

use effectcraft_color::Label;
use effectcraft_export::{Job, available_formats, export};
use effectcraft_media::{MediaPool, probe, probe_bytes};
use effectcraft_project::render_queue::{AudioOutput, OutputFormat, OutputModule, RenderSettings};
use effectcraft_project::{Comp, ItemKind, Project};
use effectcraft_time::{FrameRate, Tick};

const DISABLED: &str = "codec not available in this build";

fn fixture(dir: &Path, name: &str, formats: &[&str], audio_only: bool) -> PathBuf {
    let path = dir.join(name);
    let ffmpeg = std::env::var_os("EFFECTCRAFT_FFMPEG").unwrap_or_else(|| "ffmpeg".into());
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-v", "error", "-filter_threads", "1", "-filter_complex_threads", "1", "-threads", "1"]);
    if !audio_only {
        cmd.args(["-f", "lavfi", "-i", "testsrc2=size=64x48:rate=25"]);
    }
    let out = cmd
        .args(["-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000", "-t", "0.12", "-threads", "1"])
        .args(formats)
        .arg(&path)
        .output()
        .expect("FFmpeg is required for the codec fixtures");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    path
}

fn allowed_video(dir: &Path) -> PathBuf {
    fixture(dir, "คลิป ทดสอบ.webm", &["-c:v", "libvpx-vp9", "-c:a", "libopus"], false)
}

#[test]
fn patent_codecs_are_refused_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path();
    let cases = [
        fixture(work, "คลิป AVC+ALAC.mp4", &["-c:v", "libx264", "-tag:v", "avc1", "-c:a", "alac"], false),
        fixture(work, "คลิป AVC3.mp4", &["-c:v", "libx264", "-tag:v", "avc3", "-an"], false),
        fixture(work, "คลิป HEVC.mp4", &["-c:v", "libx265", "-x265-params", "pools=1:frame-threads=1:log-level=error", "-tag:v", "hvc1", "-an"], false),
        fixture(work, "คลิป HEV1.mp4", &["-c:v", "libx265", "-x265-params", "pools=1:frame-threads=1:log-level=error", "-tag:v", "hev1", "-an"], false),
        fixture(work, "เสียง ทดสอบ.m4a", &["-c:a", "aac"], true),
        fixture(work, "เสียง ADTS.aac", &["-c:a", "aac"], true),
        fixture(work, "เสียง AC3.ac3", &["-c:a", "ac3"], true),
        fixture(work, "เสียง EAC3.eac3", &["-c:a", "eac3"], true),
        fixture(work, "คลิป VP9+AAC.mp4", &["-c:v", "libvpx-vp9", "-c:a", "aac"], false),
        fixture(work, "คลิป ProRes.mov", &["-c:v", "prores", "-profile:v", "2", "-an"], false),
    ];
    let misnamed = work.join("คลิป เปลี่ยนนามสกุล.webm");
    std::fs::copy(&cases[0], &misnamed).unwrap();
    for path in cases.iter().chain([&misnamed]) {
        let name = path.file_name().unwrap().to_str().unwrap();
        let bytes = std::fs::read(path).unwrap().into();
        for result in [probe(path), probe_bytes(name, bytes)] {
            assert!(matches!(result, Err(ref e) if e.to_string().contains(DISABLED) && e.to_string().contains(name)), "{name}: {result:?}");
        }
    }
    assert!(probe(allowed_video(work)).unwrap().has_video);
}

#[test]
fn royalty_free_codecs_still_work() {
    let dir = tempfile::tempdir().unwrap();
    let path = allowed_video(dir.path());
    let footage = probe(&path).unwrap();
    assert_eq!(footage.path, path.to_str().unwrap());
    assert!(footage.has_video && footage.has_audio);
    let pool = MediaPool::new();
    let frame = pool.frame_at(&footage, Tick::ZERO).unwrap();
    assert_eq!((frame.width, frame.height), (64, 48));
    assert!(frame.data.iter().any(|pixel| pixel[..3] != frame.data[0][..3]), "the VP9 fixture should have more than one colour");
    let samples = pool.audio_samples(&footage, Tick::ZERO, 4096, 48_000);
    assert!(samples.iter().any(|sample| sample.abs() > 0.05));
    let alac = fixture(dir.path(), "เสียง ALAC.m4a", &["-c:a", "alac"], true);
    let footage = probe(alac).unwrap();
    assert!(pool.audio_samples(&footage, Tick::ZERO, 4096, 48_000).iter().any(|sample| sample.abs() > 0.05));
}

#[test]
fn export_formats_leave_out_patent_codecs() {
    let formats = available_formats();
    let blocked = [OutputFormat::H264, OutputFormat::Hevc, OutputFormat::ProRes];
    assert!(blocked.iter().all(|f| !formats.contains(f)), "{formats:?}");
    assert!(formats.contains(&OutputFormat::Av1));
    assert!(formats.contains(&OutputFormat::WebM));

    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::default();
    let comp = Comp::new(64, 48, FrameRate::new(25, 1), Tick::from_seconds_f64(0.08));
    let comp = project.add_item("ทดสอบ", Label::Red, None, ItemKind::Comp(comp.into()));
    let pool = MediaPool::new();
    let settings = RenderSettings::default();
    for format in blocked.into_iter().chain([OutputFormat::Av1]) {
        let mut output = OutputModule::for_format(format);
        output.audio = AudioOutput::On;
        let path = dir.path().join(format!("ส่งออก.{}", format.extension()));
        let job = Job {
            project: &project,
            footage: &pool,
            expr: None,
            accel: None,
            comp,
            settings: &settings,
            output: &output,
            path: path.to_str().unwrap(),
            sink: None,
            nested_switches: true,
            options: Default::default(),
        };
        let result = export(&job, &mut |_| panic!("rejected render started"));
        assert!(matches!(result, Err(ref e) if e.to_string() == DISABLED), "{format:?}: {result:?}");
        assert!(!path.exists());
        if format == OutputFormat::Av1 {
            let output = OutputModule { audio: AudioOutput::Off, ..output.clone() };
            let video_only = export(&Job { output: &output, ..job }, &mut |_| true).unwrap();
            assert!(path.exists() && !video_only.audio);
        }
    }
}

#[test]
fn prefixed_vorbis_imports_from_disk_and_bytes() {
    // The tone and prefixes reproduce the Craft Libraries reduced-reader regression fixtures.
    let tone = include_bytes!("fixtures/katwork-tone.ogg");
    let dir = tempfile::tempdir().unwrap();
    let pool = MediaPool::new();
    let mut failures = Vec::new();
    for (name, prefix) in
        [("เสียง Vorbis Dolby.ogg", [0x0b, 0x77, 0, 0, 0, 0x40, 0x40, 0]), ("เสียง Vorbis ADTS.ogg", [0xff, 0xf1, 0x50, 0x80, 0x06, 0x1f, 0xfc, 0])]
    {
        let bytes: std::sync::Arc<[u8]> = [&prefix[..], tone].concat().into();
        let file = dir.path().join(name);
        std::fs::write(&file, &bytes).unwrap();
        pool.add_bytes(name, bytes.clone());
        for (source, result) in [("file", probe(&file)), ("bytes", probe_bytes(name, bytes))] {
            match result {
                Ok(footage) => {
                    assert!(footage.has_audio && !footage.has_video);
                    let samples = pool.audio_samples(&footage, Tick::ZERO, 4096, 48_000);
                    assert!(samples.iter().any(|sample| sample.abs() > 0.01));
                }
                Err(error) => failures.push(format!("{name}: {source} import returned {error}")),
            }
        }
        let malformed = probe_bytes(name, prefix[..].into()).expect_err("incomplete frame");
        if malformed.to_string().contains(DISABLED) {
            failures.push(format!("{name}: an incomplete frame was called a disabled codec"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
