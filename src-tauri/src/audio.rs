use std::path::{Path, PathBuf};
use std::thread;

/// Fire-and-forget play of an audio file. Spawns a dedicated OS thread so the
/// blocking decode + sleep_until_end never lands on the tokio runtime (§16
/// trap #4) and so each playback owns its own `OutputStream` (rodio requires
/// the stream to outlive the sink — when the thread exits, both drop together).
pub fn play(path: &Path, volume: f32) {
    let path = path.to_path_buf();
    thread::spawn(move || {
        if let Err(e) = play_blocking(&path, volume.clamp(0.0, 1.0)) {
            log::warn!("audio playback error for {:?}: {e}", path);
        }
    });
}

fn play_blocking(path: &PathBuf, volume: f32) -> Result<(), Box<dyn std::error::Error>> {
    let (_stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    let file = std::fs::File::open(path)?;
    let source = rodio::Decoder::new(std::io::BufReader::new(file))?;
    sink.set_volume(volume);
    sink.append(source);
    sink.sleep_until_end();
    Ok(())
}
