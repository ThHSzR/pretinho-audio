use crate::{
    model::*,
    process,
    store::{Store, unique_copy},
};
use anyhow::{Context, Result, bail};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

#[derive(Clone, Debug)]
pub struct Tools {
    pub ytdlp: PathBuf,
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    pub qjs: PathBuf,
}
impl Tools {
    pub fn from_dir(dir: &Path) -> Self {
        let ext = if cfg!(windows) { ".exe" } else { "" };
        Self {
            ytdlp: dir.join(format!("yt-dlp{ext}")),
            ffmpeg: dir.join(format!("ffmpeg{ext}")),
            ffprobe: dir.join(format!("ffprobe{ext}")),
            qjs: dir.join(format!("qjs{ext}")),
        }
    }
    pub fn discover() -> Self {
        if let Some(dir) = std::env::var_os("PRETINHO_TOOL_DIR") {
            return Self::from_dir(Path::new(&dir));
        }
        let exe = std::env::current_exe().unwrap_or_default();
        let parent = exe.parent().unwrap_or(Path::new("."));
        for dir in [parent.join("bin"), parent.join("../Resources/bin")] {
            if dir.is_dir() {
                return Self::from_dir(&dir);
            }
        }
        #[cfg(debug_assertions)]
        return Self::from_dir(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bin"));
        #[cfg(not(debug_assertions))]
        Self::from_dir(&parent.join("bin"))
    }
    fn base(&self) -> Vec<String> {
        vec![
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-remote-components",
            "--no-js-runtimes",
            "--js-runtimes",
        ]
        .into_iter()
        .map(str::to_string)
        .chain([
            format!("quickjs:{}", self.qjs.display()),
            "--socket-timeout".into(),
            "25".into(),
            "--no-colors".into(),
            "--encoding".into(),
            "utf-8".into(),
        ])
        .collect()
    }
    pub fn inspect(&self, raw: &str, cancel: Arc<AtomicBool>) -> Result<Inspection> {
        let url = http_url(raw)?;
        let mut args = self.base();
        args.extend(
            [
                "--dump-single-json",
                "--flat-playlist",
                "--playlist-end",
                "5000",
                "--skip-download",
                "--",
            ]
            .map(str::to_string),
        );
        args.push(url.clone());
        let text = process::run(&self.ytdlp, &args, cancel, Duration::from_secs(180), |_| {})?;
        let value: serde_json::Value =
            serde_json::from_str(&text).context("A fonte retornou metadados inválidos.")?;
        let title = value
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Áudio")
            .to_string();
        let is_playlist = value.get("entries").is_some_and(|v| v.is_array());
        let entries: Vec<Entry> =
            if let Some(list) = value.get("entries").and_then(|v| v.as_array()) {
                list.iter()
                    .enumerate()
                    .filter_map(|(i, e)| normalize(e, &title, i + 1))
                    .collect()
            } else {
                normalize(&value, "", 0).into_iter().collect()
            };
        if entries.is_empty() {
            bail!("Nenhuma faixa pública disponível nesse endereço.");
        }
        Ok(Inspection {
            id: id(),
            url,
            title,
            is_playlist,
            is_search: false,
            entries,
        })
    }
    pub fn search_youtube(&self, query: &str, cancel: Arc<AtomicBool>) -> Result<Inspection> {
        let query = crate::discovery::search_query(query)?;
        let mut args = self.base();
        args.extend(
            [
                "--dump-single-json",
                "--flat-playlist",
                "--skip-download",
                "--",
            ]
            .map(str::to_string),
        );
        args.push(format!("ytsearch10:{query}"));
        let text = process::run(&self.ytdlp, &args, cancel, Duration::from_secs(90), |_| {})?;
        let value =
            serde_json::from_str(&text).context("O YouTube retornou uma resposta inválida.")?;
        crate::discovery::search_results(&value, &query)
    }
    pub fn diagnostics(&self) -> Vec<(String, Result<String, String>)> {
        [
            (&self.ytdlp, "yt-dlp", "--version"),
            (&self.ffmpeg, "FFmpeg", "-version"),
            (&self.ffprobe, "FFprobe", "-version"),
            (&self.qjs, "QuickJS-NG", "--version"),
        ]
        .iter()
        .map(|(exe, name, arg)| {
            let result = process::run(
                exe,
                &[arg.to_string()],
                Arc::new(AtomicBool::new(false)),
                Duration::from_secs(20),
                |_| {},
            )
            .map(|s| s.lines().next().unwrap_or("").to_string())
            .map_err(|e| e.to_string());
            (name.to_string(), result)
        })
        .collect()
    }
}
pub struct Engine {
    state: Mutex<State>,
    pub store: Store,
    pub tools: Tools,
    active: Mutex<HashMap<String, Arc<AtomicBool>>>,
    operations: Mutex<Vec<Arc<AtomicBool>>>,
    operation_count: AtomicU64,
    pub version: AtomicU64,
    pub closing: AtomicBool,
    wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    pub notices: crossbeam_channel::Receiver<String>,
    notice_tx: crossbeam_channel::Sender<String>,
}
impl Engine {
    pub fn new(dir: PathBuf, tools: Tools) -> Result<Arc<Self>> {
        let (store, mut state) = Store::load(dir)?;
        if let Some(output) = std::env::var_os("PRETINHO_OUTPUT_DIR") {
            state.settings.output_dir = PathBuf::from(output);
        }
        let (notice_tx, notices) = crossbeam_channel::unbounded();
        Ok(Arc::new(Self {
            state: Mutex::new(state),
            store,
            tools,
            active: Mutex::new(HashMap::new()),
            operations: Mutex::new(Vec::new()),
            operation_count: AtomicU64::new(0),
            version: AtomicU64::new(1),
            closing: AtomicBool::new(false),
            wake: Mutex::new(None),
            notices,
            notice_tx,
        }))
    }
    pub fn set_wake(&self, f: impl Fn() + Send + Sync + 'static) {
        *self.wake.lock().unwrap() = Some(Arc::new(f));
    }
    fn notify(&self) {
        self.version.fetch_add(1, Ordering::Relaxed);
        if let Some(f) = self.wake.lock().unwrap().as_ref() {
            f();
        }
    }
    pub fn notice(&self, text: impl Into<String>) {
        let _ = self.notice_tx.send(text.into());
        self.notify();
    }
    pub fn snapshot(&self) -> State {
        self.state.lock().unwrap().clone()
    }
    pub fn active_count(&self) -> usize {
        self.active.lock().unwrap().len()
    }
    pub fn inspect(&self, url: &str, cancel: Arc<AtomicBool>) -> Result<Inspection> {
        let _operation = self.operation(cancel.clone());
        self.tools.inspect(url, cancel)
    }
    pub fn search_youtube(&self, query: &str, cancel: Arc<AtomicBool>) -> Result<Inspection> {
        let _operation = self.operation(cancel.clone());
        self.tools.search_youtube(query, cancel)
    }
    fn operation(&self, cancel: Arc<AtomicBool>) -> Operation<'_> {
        let mut operations = self.operations.lock().unwrap();
        operations.retain(|flag| Arc::strong_count(flag) > 1);
        operations.push(cancel);
        self.operation_count.fetch_add(1, Ordering::Relaxed);
        Operation(self)
    }
    pub fn configure(self: &Arc<Self>, settings: Settings) -> Result<()> {
        settings.validate()?;
        {
            let mut s = self.state.lock().unwrap();
            s.settings = settings;
            self.store.save(&s)?;
        }
        self.notify();
        self.pump();
        Ok(())
    }
    pub fn onboard(&self) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        fs::create_dir_all(&s.settings.output_dir)?;
        let test = s
            .settings
            .output_dir
            .join(format!(".pretinho-write-{}", id()));
        fs::write(&test, b"")?;
        fs::remove_file(test)?;
        s.onboarded = true;
        self.store.save(&s)?;
        drop(s);
        self.notify();
        Ok(())
    }
    pub fn add(self: &Arc<Self>, entries: Vec<Entry>) -> Result<(Vec<String>, usize)> {
        let mut s = self.state.lock().unwrap();
        let (ids, skipped) = append_jobs(&mut s, entries)?;
        self.store.save(&s)?;
        drop(s);
        self.notify();
        self.pump();
        Ok((ids, skipped))
    }
    pub fn add_local(self: &Arc<Self>, files: Vec<PathBuf>) -> Result<(Vec<String>, usize)> {
        self.add(
            files
                .iter()
                .map(|p| local_entry(p))
                .collect::<Result<Vec<_>>>()?,
        )
    }
    pub fn action(self: &Arc<Self>, action: &str, ids: &[String]) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        let active = self.active.lock().unwrap();
        let chosen = |j: &Job| ids.is_empty() || ids.contains(&j.id);
        if action == "remove"
            && s.jobs
                .iter()
                .any(|j| chosen(j) && active.contains_key(&j.id))
        {
            bail!("Pause e aguarde a interrupção das faixas antes de removê-las.");
        }
        if action == "remove" {
            s.jobs.retain(|j| !chosen(j));
        } else {
            for j in s.jobs.iter_mut().filter(|j| chosen(j)) {
                match action {
                    "start"
                        if matches!(
                            j.status,
                            Status::Paused | Status::Failed | Status::Cancelled
                        ) =>
                    {
                        j.status = Status::Queued;
                        j.message = "Na fila".into();
                    }
                    "pause" if j.status.active() || j.status == Status::Queued => {
                        j.status = Status::Paused;
                        j.message = "Pausada".into();
                        if let Some(a) = active.get(&j.id) {
                            a.store(true, Ordering::Relaxed);
                        }
                    }
                    "cancel" if j.status != Status::Completed => {
                        j.status = Status::Cancelled;
                        j.message = "Cancelada".into();
                        if let Some(a) = active.get(&j.id) {
                            a.store(true, Ordering::Relaxed);
                        }
                    }
                    _ => {}
                }
            }
        }
        self.store.save(&s)?;
        drop(active);
        drop(s);
        self.notify();
        self.pump();
        Ok(())
    }
    pub fn move_job(&self, id: &str, delta: isize) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        let i = s
            .jobs
            .iter()
            .position(|j| j.id == id)
            .context("Faixa não encontrada.")?;
        let n = (i as isize + delta).clamp(0, s.jobs.len() as isize - 1) as usize;
        s.jobs.swap(i, n);
        self.store.save(&s)?;
        drop(s);
        self.notify();
        Ok(())
    }
    pub fn job(&self, id: &str) -> Result<Job> {
        self.state
            .lock()
            .unwrap()
            .jobs
            .iter()
            .find(|j| j.id == id)
            .cloned()
            .context("Faixa não encontrada.")
    }
    fn pump(self: &Arc<Self>) {
        if self.closing.load(Ordering::Relaxed) {
            return;
        }
        let mut launches = vec![];
        {
            let mut s = self.state.lock().unwrap();
            let mut active = self.active.lock().unwrap();
            let slots = s.settings.concurrency.saturating_sub(active.len());
            for j in &mut s.jobs {
                if launches.len() >= slots {
                    break;
                }
                if j.status == Status::Queued && !active.contains_key(&j.id) {
                    let cancel = Arc::new(AtomicBool::new(false));
                    active.insert(j.id.clone(), cancel.clone());
                    j.status = if j.entry.local_path.is_some() {
                        Status::Converting
                    } else {
                        Status::Downloading
                    };
                    j.message = "Preparando áudio".into();
                    launches.push((j.clone(), cancel));
                }
            }
            if !launches.is_empty()
                && let Err(e) = self.store.save(&s)
            {
                self.notice(format!("Falha ao salvar a fila: {e}"));
            }
        }
        if !launches.is_empty() {
            self.notify();
        }
        for (job, cancel) in launches {
            let engine = self.clone();
            thread::spawn(move || {
                let result = execute(&engine, &job, cancel.clone());
                {
                    let mut s = engine.state.lock().unwrap();
                    if let Some(j) = s.jobs.iter_mut().find(|j| j.id == job.id) {
                        match result {
                            Ok(path) => {
                                j.bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                                j.output_path = path;
                                j.status = Status::Completed;
                                j.progress = 100.;
                                j.message = "Pronta para ouvir".into();
                                j.completed_at = now();
                                j.speed = 0.;
                                j.eta = 0.;
                            }
                            Err(e) if !cancel.load(Ordering::Relaxed) => {
                                j.status = Status::Failed;
                                j.message = e.to_string();
                                j.logs.push(process::redact(&e.to_string()));
                            }
                            _ => {}
                        }
                    }
                    if let Err(e) = engine.store.save(&s) {
                        engine.notice(format!("Falha ao salvar o resultado: {e}"));
                    }
                }
                engine.active.lock().unwrap().remove(&job.id);
                let notify_completed = engine.state.lock().unwrap().settings.notifications;
                if notify_completed
                    && let Ok(completed) = engine.job(&job.id)
                    && completed.status == Status::Completed
                {
                    engine.notice(format!("Áudio pronto: {}", completed.entry.title));
                }
                engine.notify();
                engine.pump();
            });
        }
    }
    fn progress(&self, id: &str, text: &str) {
        let mut s = self.state.lock().unwrap();
        if let Some(j) = s.jobs.iter_mut().find(|j| j.id == id) {
            if !j.status.active() {
                return;
            }
            if let Some(text) = text.strip_prefix("PA_PROGRESS:") {
                let n: Vec<f64> = text.split('|').map(|n| n.parse().unwrap_or(0.)).collect();
                if n.len() == 5 {
                    let total = if n[1] > 0. { n[1] } else { n[2] };
                    j.downloaded = n[0] as u64;
                    j.speed = n[3];
                    j.eta = n[4];
                    j.progress = if total > 0. {
                        (n[0] / total * 100.).clamp(0., 99.) as f32
                    } else {
                        0.
                    };
                    j.message = "Baixando áudio".into();
                }
            } else if text.starts_with("PA_POST:") {
                j.status = Status::Converting;
                j.message = "Convertendo e organizando".into();
            } else if !text.starts_with("PA_FILE:") && !text.trim().is_empty() {
                j.logs.push(process::redact(text));
                if j.logs.len() > 100 {
                    j.logs.remove(0);
                }
            }
        }
        drop(s);
        self.notify();
    }
    pub fn edit_tags(
        &self,
        id: &str,
        tags: BTreeMap<String, String>,
        cover: Option<PathBuf>,
    ) -> Result<()> {
        let cancel = Arc::new(AtomicBool::new(false));
        let _operation = self.operation(cancel.clone());
        let job = self.job(id)?;
        if self.active.lock().unwrap().contains_key(id) {
            bail!("Pause a faixa antes de editar.");
        }
        let tags: BTreeMap<String, String> = tags
            .into_iter()
            .filter(|(k, _)| {
                ["title", "artist", "album", "genre", "date", "track"].contains(&k.as_str())
            })
            .map(|(k, v)| (k, v.chars().take(1000).collect()))
            .collect();
        let mut saved_cover = cover;
        if let Some(file) = &saved_cover {
            if fs::metadata(file)?.len() > 20 * 1024 * 1024 {
                bail!("Use uma capa de até 20 MB.");
            }
            let dir = self.store.dir.join("covers");
            fs::create_dir_all(&dir)?;
            let target = dir.join(format!(
                "{}.{}",
                crate::model::id(),
                file.extension().unwrap_or_default().to_string_lossy()
            ));
            fs::copy(file, &target)?;
            saved_cover = Some(target);
        }
        if job.status == Status::Completed {
            let temp = tag_file(
                &self.tools,
                &job.output_path,
                &tags,
                saved_cover.as_deref(),
                cancel,
            )?;
            let backup = PathBuf::from(format!(
                "{}.before-tags-{}.bak",
                job.output_path.display(),
                chrono::Utc::now().timestamp_millis()
            ));
            let parent = backup.parent().context("Destino inválido")?;
            unique_copy(
                &job.output_path,
                parent,
                backup.file_name().unwrap().to_str().unwrap(),
            )?;
            fs::rename(temp, &job.output_path)?;
        }
        let mut s = self.state.lock().unwrap();
        let j = s
            .jobs
            .iter_mut()
            .find(|j| j.id == id)
            .context("Faixa removida durante a edição.")?;
        for (k, v) in &tags {
            match k.as_str() {
                "title" => j.entry.title = v.clone(),
                "artist" => j.entry.artist = v.clone(),
                "album" => j.entry.album = v.clone(),
                _ => {}
            }
        }
        j.tags.extend(tags);
        if saved_cover.is_some() {
            j.cover_path = saved_cover;
        }
        self.store.save(&s)?;
        drop(s);
        self.notify();
        Ok(())
    }
    pub fn subscribe(&self, found: &Inspection) -> Result<()> {
        if !found.is_playlist {
            bail!("Use uma playlist ou canal para acompanhar novidades.");
        }
        let mut s = self.state.lock().unwrap();
        if s.subscriptions.iter().any(|x| x.url == found.url) {
            bail!("Essa fonte já está sendo acompanhada.");
        }
        s.subscriptions.push(Subscription {
            id: id(),
            url: found.url.clone(),
            title: found.title.clone(),
            enabled: true,
            seen: found.entries.iter().map(|e| e.url.clone()).collect(),
            checked_at: now(),
            next_at: now(),
            error: String::new(),
        });
        self.store.save(&s)?;
        drop(s);
        self.notify();
        Ok(())
    }
    pub fn subscription_action(&self, id: &str, action: &str) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        if action == "remove" {
            s.subscriptions.retain(|x| x.id != id);
        } else if let Some(sub) = s.subscriptions.iter_mut().find(|x| x.id == id) {
            if action == "toggle" {
                sub.enabled = !sub.enabled;
            } else {
                sub.next_at = now();
            }
        }
        self.store.save(&s)?;
        drop(s);
        self.notify();
        Ok(())
    }
    fn apply_subscription(self: &Arc<Self>, id: &str, found: &Inspection) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        let Some(index) = state
            .subscriptions
            .iter()
            .position(|sub| sub.id == id && sub.enabled)
        else {
            return Ok(());
        };
        let seen = state.subscriptions[index].seen.clone();
        let fresh = found
            .entries
            .iter()
            .filter(|entry| !seen.contains(&entry.url))
            .cloned()
            .collect();
        append_jobs(&mut state, fresh)?;
        let minutes = state.settings.subscription_minutes;
        let sub = &mut state.subscriptions[index];
        sub.seen.extend(
            found
                .entries
                .iter()
                .map(|entry| entry.url.clone())
                .filter(|url| !seen.contains(url)),
        );
        sub.checked_at = now();
        sub.error.clear();
        sub.next_at = (chrono::Utc::now() + chrono::Duration::minutes(minutes as i64)).to_rfc3339();
        self.store.save(&state)?;
        drop(state);
        self.notify();
        self.pump();
        Ok(())
    }
    pub fn start_watcher(self: &Arc<Self>, clipboard: crossbeam_channel::Sender<String>) {
        let weak = Arc::downgrade(self);
        thread::spawn(move || {
            let mut last_clip = String::new();
            let mut board = None;
            loop {
                thread::sleep(Duration::from_secs(1));
                let Some(e) = weak.upgrade() else { break };
                if e.closing.load(Ordering::Relaxed) {
                    break;
                }
                let (settings, subscriptions) = {
                    let s = e.state.lock().unwrap();
                    (s.settings.clone(), s.subscriptions.clone())
                };
                if settings.clipboard {
                    if board.is_none() {
                        board = arboard::Clipboard::new().ok();
                    }
                    if let Some(b) = board.as_mut()
                        && let Ok(text) = b.get_text()
                        && text != last_clip
                    {
                        last_clip = text.clone();
                        if let Ok(u) = url::Url::parse(text.trim()) {
                            let host = u.host_str().unwrap_or("");
                            if [
                                "youtube.com",
                                "www.youtube.com",
                                "music.youtube.com",
                                "youtu.be",
                                "soundcloud.com",
                                "www.soundcloud.com",
                                "vimeo.com",
                            ]
                            .contains(&host)
                                || host.ends_with(".bandcamp.com")
                            {
                                let _ = clipboard.send(text);
                                e.notify();
                            }
                        }
                    }
                }
                for sub in &subscriptions {
                    if !sub.enabled
                        || chrono::DateTime::parse_from_rfc3339(&sub.next_at)
                            .is_ok_and(|d| d > chrono::Utc::now())
                    {
                        continue;
                    }
                    let cancel = Arc::new(AtomicBool::new(false));
                    let result = e.inspect(&sub.url, cancel);
                    if e.closing.load(Ordering::Relaxed) {
                        break;
                    }
                    match result {
                        Ok(found) => {
                            if let Err(err) = e.apply_subscription(&sub.id, &found) {
                                e.notice(err.to_string());
                            }
                        }
                        Err(err) => {
                            let mut state = e.state.lock().unwrap();
                            if let Some(current) =
                                state.subscriptions.iter_mut().find(|x| x.id == sub.id)
                            {
                                current.error = err.to_string();
                                current.next_at = (chrono::Utc::now()
                                    + chrono::Duration::minutes(15))
                                .to_rfc3339();
                            }
                            if let Err(err) = e.store.save(&state) {
                                e.notice(err.to_string());
                            }
                        }
                    }
                    e.notify();
                }
            }
        });
    }
    pub fn shutdown(self: &Arc<Self>) {
        if self.closing.swap(true, Ordering::Relaxed) {
            return;
        }
        for cancel in self.operations.lock().unwrap().iter() {
            cancel.store(true, Ordering::Relaxed);
        }
        if let Err(e) = self.action("pause", &[]) {
            self.notice(e.to_string());
        }
        let started = std::time::Instant::now();
        while (self.active_count() > 0 || self.operation_count.load(Ordering::Relaxed) > 0)
            && started.elapsed() < Duration::from_secs(5)
        {
            thread::sleep(Duration::from_millis(35));
        }
    }
}
struct Operation<'a>(&'a Engine);
impl Drop for Operation<'_> {
    fn drop(&mut self) {
        self.0.operation_count.fetch_sub(1, Ordering::Relaxed);
    }
}

