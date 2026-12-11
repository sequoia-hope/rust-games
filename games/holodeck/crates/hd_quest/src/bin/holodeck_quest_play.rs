//! Plays the game without a headset, a verb at a time, through the same
//! controller inputs a headset gives it (`hd_quest::body`).
//!
//! ```text
//! holodeck-quest-play <dir> new [skill=1.5] [seed=1] [beat=arrive]
//! holodeck-quest-play <dir> do <verb…>      one verb; prints what happened, draws what you see
//! holodeck-quest-play <dir> run <script>    every line of a file of verbs
//! holodeck-quest-play <dir> film [fps=12]   the whole session as <dir>/film.mp4 with subtitles
//! holodeck-quest-play <dir> report          what the run counted, as JSON
//! holodeck-quest-play help                  what the body can do
//! ```
//!
//! A session is a folder: `session.txt` (its options, then each verb done
//! so far). The game is deterministic, so every call replays the session
//! from the start and then does the new verb; nothing runs in between.
//! `transcript.md` grows with each verb, and `view-NNN.png` is what the
//! eye saw after it.

#[cfg(target_os = "linux")]
mod play {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use hd_quest::body::{Body, HELP};
    use hd_quest::play::Play;
    use hd_quest::stage::{self, Stage};
    use hd_sim::{Beat, GameEvent};
    use pk_xr::headless::{Headless, Picture, save_png};
    use pk_xr::view::{Eye, Fov};
    use vp_quest::play::to_xr;
    use vp_quest::render::{Frame, Renderer};
    use vp_sim::{Pose, Tuning, Vec3, facing};

    struct Session {
        dir: PathBuf,
        opts: HashMap<String, String>,
        verbs: Vec<String>,
    }

    impl Session {
        fn load(dir: &Path) -> Result<Self, String> {
            let text = std::fs::read_to_string(dir.join("session.txt"))
                .map_err(|e| format!("{}: {e} (start one with `new`)", dir.display()))?;
            let mut lines = text.lines();
            let opts = lines
                .next()
                .unwrap_or("")
                .split_whitespace()
                .filter_map(|a| a.split_once('=').map(|(k, v)| (k.into(), v.into())))
                .collect();
            Ok(Self {
                dir: dir.into(),
                opts,
                verbs: lines
                    .filter(|l| !l.trim().is_empty())
                    .map(String::from)
                    .collect(),
            })
        }

        fn num(&self, k: &str, d: f32) -> f32 {
            self.opts.get(k).and_then(|v| v.parse().ok()).unwrap_or(d)
        }

        fn body(&self) -> Result<Body, String> {
            let beat = match self.opts.get("beat") {
                Some(name) => Some(Beat::named(name).ok_or(format!("no beat \"{name}\""))?),
                None => None,
            };
            let mut play = Play::new(Tuning::default());
            let head = Pose::new(Vec3::Y * 1.6, facing(0.0));
            play.skip_to(beat.unwrap_or(Beat::Descent), head);
            let mut b = Body::new(play, self.num("skill", 1.5), self.num("seed", 1.0) as u32);
            b.run(0.5);
            Ok(b)
        }
    }

    /// Draws what `eye` sees into a picture.
    struct Camera {
        ctx_r: Renderer,
        stage: Stage,
        pic: Picture,
        w: i32,
        h: i32,
    }

    impl Camera {
        fn new(w: i32, h: i32) -> Result<Self, String> {
            // The context lives as long as the process: a tool's camera.
            let ctx = Headless::new()?;
            let gl = unsafe { std::ptr::read(&ctx.gl) };
            std::mem::forget(ctx);
            let mut r = unsafe { Renderer::new(gl, 1)? };
            let stage = Stage::new(&mut r)?;
            let pic = unsafe { Picture::new(&r.gl, w, h)? };
            Ok(Self {
                ctx_r: r,
                stage,
                pic,
                w,
                h,
            })
        }

