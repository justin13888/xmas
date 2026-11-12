//! Frame sinks: an ffmpeg H.264 pipe, or a PNG sequence fallback.

use crate::image::RgbImage;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

#[derive(Clone, Debug)]
pub struct VideoSpec {
    pub w: usize,
    pub h: usize,
    pub fps: u32,
    pub crf: u32,
    /// Add a silent AAC track (some Instagram upload paths dislike video-only files).
    pub silent_audio: bool,
}

impl VideoSpec {
    pub fn instagram_story() -> Self {
        Self {
            w: 1080,
            h: 1920,
            fps: 30,
            crf: 16,
            silent_audio: false,
        }
    }

    /// ffmpeg arguments reading raw RGB24 frames from stdin.
    pub fn ffmpeg_args(&self, input: &str, out: &Path) -> Vec<String> {
        let mut a: Vec<String> = vec![
            "-y".into(),
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
        ];
        if input == "-" {
            a.extend(["-f", "rawvideo", "-pix_fmt", "rgb24", "-s"].map(String::from));
            a.push(format!("{}x{}", self.w, self.h));
            a.extend([
                "-r".to_string(),
                self.fps.to_string(),
                "-i".into(),
                "-".into(),
            ]);
        } else {
            a.extend([
                "-framerate".to_string(),
                self.fps.to_string(),
                "-i".into(),
                input.into(),
            ]);
        }
        if self.silent_audio {
            a.extend(
                [
                    "-f",
                    "lavfi",
                    "-i",
                    "anullsrc=channel_layout=stereo:sample_rate=44100",
                ]
                .map(String::from),
            );
        }
        a.extend(
            [
                "-c:v",
                "libx264",
                "-preset",
                "slow",
                "-tune",
                "film",
                "-profile:v",
                "high",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ]
            .map(String::from),
        );
        a.extend(["-crf".to_string(), self.crf.to_string()]);
        a.extend(["-r".to_string(), self.fps.to_string()]);
        if self.silent_audio {
            a.extend(["-c:a", "aac", "-b:a", "128k", "-shortest"].map(String::from));
        }
        a.push(out.display().to_string());
        a
    }
}

pub fn ffmpeg_available() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub enum Sink {
    Ffmpeg {
        child: Child,
        stdin: Option<ChildStdin>,
        out: PathBuf,
    },
    Pngs {
        dir: PathBuf,
        n: usize,
        /// Where the mp4 should have gone, and the command to make it.
        out: PathBuf,
        spec: VideoSpec,
    },
}

pub enum Finished {
    Video(PathBuf),
    /// ffmpeg was missing: frames written, with the exact command to finish the job.
    Frames {
        dir: PathBuf,
        command: String,
    },
}

impl Sink {
    /// ffmpeg if present, else a PNG sequence next to `out`.
    pub fn open(out: &Path, spec: &VideoSpec, force_pngs: bool) -> io::Result<Sink> {
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        if !force_pngs && ffmpeg_available() {
            let mut child = Command::new("ffmpeg")
                .args(spec.ffmpeg_args("-", out))
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::inherit())
                .spawn()?;
            let stdin = child.stdin.take();
            Ok(Sink::Ffmpeg {
                child,
                stdin,
                out: out.to_path_buf(),
            })
        } else {
            let dir = out.with_extension("frames");
            std::fs::create_dir_all(&dir)?;
            Ok(Sink::Pngs {
                dir,
                n: 0,
                out: out.to_path_buf(),
                spec: spec.clone(),
            })
        }
    }

    pub fn push(&mut self, img: &RgbImage) -> io::Result<()> {
        match self {
            Sink::Ffmpeg { stdin, .. } => stdin
                .as_mut()
                .ok_or_else(|| io::Error::other("ffmpeg stdin closed"))?
                .write_all(&img.data),
            Sink::Pngs { dir, n, .. } => {
                *n += 1;
                img.save_png(&dir.join(format!("frame_{:05}.png", *n)))
            }
        }
    }

    pub fn finish(self) -> io::Result<Finished> {
        match self {
            Sink::Ffmpeg {
                mut child,
                stdin,
                out,
            } => {
                drop(stdin);
                let st = child.wait()?;
                if !st.success() {
                    return Err(io::Error::other(format!("ffmpeg exited with {st}")));
                }
                Ok(Finished::Video(out))
            }
            Sink::Pngs { dir, out, spec, .. } => {
                let pattern = dir.join("frame_%05d.png");
                let args = spec.ffmpeg_args(&pattern.display().to_string(), &out);
                let command = std::iter::once("ffmpeg".to_string())
                    .chain(args.into_iter().map(|a| {
                        if a.contains([' ', ';', '=', '+']) {
                            format!("'{a}'")
                        } else {
                            a
                        }
                    }))
                    .collect::<Vec<_>>()
                    .join(" ");
                Ok(Finished::Frames { dir, command })
            }
        }
    }
}