fn execute(engine: &Engine, job: &Job, cancel: Arc<AtomicBool>) -> Result<PathBuf> {
    uuid::Uuid::parse_str(&job.id).context("Identificador de cache inválido.")?;
    let cache = engine.store.dir.join("jobs").join(&job.id);
    fs::create_dir_all(&cache)?;
    let mut source;
    if let Some(local) = &job.entry.local_path {
        let ext = if job.options.format == "original" {
            local
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        } else {
            job.options.format.clone()
        };
        source = cache.join(format!("converted.{ext}"));
        if job.options.format == "original" {
            fs::copy(local, &source)?;
        } else {
            let codec = match ext.as_str() {
                "mp3" => "libmp3lame",
                "m4a" | "aac" => "aac",
                "opus" => "libopus",
                "ogg" => "libvorbis",
                "flac" => "flac",
                "wav" => "pcm_s16le",
                _ => bail!("Formato inválido."),
            };
            let mut args = vec![
                "-nostdin".into(),
                "-hide_banner".into(),
                "-y".into(),
                "-i".into(),
                local.to_string_lossy().into(),
                "-map".into(),
                "0:a:0".into(),
                "-vn".into(),
                "-c:a".into(),
                codec.into(),
            ];
            if ["mp3", "m4a", "aac", "opus"].contains(&ext.as_str()) {
                args.extend([
                    "-b:a".into(),
                    format!(
                        "{}k",
                        if ext == "opus" {
                            job.options.bitrate.min(256)
                        } else {
                            job.options.bitrate
                        }
                    ),
                ]);
            }
            if ext == "ogg" {
                args.extend(["-q:a".into(), "6".into()]);
            }
            args.push(source.to_string_lossy().into());
            process::run(
                &engine.tools.ffmpeg,
                &args,
                cancel.clone(),
                Duration::from_secs(14400),
                |l| engine.progress(&job.id, l),
            )?;
        }
    } else {
        let mut args = engine.tools.base();
        args.extend(
            [
                "--no-playlist",
                "--no-simulate",
                "--newline",
                "--progress",
                "--progress-delta",
                "0.3",
                "--continue",
                "--no-overwrites",
                "--concurrent-fragments",
                "1",
                "--retries",
            ]
            .map(str::to_string),
        );
        args.push(job.options.retries.to_string());
        args.extend(["--fragment-retries".into(),job.options.retries.to_string(),"--retry-sleep".into(),"exp=1:20".into(),"-f".into(),"bestaudio/best".into(),"--ffmpeg-location".into(),engine.tools.ffmpeg.to_string_lossy().into(),"-o".into(),cache.join("audio.%(ext)s").to_string_lossy().into(),"--extract-audio".into(),"--audio-format".into(),match job.options.format.as_str() {"original"=>"best","ogg"=>"vorbis",v=>v}.into(),"--audio-quality".into(),format!("{}K",job.options.bitrate),"--embed-metadata".into(),"--no-embed-info-json".into(),"--progress-template".into(),"download:PA_PROGRESS:%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s".into(),"--progress-template".into(),"postprocess:PA_POST:%(progress.status)s".into(),"--print".into(),"after_move:PA_FILE:%(filepath)j".into()]);
        if job.options.speed_limit > 0 {
            args.extend([
                "--limit-rate".into(),
                format!("{}K", job.options.speed_limit),
            ]);
        }
        if job.options.cover
            && ["mp3", "m4a", "opus", "ogg", "flac", "original"]
                .contains(&job.options.format.as_str())
        {
            args.extend(["--embed-thumbnail", "--convert-thumbnails", "jpg"].map(str::to_string));
        }
        args.extend(["--".into(), job.entry.url.clone()]);
        let output = process::run(
            &engine.tools.ytdlp,
            &args,
            cancel.clone(),
            Duration::from_secs(14400),
            |l| engine.progress(&job.id, l),
        )?;
        source = serde_json::from_str::<PathBuf>(
            output
                .lines()
                .rev()
                .find_map(|l| l.strip_prefix("PA_FILE:"))
                .context("O download terminou sem informar um arquivo de áudio.")?,
        )?;
        if source.parent().map(fs::canonicalize).transpose()? != Some(fs::canonicalize(&cache)?) {
            bail!("O conversor retornou um caminho inesperado.");
        }
    }
    if cancel.load(Ordering::Relaxed) {
        bail!("Operação interrompida.");
    }
    if fs::metadata(&source)?.len() == 0 {
        bail!("O arquivo de saída está vazio.");
    }
    let mut tags = BTreeMap::from([
        ("title".into(), job.entry.title.clone()),
        ("artist".into(), job.entry.artist.clone()),
        ("album".into(), job.entry.album.clone()),
    ]);
    if job.entry.index > 0 {
        tags.insert("track".into(), job.entry.index.to_string());
    }
    tags.extend(job.tags.clone());
    source = tag_file(
        &engine.tools,
        &source,
        &tags,
        job.cover_path.as_deref(),
        cancel.clone(),
    )?;
    if cancel.load(Ordering::Relaxed) {
        bail!("Operação interrompida.");
    }
    let destination = if job.options.playlist_folders && !job.entry.playlist.is_empty() {
        job.options.output_dir.join(safe_name(&job.entry.playlist))
    } else {
        job.options.output_dir.clone()
    };
    let base = if job.options.naming == "artist-title" && !job.entry.artist.is_empty() {
        format!("{} - {}", job.entry.artist, job.entry.title)
    } else {
        job.entry.title.clone()
    };
    let prefix = if job.entry.index > 0
        && (job.options.naming == "index-title"
            || (job.options.numbering && !job.entry.playlist.is_empty()))
    {
        format!("{:03} - ", job.entry.index)
    } else {
        String::new()
    };
    let name = format!(
        "{}.{}",
        safe_name(&(prefix + &base)),
        source.extension().unwrap_or_default().to_string_lossy()
    );
    let target = unique_copy(&source, &destination, &name)?;
    // This cache path is constrained to a generated UUID beneath the application's jobs directory.
    if let Err(error) = fs::remove_dir_all(&cache) {
        engine.notice(format!(
            "A música foi salva. O cache foi preservado porque sua limpeza falhou: {error}"
        ));
    }
    Ok(target)
}
pub fn tag_file(
    tools: &Tools,
    source: &Path,
    tags: &BTreeMap<String, String>,
    cover: Option<&Path>,
    cancel: Arc<AtomicBool>,
) -> Result<PathBuf> {
    let ext = source
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if cover.is_some() && !["mp3", "m4a", "flac"].contains(&ext.as_str()) {
        bail!("Capa personalizada disponível para MP3, M4A e FLAC.");
    }
    let target = source
        .parent()
        .context("Arquivo inválido.")?
        .join(format!("{}.{}", id(), ext));
    let mut args = vec![
        "-nostdin".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-i".into(),
        source.to_string_lossy().into(),
    ];
    if let Some(c) = cover {
        args.extend(["-i".into(), c.to_string_lossy().into()]);
    }
    args.extend(["-map", "0:a:0"].map(str::to_string));
    if cover.is_some() {
        args.extend(
            [
                "-map",
                "1:v:0",
                "-c:v",
                "mjpeg",
                "-disposition:v:0",
                "attached_pic",
            ]
            .map(str::to_string),
        );
    } else if ["mp3", "m4a", "flac"].contains(&ext.as_str()) {
        args.extend(["-map", "0:v?", "-c:v", "copy"].map(str::to_string));
    }
    args.extend(["-c:a", "copy"].map(str::to_string));
    for (key, value) in tags {
        args.extend(["-metadata".into(), format!("{key}={value}")]);
    }
    if ext == "mp3" {
        args.extend(["-id3v2_version", "3"].map(str::to_string));
    }
    args.push(target.to_string_lossy().into());
    if let Err(e) = process::run(
        &tools.ffmpeg,
        &args,
        cancel,
        Duration::from_secs(300),
        |_| {},
    ) {
        let _ = fs::remove_file(&target);
        return Err(e);
    }
    Ok(target)
}