        fn shoot(&mut self, play: &Play, eye: Pose) -> Result<Vec<u8>, String> {
            let r = &mut self.ctx_r;
            let eye = Eye {
                pose: to_xr(eye),
                fov: Fov::symmetric(95f32.to_radians(), self.w as f32 / self.h as f32),
            };
            let (items, blobs) = self.stage.frame(r, play)?;
            let light = stage::light(play);
            let mut px = unsafe {
                self.pic.bind(&r.gl);
                let portal = self.stage.portal(&[eye], self.w, self.h);
                r.draw_portal(
                    &Frame {
                        eyes: &[eye],
                        items: &items,
                        light: &light,
                        fade: 0.0,
                        blink: play.blink(),
                        passthrough: false,
                        time: play.time,
                        blobs: &blobs,
                    },
                    portal.as_ref(),
                );
                self.pic.read(&r.gl)?
            };
            for p in px.chunks_mut(4) {
                p[3] = 255;
            }
            Ok(px)
        }
    }

    fn report(b: &Body) -> String {
        let c = &b.counts;
        let g = &b.play.game;
        let beats: Vec<String> = c
            .beats
            .iter()
            .map(|(beat, t)| format!("    {{\"beat\": \"{beat:?}\", \"secs\": {t:.1}}}"))
            .collect();
        format!(
            "{{\n  \"time\": {:.1},\n  \"beat\": \"{:?}\",\n  \"day_done\": {},\n  \
             \"targets\": {},\n  \"bites\": {},\n  \"hops\": {},\n  \"hops_refused\": {},\n  \"arrows\": {},\n  \
             \"hits\": {},\n  \"ropes\": {},\n  \"hauls\": {},\n  \"lines_heard\": {},\n  \
             \"words_heard\": {},\n  \"verbs_refused\": {},\n  \"beats\": [\n{}\n  ]\n}}",
            b.play.time,
            g.beat(),
            g.beat() == Beat::DayDone,
            g.targets(),
            g.bites(),
            c.hops,
            c.hops_refused,
            c.arrows,
            c.hits,
            c.ropes,
            c.hauls,
            c.lines,
            c.words,
            c.refused,
            beats.join(",\n"),
        )
    }

    /// Does `verb` and says what came of it, as the transcript has it.
    fn turn(b: &mut Body, verb: &str) -> String {
        let outcome = match b.act(verb) {
            Ok(s) => s,
            Err(s) => format!("(it does not work) {s}"),
        };
        format!("> {verb}\n{outcome}\n{}", b.observe())
    }

    fn srt_time(t: f32) -> String {
        let ms = (t * 1000.0) as u64;
        format!(
            "{:02}:{:02}:{:02},{:03}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1000 % 60,
            ms % 1000
        )
    }

