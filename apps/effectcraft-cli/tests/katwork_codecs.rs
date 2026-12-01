#![cfg(not(feature = "patent-codecs"))]

use std::process::Command;

#[test]
fn render_reports_disabled_codecs_before_creating_output() {
    let dir = std::env::temp_dir().join(format!("effectcraft-codecs-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("ส่งออก");
    for format in ["h264", "hevc", "prores", "av1"] {
        let output = Command::new(env!("CARGO_BIN_EXE_effectcraft-cli"))
            .args(["render", "--demo", "--format", format, "--audio", "on", "--start", "0", "--end", "0.08", "--out"])
            .arg(&path)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success() && stderr.contains("codec not available in this build"), "{format}: {stderr}");
        assert!(dir.read_dir().unwrap().next().is_none(), "{format} created an output");
    }
    std::fs::remove_dir(dir).unwrap();
}