fn append_jobs(s: &mut State, entries: Vec<Entry>) -> Result<(Vec<String>, usize)> {
    for entry in &entries {
        if let Some(path) = &entry.local_path {
            local_entry(path)?;
        } else {
            http_url(&entry.url)?;
        }
    }
    let settings = s.settings.clone();
    settings.validate()?;
    let mut ids = vec![];
    let mut skipped = 0;
    let mut existing: HashSet<String> = s
        .jobs
        .iter()
        .filter(|j| {
            matches!(
                j.status,
                Status::Queued | Status::Downloading | Status::Converting | Status::Paused
            ) || (j.status == Status::Completed && j.output_path.is_file())
        })
        .map(|j| j.key.clone())
        .collect();
    for entry in entries {
        let key = entry_key(&entry, &settings.format);
        if !existing.insert(key.clone()) {
            skipped += 1;
            continue;
        }
        let id = id();
        ids.push(id.clone());
        s.jobs.push(Job {
            entry,
            id,
            key,
            options: settings.clone(),
            status: if settings.auto_start {
                Status::Queued
            } else {
                Status::Paused
            },
            message: "Pronta para começar".into(),
            created_at: now(),
            ..Default::default()
        });
    }
    Ok((ids, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removed_or_paused_sources_cannot_enqueue_late_results() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::new(dir.path().join("state"), Tools::from_dir(dir.path())).unwrap();
        let entry = |n| Entry {
            url: format!("https://example.com/{n}"),
            title: format!("Faixa {n}"),
            ..Default::default()
        };
        let mut found = Inspection {
            id: crate::model::id(),
            url: "https://example.com/list".into(),
            title: "Lista".into(),
            is_playlist: true,
            is_search: false,
            entries: vec![entry(1)],
        };
        engine.subscribe(&found).unwrap();
        let id = engine.snapshot().subscriptions[0].id.clone();
        found.entries.push(entry(2));
        engine.apply_subscription(&id, &found).unwrap();
        assert_eq!(engine.snapshot().jobs.len(), 1);
        engine.subscription_action(&id, "toggle").unwrap();
        found.entries.push(entry(3));
        engine.apply_subscription(&id, &found).unwrap();
        assert_eq!(engine.snapshot().jobs.len(), 1);
        engine.subscription_action(&id, "remove").unwrap();
        engine.apply_subscription(&id, &found).unwrap();
        assert_eq!(engine.snapshot().jobs.len(), 1);
        engine.shutdown();
    }
}