    fn film(s: &Session) -> Result<(), String> {
        let fps = s.num("fps", 12.0).clamp(1.0, 72.0);
        let (w, h) = (s.num("w", 960.0) as i32, s.num("h", 720.0) as i32);
        let every = (72.0 / fps).round() as usize;
        let cam = Rc::new(RefCell::new(Camera::new(w, h)?));
        let out = s.dir.join("film.mp4");
        let srt_path = s.dir.join("film.srt");
        let mut ffmpeg = std::process::Command::new("ffmpeg")
            .args([
                "-loglevel",
                "error",
                "-y",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
            ])
            .args([
                "-s",
                &format!("{w}x{h}"),
                "-r",
                &format!("{}", 72.0 / every as f32),
            ])
            .args(["-i", "-", "-pix_fmt", "yuv420p", "-crf", "26"])
            .arg(&out)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        let pipe = Rc::new(RefCell::new(ffmpeg.stdin.take().expect("piped")));
        let subs: Rc<RefCell<Vec<(f32, f32, String)>>> = Rc::default();
        let failed: Rc<RefCell<Option<String>>> = Rc::default();

        let mut b = s.body()?;
        let mut n = 0usize;
        let (cam2, pipe2, subs2, failed2) =
            (cam.clone(), pipe.clone(), subs.clone(), failed.clone());
        b.on_frame = Some(Box::new(move |play, eye| {
            for e in &play.game.events {
                if let GameEvent::Said(l) = e {
                    let secs = play.game.saying().map_or(3.0, |s| s.total);
                    subs2.borrow_mut().push((
                        play.time,
                        play.time + secs,
                        format!("{}: {}", l.speaker.name(), l.text),
                    ));
                }
            }
            n += 1;
            if !n.is_multiple_of(every) || failed2.borrow().is_some() {
                return;
            }
            let px = cam2.borrow_mut().shoot(play, eye);
            let wrote =
                px.and_then(|px| pipe2.borrow_mut().write_all(&px).map_err(|e| e.to_string()));
            if let Err(e) = wrote {
                *failed2.borrow_mut() = Some(e);
            }
        }));
        for v in &s.verbs {
            let _ = b.act(v);
        }
        b.run(2.0);
        b.on_frame = None;
        drop(pipe);
        if let Some(e) = failed.borrow_mut().take() {
            return Err(e);
        }
        // The pipe closes when its last holder goes.
        drop(b);
        let status = ffmpeg.wait().map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("ffmpeg: {status}"));
        }
        let mut srt = String::new();
        for (k, (a, z, text)) in subs.borrow().iter().enumerate() {
            srt += &format!(
                "{}\n{} --> {}\n{text}\n\n",
                k + 1,
                srt_time(*a),
                srt_time(*z)
            );
        }
        std::fs::write(&srt_path, srt).map_err(|e| e.to_string())?;
        println!(
            "{} ({} s), subtitles {}",
            out.display(),
            n / 72,
            srt_path.display()
        );
        Ok(())
    }

    pub fn main() -> Result<(), String> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let usage = "usage: holodeck-quest-play <dir> new|do|run|film|report …, or `help`";
        if args.first().map(String::as_str) == Some("help") {
            println!("{HELP}");
            return Ok(());
        }
        let [dir, cmd, rest @ ..] = args.as_slice() else {
            return Err(usage.into());
        };
        let dir = Path::new(dir);
        let file = dir.join("session.txt");
        match cmd.as_str() {
            "new" => {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                std::fs::write(&file, rest.join(" ") + "\n").map_err(|e| e.to_string())?;
                let s = Session::load(dir)?;
                let mut b = s.body()?;
                let first = format!("{HELP}\n\nYou put the headset on.\n{}", b.observe());
                std::fs::write(dir.join("transcript.md"), format!("{first}\n"))
                    .map_err(|e| e.to_string())?;
                let mut cam = Camera::new(1024, 768)?;
                let px = cam.shoot(&b.play, b.eye())?;
                save_png(&dir.join("view-000.png"), 1024, 768, &px)?;
                println!("{first}VIEW {}", dir.join("view-000.png").display());
                Ok(())
            }
            "do" | "run" => {
                let mut s = Session::load(dir)?;
                let new: Vec<String> = if cmd == "do" {
                    vec![rest.join(" ")]
                } else {
                    let path = rest.first().ok_or(usage)?;
                    std::fs::read_to_string(path)
                        .map_err(|e| format!("{path}: {e}"))?
                        .lines()
                        .map(|l| l.split('#').next().unwrap_or("").trim().to_string())
                        .filter(|l| !l.is_empty())
                        .collect()
                };
                let mut b = s.body()?;
                for v in &s.verbs {
                    let _ = b.act(v);
                }
                b.felt.clear();
                let mut said = String::new();
                let mut cam = Camera::new(1024, 768)?;
                for v in new {
                    let text = turn(&mut b, &v);
                    s.verbs.push(v);
                    let view = dir.join(format!("view-{:03}.png", s.verbs.len()));
                    let px = cam.shoot(&b.play, b.eye())?;
                    save_png(&view, 1024, 768, &px)?;
                    said += &format!("{text}VIEW {}\n\n", view.display());
                }
                let mut all = s
                    .opts
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>();
                all.sort();
                std::fs::write(&file, all.join(" ") + "\n" + &s.verbs.join("\n") + "\n")
                    .map_err(|e| e.to_string())?;
                let mut t = std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(dir.join("transcript.md"))
                    .map_err(|e| e.to_string())?;
                t.write_all(said.as_bytes()).map_err(|e| e.to_string())?;
                std::fs::write(dir.join("report.json"), report(&b)).map_err(|e| e.to_string())?;
                print!("{said}");
                Ok(())
            }
            "film" => {
                let mut s = Session::load(dir)?;
                for a in rest {
                    if let Some((k, v)) = a.split_once('=') {
                        s.opts.insert(k.into(), v.into());
                    }
                }
                film(&s)
            }
            "report" => {
                let s = Session::load(dir)?;
                let mut b = s.body()?;
                for v in &s.verbs {
                    let _ = b.act(v);
                }
                println!("{}", report(&b));
                Ok(())
            }
            _ => Err(usage.into()),
        }
    }
}

#[cfg(target_os = "linux")]
fn main() -> Result<(), String> {
    play::main()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
