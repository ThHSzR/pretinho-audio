use pretinho_audio::{
    engine::{Engine, Tools},
    export,
    model::*,
    store::{Store, unique_copy},
};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::{Duration, Instant},
};

fn temp() -> tempfile::TempDir {
    let root = std::env::var_os("PRETINHO_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("pretinho-audio-tests"));
    fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}
fn engine(dir: &std::path::Path) -> Arc<Engine> {
    let tools = std::env::var_os("PRETINHO_TOOL_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bin"));
    Engine::new(dir.join("state"), Tools::from_dir(&tools)).unwrap()
}
fn ready(e: &Engine, id: &str) -> Job {
    let start = Instant::now();
    loop {
        let j = e.job(id).unwrap();
        if j.status == Status::Completed {
            return j;
        }
        assert_ne!(j.status, Status::Failed, "{}", j.message);
        assert!(start.elapsed() < Duration::from_secs(120), "Timeout");
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn reject_local_urls_and_credentials() {
    for s in [
        "file:///secret",
        "https://user:pass@example.com/a",
        "--exec calc",
        "javascript:alert(1)",
    ] {
        assert!(http_url(s).is_err());
    }
    assert_eq!(
        http_url("https://example.com/a").unwrap(),
        "https://example.com/a"
    );
}
#[test]
fn filenames_are_portable() {
    assert_eq!(safe_name("CON"), "_CON");
    assert_eq!(safe_name("a/b:c?"), "a_b_c_");
    assert_eq!(safe_name("abc. "), "abc");
    assert_eq!(safe_name(""), "Sem título");
}
#[test]
fn settings_limits() {
    let mut s = Settings::default();
    s.concurrency = 9;
    assert!(s.validate().is_err());
    s.concurrency = 1;
    s.format = "exe".into();
    assert!(s.validate().is_err());
}
#[test]
fn destination_never_overwrites() {
    let d = temp();
    let original = d.path().join("a.mp3");
    let source = d.path().join("source");
    fs::write(&original, b"old").unwrap();
    fs::write(&source, b"new").unwrap();
    let out = unique_copy(&source, d.path(), "a.mp3").unwrap();
    assert_eq!(out.file_name().unwrap(), "a (2).mp3");
    assert_eq!(fs::read(original).unwrap(), b"old");
}
#[test]
fn restart_and_recovery_preserve_state() {
    let d = temp();
    let (store, mut s) = Store::load(d.path().into()).unwrap();
    s.jobs.push(Job {
        id: id(),
        status: Status::Downloading,
        ..Default::default()
    });
    store.save(&s).unwrap();
    store.save(&s).unwrap();
    let (_, reopened) = Store::load(d.path().into()).unwrap();
    assert_eq!(reopened.jobs[0].status, Status::Paused);
    fs::write(d.path().join("state.json"), b"{bad").unwrap();
    let (recovered, s) = Store::load(d.path().into()).unwrap();
    assert_eq!(s.jobs.len(), 1);
    assert!(recovered.warning.contains("backup"));
    assert!(
        fs::read_dir(d.path()).unwrap().any(|p| p
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains("corrupt"))
    );
}
#[test]
fn imports_electron_schema_without_discarding_jobs() {
    let d = temp();
    let mut state = serde_json::to_value(State::default()).unwrap();
    state["schema"] = 1.into();
    state["onboarded"] = true.into();
    fs::write(
        d.path().join("state.json"),
        serde_json::to_vec(&state).unwrap(),
    )
    .unwrap();
    let (_, loaded) = Store::load(d.path().into()).unwrap();
    assert_eq!(loaded.schema, 2);
    assert!(loaded.onboarded);
}
#[test]
fn playlist_metadata_and_youtube_dedup() {
    let v = serde_json::json!({"id":"abc","ie_key":"Youtube","title":"Artista - Música"});
    let e = normalize(&v, "Disco", 7).unwrap();
    assert_eq!(e.artist, "Artista");
    assert_eq!(e.title, "Música");
    assert_eq!(e.index, 7);
    let mut other = e.clone();
    other.url += "&t=10";
    assert_eq!(entry_key(&e, "mp3"), entry_key(&other, "mp3"));
}
#[test]
fn dedup_and_remove_preserve_files() {
    let d = temp();
    let e = engine(d.path());
    let mut settings = e.snapshot().settings;
    settings.output_dir = d.path().join("music");
    e.configure(settings).unwrap();
    let entry = Entry {
        url: "https://example.com/audio".into(),
        title: "Teste".into(),
        ..Default::default()
    };
    let (ids, _) = e.add(vec![entry.clone()]).unwrap();
    assert_eq!(e.add(vec![entry]).unwrap().1, 1);
    let cache = e.store.dir.join("jobs").join(&ids[0]);
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("audio.part"), b"keep").unwrap();
    e.action("remove", &ids).unwrap();
    assert!(cache.join("audio.part").is_file());
    e.shutdown();
}
#[test]
fn csv_formula_injection_and_quotes() {
    let mut j = Job::default();
    j.entry.title = "=HYPERLINK(\"x\")".into();
    let text = export::csv(&[j]);
    assert!(text.contains("'=HYPERLINK"));
    assert!(text.contains("\"\"x\"\""));
}

#[test]
fn real_ffmpeg_all_formats_and_tags() {
    let d = temp();
    let e = engine(d.path());
    let wav = d.path().join("Tom de teste 440 Hz.wav");
    pretinho_audio::process::run(
        &e.tools.ffmpeg,
        &[
            "-nostdin",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2",
        ]
        .map(str::to_string)
        .into_iter()
        .chain([wav.display().to_string()])
        .collect::<Vec<_>>(),
        Arc::new(AtomicBool::new(false)),
        Duration::from_secs(20),
        |_| {},
    )
    .unwrap();
    let mut mp3 = None;
    for format in FORMATS {
        let mut s = e.snapshot().settings;
        s.output_dir = d.path().join("music");
        s.format = format.into();
        s.auto_start = true;
        s.cover = false;
        e.configure(s).unwrap();
        let (ids, _) = e.add_local(vec![wav.clone()]).unwrap();
        let j = ready(&e, &ids[0]);
        assert!(fs::metadata(&j.output_path).unwrap().len() > 100);
        if format == "mp3" {
            mp3 = Some(j);
        }
        println!("PASSOU conversão real {format}");
    }
    while e.active_count() > 0 {
        thread::sleep(Duration::from_millis(30));
    }
    let j = mp3.unwrap();
    e.edit_tags(
        &j.id,
        BTreeMap::from([
            ("title".into(), "Teste integrado Rust".into()),
            ("artist".into(), "Pretinho".into()),
        ]),
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icon.png")),
    )
    .unwrap();
    let text = pretinho_audio::process::run(
        &e.tools.ffprobe,
        &[
            "-v",
            "quiet",
            "-show_format",
            "-show_streams",
            "-of",
            "json",
        ]
        .map(str::to_string)
        .into_iter()
        .chain([j.output_path.display().to_string()])
        .collect::<Vec<_>>(),
        Arc::new(AtomicBool::new(false)),
        Duration::from_secs(20),
        |_| {},
    )
    .unwrap();
    assert!(text.contains("Teste integrado Rust"));
    assert!(text.contains("attached_pic"));
    e.shutdown();
}

#[test]
fn real_http_download_pause_resume_and_persistence() {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::atomic::Ordering;
    let d = temp();
    let e = engine(d.path());
    let wav = d.path().join("network.wav");
    pretinho_audio::process::run(
        &e.tools.ffmpeg,
        &[
            "-nostdin",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=330:duration=20",
        ]
        .map(str::to_string)
        .into_iter()
        .chain([wav.display().to_string()])
        .collect::<Vec<_>>(),
        Arc::new(AtomicBool::new(false)),
        Duration::from_secs(20),
        |_| {},
    )
    .unwrap();
    let data = Arc::new(fs::read(&wav).unwrap());
    let stopped = Arc::new(AtomicBool::new(false));
    let resumed = Arc::new(AtomicBool::new(false));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let stop = stopped.clone();
    let server_data = data.clone();
    let range_seen = resumed.clone();
    let server = thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let data = server_data.clone();
                    let range_seen = range_seen.clone();
                    thread::spawn(move || {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        let mut line = String::new();
                        let mut start = 0usize;
                        let mut head = false;
                        for index in 0..100 {
                            line.clear();
                            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                                return;
                            }
                            if index == 0 {
                                head = line.starts_with("HEAD ");
                            }
                            if line == "\r\n" {
                                break;
                            }
                            if let Some(range) = line.to_lowercase().strip_prefix("range: bytes=") {
                                start = range
                                    .split('-')
                                    .next()
                                    .unwrap_or("0")
                                    .trim()
                                    .parse()
                                    .unwrap_or(0);
                            }
                        }
                        if start >= data.len() {
                            return;
                        }
                        if start > 0 {
                            range_seen.store(true, Ordering::Relaxed);
                        }
                        let content_range = if start > 0 {
                            format!(
                                "Content-Range: bytes {start}-{}/{}\r\n",
                                data.len() - 1,
                                data.len()
                            )
                        } else {
                            String::new()
                        };
                        let header = format!(
                            "HTTP/1.1 {}\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\n{content_range}Connection: close\r\n\r\n",
                            if start > 0 {
                                "206 Partial Content"
                            } else {
                                "200 OK"
                            },
                            data.len() - start
                        );
                        if stream.write_all(header.as_bytes()).is_err() || head {
                            return;
                        }
                        for chunk in data[start..].chunks(8192) {
                            if stream.write_all(chunk).is_err() {
                                break;
                            }
                            thread::sleep(Duration::from_millis(70));
                        }
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10))
                }
                Err(_) => break,
            }
        }
    });
    let mut settings = e.snapshot().settings;
    settings.output_dir = d.path().join("music");
    settings.cover = false;
    settings.auto_start = false;
    e.configure(settings).unwrap();
    let found = e
        .inspect(
            &format!("http://{address}/network.wav"),
            Arc::new(AtomicBool::new(false)),
        )
        .unwrap();
    assert_eq!(found.entries.len(), 1);
    let (ids, _) = e.add(found.entries).unwrap();
    e.action("start", &ids).unwrap();
    let started = Instant::now();
    loop {
        let j = e.job(&ids[0]).unwrap();
        assert_ne!(j.status, Status::Failed, "{}", j.message);
        if j.downloaded > 524288 {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(30));
        thread::sleep(Duration::from_millis(40));
    }
    e.action("pause", &ids).unwrap();
    while e.active_count() > 0 {
        thread::sleep(Duration::from_millis(30));
    }
    let cache = e.store.dir.join("jobs").join(&ids[0]);
    let partial = fs::read_dir(&cache)
        .unwrap()
        .map(|p| p.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "part"))
        .unwrap();
    let partial_bytes = fs::metadata(&partial).unwrap().len();
    assert!(partial_bytes > 0 && partial_bytes < data.len() as u64);
    let (_, saved) = Store::load(e.store.dir.clone()).unwrap();
    assert_eq!(saved.jobs[0].status, Status::Paused);
    e.action("start", &ids).unwrap();
    let job = ready(&e, &ids[0]);
    assert!(resumed.load(Ordering::Relaxed));
    assert!(job.output_path.is_file());
    assert!(fs::metadata(job.output_path).unwrap().len() > 100);
    e.shutdown();
    stopped.store(true, Ordering::Relaxed);
    server.join().unwrap();
}
