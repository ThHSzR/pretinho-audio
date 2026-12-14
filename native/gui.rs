use eframe::egui::{self, Align, Color32, FontId, Layout, RichText, Stroke, Vec2};
use pretinho_audio::{discovery, engine::Engine, export, model::*, thumbnail};
use rodio::Source;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const ACCENT: Color32 = Color32::from_rgb(182, 236, 130);
const MUTED: Color32 = Color32::from_rgb(142, 150, 156);
const BG: Color32 = Color32::from_rgb(17, 19, 22);
const PANEL: Color32 = Color32::from_rgb(25, 28, 32);
const LINE: Color32 = Color32::from_rgb(43, 47, 52);
const ERROR: Color32 = Color32::from_rgb(245, 147, 143);

#[derive(Clone, Copy, PartialEq)]
enum View {
    Queue,
    Library,
    Subscriptions,
    Settings,
    About,
}
enum Event {
    Inspected(u64, Result<Inspection, String>),
    InspectionDone(u64),
    Thumbnail(u64, String, Option<egui::ColorImage>),
    TagsDone(Result<(), String>),
    Diagnostics(Vec<(String, Result<String, String>)>),
}
struct Found {
    value: Inspection,
    selected: HashSet<usize>,
    subscribe: bool,
}
struct Edit {
    id: String,
    tags: BTreeMap<String, String>,
    cover: Option<PathBuf>,
    busy: bool,
}
struct Player {
    _device: rodio::MixerDeviceSink,
    player: rodio::Player,
    title: String,
    artist: String,
    duration: f64,
}
enum ThumbnailState {
    Loading,
    Ready(egui::TextureHandle),
    Unavailable,
}

pub struct App {
    ctx: egui::Context,
    engine: Arc<Engine>,
    state: State,
    seen: u64,
    view: View,
    draft: Settings,
    selected: HashSet<String>,
    filter: u8,
    query: String,
    sort: u8,
    url: String,
    link_open: bool,
    analysis_busy: bool,
    generation: u64,
    analysis_cancel: Arc<AtomicBool>,
    discovery_error: Option<String>,
    searching_youtube: bool,
    bulk_input: bool,
    focus_search: bool,
    thumbnails: HashMap<String, ThumbnailState>,
    clipboard_reader: fn() -> Result<String, String>,
    found: Vec<Found>,
    result_search: String,
    edit: Option<Edit>,
    logs: Option<(String, String)>,
    remove: Option<Vec<String>>,
    remove_sub: Option<String>,
    tx: crossbeam_channel::Sender<Event>,
    rx: crossbeam_channel::Receiver<Event>,
    clipboard: crossbeam_channel::Receiver<String>,
    messages: Vec<(Instant, String, bool)>,
    diagnostics: Vec<(String, Result<String, String>)>,
    diagnostics_busy: bool,
    tray: Option<tray_icon::TrayIcon>,
    quitting: Arc<AtomicBool>,
    player: Option<Player>,
    volume: f32,
    smoke: Option<PathBuf>,
    smoke_frame: u32,
    smoke_started: Instant,
    smoke_requested: bool,
}
impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        engine: Arc<Engine>,
        smoke: Option<PathBuf>,
    ) -> Self {
        let ctx = cc.egui_ctx.clone();
        engine.set_wake(move || ctx.request_repaint());
        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(10., 10.);
        style.spacing.button_padding = Vec2::new(12., 8.);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(13.));
        style
            .text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(11.));
        cc.egui_ctx.set_style_of(egui::Theme::Dark, style.clone());
        cc.egui_ctx.set_style_of(egui::Theme::Light, style);
        let state = engine.snapshot();
        let draft = state.settings.clone();
        let (tx, rx) = crossbeam_channel::unbounded();
        let (clip_tx, clipboard) = crossbeam_channel::unbounded();
        if !cfg!(test) {
            engine.start_watcher(clip_tx);
        }
        let quitting = Arc::new(AtomicBool::new(false));
        #[cfg(not(test))]
        let tray = create_tray(&cc.egui_ctx, engine.clone(), quitting.clone())
            .map_err(|e| engine.notice(format!("Bandeja indisponível: {e}")))
            .ok();
        #[cfg(test)]
        let tray = None;
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            engine,
            state,
            seen: 0,
            view: View::Queue,
            draft,
            selected: HashSet::new(),
            filter: 0,
            query: String::new(),
            sort: 0,
            url: String::new(),
            link_open: false,
            analysis_busy: false,
            generation: 0,
            analysis_cancel: Arc::new(AtomicBool::new(false)),
            discovery_error: None,
            searching_youtube: false,
            bulk_input: false,
            focus_search: false,
            thumbnails: HashMap::new(),
            clipboard_reader: read_clipboard,
            found: vec![],
            result_search: String::new(),
            edit: None,
            logs: None,
            remove: None,
            remove_sub: None,
            tx,
            rx,
            clipboard,
            messages: vec![],
            diagnostics: vec![],
            diagnostics_busy: false,
            tray,
            quitting,
            player: None,
            volume: 0.7,
            smoke,
            smoke_frame: 0,
            smoke_started: Instant::now(),
            smoke_requested: false,
        };
        if !app.engine.store.warning.is_empty() {
            app.message(app.engine.store.warning.clone(), true);
        }
        if app.smoke.is_some()
            && let Ok(query) = std::env::var("PRETINHO_TEST_QUERY")
        {
            app.url = query;
            app.analyze();
        }
        app
    }
    fn message(&mut self, text: impl Into<String>, error: bool) {
        self.messages.push((Instant::now(), text.into(), error));
        if self.messages.len() > 5 {
            self.messages.remove(0);
        }
    }
    fn result<T>(&mut self, r: anyhow::Result<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.message(e.to_string(), true);
                None
            }
        }
    }
    fn refresh(&mut self) {
        let n = self.engine.version.load(Ordering::Relaxed);
        if n != self.seen {
            self.state = self.engine.snapshot();
            self.seen = n;
            self.selected
                .retain(|id| self.state.jobs.iter().any(|j| &j.id == id));
        }
    }
    fn set_view(&mut self, v: View) {
        self.view = v;
        if v == View::Settings {
            self.draft = self.state.settings.clone();
        }
        if v == View::About && self.diagnostics.is_empty() && !self.diagnostics_busy {
            self.check_tools();
        }
    }
    fn check_tools(&mut self) {
        self.diagnostics_busy = true;
        let tx = self.tx.clone();
        let e = self.engine.clone();
        thread::spawn(move || {
            let result = e.tools.diagnostics();
            let _ = tx.send(Event::Diagnostics(result));
            e.notice("Diagnóstico concluído.");
        });
    }
    fn events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Inspected(g, r) if g == self.generation => match r {
                    Ok(v) => {
                        self.searching_youtube = v.is_search;
                        let selected = if v.is_search {
                            HashSet::new()
                        } else {
                            (0..v.entries.len()).collect()
                        };
                        if v.is_search && !cfg!(test) {
                            self.load_thumbnails(ctx, &v);
                        }
                        self.found.push(Found {
                            value: v,
                            selected,
                            subscribe: false,
                        });
                    }
                    Err(e) => self.discovery_error = Some(e),
                },
                Event::InspectionDone(g) if g == self.generation => {
                    self.analysis_busy = false;
                }
                Event::Thumbnail(g, url, image) if g == self.generation => {
                    let texture = image
                        .map(|image| {
                            ThumbnailState::Ready(ctx.load_texture(
                                format!("search-{g}-{url}"),
                                image,
                                egui::TextureOptions::LINEAR,
                            ))
                        })
                        .unwrap_or(ThumbnailState::Unavailable);
                    self.thumbnails.insert(url, texture);
                }
                Event::TagsDone(r) => {
                    if let Some(edit) = &mut self.edit {
                        edit.busy = false;
                    }
                    match r {
                        Ok(()) => {
                            self.edit = None;
                            self.message("Informações salvas. O arquivo anterior foi preservado em backup, quando aplicável.",false)
                        }
                        Err(e) => self.message(e, true),
                    }
                }
                Event::Diagnostics(v) => {
                    self.diagnostics = v;
                    self.diagnostics_busy = false;
                }
                _ => {}
            }
        }
        while let Ok(text) = self.engine.notices.try_recv() {
            self.message(text, false);
        }
        while let Ok(text) = self.clipboard.try_recv() {
            if !self.link_open && self.edit.is_none() {
                self.open_link(text);
            } else {
                self.message(
                    "Novo link copiado. Cole-o na inclusão quando terminar.",
                    false,
                );
            }
        }
    }
    fn open_link(&mut self, text: String) {
        self.stop_analysis();
        self.bulk_input = text.lines().count() > 1;
        self.url = text;
        self.link_open = true;
        self.found.clear();
        self.result_search.clear();
        self.discovery_error = None;
        self.thumbnails.clear();
    }
    fn stop_analysis(&mut self) {
        self.analysis_cancel.store(true, Ordering::Relaxed);
        self.generation += 1;
        self.analysis_busy = false;
    }
    fn paste_link(&mut self) {
        let text = match (self.clipboard_reader)() {
            Ok(text) => text,
            Err(_) => {
                self.message(
                    "Não foi possível ler um texto da área de transferência.",
                    true,
                );
                return;
            }
        };
        match discovery::parse_input(&text) {
            Ok(discovery::Input::Links(_)) => {
                self.open_link(text.trim().to_string());
                self.analyze();
            }
            _ => self.message(
                "Copie um link de vídeo, playlist ou canal e clique em Colar link.",
                true,
            ),
        }
    }
    fn load_thumbnails(&mut self, ctx: &egui::Context, found: &Inspection) {
        let urls: Vec<_> = found
            .entries
            .iter()
            .map(|entry| entry.thumbnail.clone())
            .filter(|url| !url.is_empty())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        for url in &urls {
            self.thumbnails.insert(url.clone(), ThumbnailState::Loading);
        }
        let generation = self.generation;
        for batch in urls.chunks(5) {
            let batch = batch.to_vec();
            let cancel = self.analysis_cancel.clone();
            let engine = self.engine.clone();
            let tx = self.tx.clone();
            let ctx = ctx.clone();
            thread::spawn(move || {
                for url in batch {
                    if cancel.load(Ordering::Relaxed) || engine.closing.load(Ordering::Relaxed) {
                        break;
                    }
                    let image = thumbnail::load(&url).ok();
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let _ = tx.send(Event::Thumbnail(generation, url, image));
                    ctx.request_repaint();
                }
            });
        }
    }
    fn analyze(&mut self) {
        self.stop_analysis();
        self.link_open = true;
        self.found.clear();
        self.thumbnails.clear();
        self.discovery_error = None;
        self.result_search.clear();
        let input = match discovery::parse_input(&self.url) {
            Ok(input) => input,
            Err(error) => {
                self.discovery_error = Some(error.to_string());
                return;
            }
        };
        self.searching_youtube = matches!(input, discovery::Input::Search(_));
        self.analysis_cancel = Arc::new(AtomicBool::new(false));
        self.analysis_busy = true;
        let generation = self.generation;
        let cancel = self.analysis_cancel.clone();
        let e = self.engine.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let searching_youtube = self.searching_youtube;
        thread::spawn(move || {
            let requests = match input {
                discovery::Input::Links(urls) => urls,
                discovery::Input::Search(query) => vec![query],
            };
            for request in requests {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let found = if searching_youtube {
                    e.search_youtube(&request, cancel.clone())
                } else {
                    e.inspect(&request, cancel.clone())
                }
                .map_err(|e| e.to_string());
                let _ = tx.send(Event::Inspected(generation, found));
                ctx.request_repaint();
            }
            let _ = tx.send(Event::InspectionDone(generation));
            ctx.request_repaint();
        });
    }
    fn add_found(&mut self) {
        let mut entries = vec![];
        for found in &self.found {
            for (index, entry) in found.value.entries.iter().enumerate() {
                if found.selected.contains(&index) {
                    entries.push(entry.clone());
                }
            }
        }
        if entries.is_empty() {
            self.message("Selecione ao menos uma faixa.", true);
            return;
        }
        if let Some((ids, skipped)) = self.result(self.engine.add(entries)) {
            for f in &self.found {
                if f.subscribe
                    && let Err(e) = self.engine.subscribe(&f.value)
                {
                    self.engine.notice(e.to_string());
                }
            }
            self.link_open = false;
            self.stop_analysis();
            self.selected = ids.iter().cloned().collect();
            self.thumbnails.clear();
            self.view = View::Queue;
            self.message(
                format!(
                    "{} faixa(s) adicionada(s); {skipped} duplicada(s) ignorada(s).",
                    ids.len()
                ),
                false,
            );
        }
    }
    fn pick_local(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter(
                "Áudio e vídeo",
                &[
                    "mp3", "mp4", "m4a", "aac", "wav", "flac", "ogg", "opus", "webm", "mkv", "mov",
                    "wma", "aiff", "m4v",
                ],
            )
            .pick_files()
            && let Some((ids, skipped)) = self.result(self.engine.add_local(files))
        {
            self.message(
                format!(
                    "{} arquivo(s) adicionado(s); {skipped} duplicado(s).",
                    ids.len()
                ),
                false,
            );
        }
    }
    fn choose_output(&mut self) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_directory(&self.state.settings.output_dir)
            .pick_folder()
        {
            let mut s = self.state.settings.clone();
            s.output_dir = dir;
            self.result(self.engine.configure(s));
        }
    }
    fn import_links(&mut self) {
        if let Some(file) = rfd::FileDialog::new()
            .add_filter("Lista de links", &["txt", "csv"])
            .pick_file()
        {
            let r = (|| -> anyhow::Result<String> {
                if fs::metadata(&file)?.len() > 2 * 1024 * 1024 {
                    anyhow::bail!("Use uma lista de até 2 MB.");
                }
                let text = fs::read_to_string(file)?;
                let re = regex::Regex::new(r#"https?://[^\s\";<>]+"#)?;
                Ok(re
                    .find_iter(&text)
                    .map(|m| m.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"))
            })();
            if let Some(text) = self.result(r) {
                self.open_link(text);
            }
        }
    }
    fn export(&mut self, m3u: bool) {
        let jobs: Vec<Job> = self
            .state
            .jobs
            .iter()
            .filter(|j| {
                if m3u {
                    j.status == Status::Completed
                } else {
                    self.selected.is_empty() || self.selected.contains(&j.id)
                }
            })
            .cloned()
            .collect();
        if jobs.is_empty() {
            self.message("Nenhuma faixa disponível para exportar.", true);
            return;
        }
        let ext = if m3u { "m3u8" } else { "csv" };
        if let Some(file) = rfd::FileDialog::new()
            .set_file_name(format!("Pretinho Audio.{ext}"))
            .add_filter("Playlist / lista", &[ext])
            .save_file()
            && self
                .result(
                    fs::write(
                        file,
                        if m3u {
                            export::m3u(&jobs)
                        } else {
                            export::csv(&jobs)
                        },
                    )
                    .map_err(Into::into),
                )
                .is_some()
        {
            self.message("Arquivo exportado.", false);
        }
    }
    fn play(&mut self, j: &Job) {
        let result = (|| -> anyhow::Result<Player> {
            let device = rodio::DeviceSinkBuilder::open_default_sink()?;
            let player = rodio::Player::connect_new(device.mixer());
            let source = rodio::Decoder::try_from(fs::File::open(&j.output_path)?)?;
            player.set_volume(self.volume);
            let duration = if j.entry.duration > 0. {
                j.entry.duration
            } else {
                source
                    .total_duration()
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.)
            };
            player.append(source);
            Ok(Player {
                _device: device,
                player,
                title: j.entry.title.clone(),
                artist: j.entry.artist.clone(),
                duration,
            })
        })();
        if let Some(p) = self.result(result) {
            self.player = Some(p);
        }
    }
    fn job_action(&mut self, job: &Job, action: &str) {
        match action {
            "listen" => self.play(job),
            "edit" => {
                if job.status.active() {
                    self.message("Pause a faixa para editar.", true);
                } else {
                    let mut tags = job.tags.clone();
                    for (k, v) in [
                        ("title", &job.entry.title),
                        ("artist", &job.entry.artist),
                        ("album", &job.entry.album),
                    ] {
                        tags.entry(k.into()).or_insert_with(|| v.clone());
                    }
                    tags.entry("track".into()).or_insert_with(|| {
                        if job.entry.index > 0 {
                            job.entry.index.to_string()
                        } else {
                            String::new()
                        }
                    });
                    self.edit = Some(Edit {
                        id: job.id.clone(),
                        tags,
                        cover: None,
                        busy: false,
                    });
                }
            }
            "reveal" => {
                if let Some(parent) = job.output_path.parent() {
                    self.result(open::that(parent).map_err(Into::into));
                }
            }
            "source" => {
                if let Some(url) = self.result(http_url(&job.entry.url)) {
                    self.result(open::that(url).map_err(Into::into));
                }
            }
            "logs" => {
                self.logs = Some((
                    job.entry.title.clone(),
                    format!(
                        "{}\n\n{}\n\n{}",
                        job.message,
                        job.logs.join("\n"),
                        job.output_path.display()
                    ),
                ));
            }
            "up" => {
                self.result(self.engine.move_job(&job.id, -1));
            }
            "down" => {
                self.result(self.engine.move_job(&job.id, 1));
            }
            "remove" => self.remove = Some(vec![job.id.clone()]),
            _ => {
                self.result(self.engine.action(action, std::slice::from_ref(&job.id)));
            }
        }
    }
    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("navigation")
            .exact_width(190.)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(if ctx.style().visuals.dark_mode {
                        Color32::from_rgb(21, 23, 26)
                    } else {
                        Color32::from_rgb(248, 248, 242)
                    })
                    .inner_margin(18),
            )
            .show(ctx, |ui| {
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    waveform(ui);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("pretinho").size(24.).strong());
                        small(ui, "A U D I O");
                    });
                });
                ui.add_space(36.);
                for (view, label) in [
                    (View::Queue, "Fila de downloads"),
                    (View::Library, "Minha biblioteca"),
                    (View::Subscriptions, "Acompanhamentos"),
                ] {
                    let active = self.view == view;
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).color(if active {
                                ACCENT
                            } else {
                                muted_color(ui)
                            }))
                            .fill(if active {
                                Color32::from_rgb(32, 42, 28)
                            } else {
                                Color32::TRANSPARENT
                            })
                            .min_size(Vec2::new(152., 40.)),
                        )
                        .clicked()
                    {
                        self.set_view(view);
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    small(ui, "Processamento local");
                    ui.add_space(12.);
                    if ui
                        .add_sized(
                            [152., 34.],
                            egui::Button::new("Sobre o Pretinho")
                                .selected(self.view == View::About),
                        )
                        .clicked()
                    {
                        self.set_view(View::About);
                    }
                    if ui
                        .add_sized(
                            [152., 34.],
                            egui::Button::new("Preferências").selected(self.view == View::Settings),
                        )
                        .clicked()
                    {
                        self.set_view(View::Settings);
                    }
                });
            });
    }

    fn header(&mut self, ui: &mut egui::Ui, title: &str, subtitle: &str) {
        ui.label(RichText::new(title).size(29.).strong());
        ui.label(RichText::new(subtitle).size(12.).color(muted_color(ui)));
        ui.add_space(16.);
    }
    fn search_bar(&mut self, ui: &mut egui::Ui) {
        let caption = ui.label(RichText::new("Link ou nome da música").size(12.));
        ui.horizontal(|ui| {
            let response = ui
                .add_sized(
                    [(ui.available_width() - 220.).max(180.), 36.],
                    egui::TextEdit::singleline(&mut self.url)
                        .hint_text("Cole um link ou pesquise no YouTube…"),
                )
                .labelled_by(caption.id);
            if self.focus_search {
                response.request_focus();
                self.focus_search = false;
            }
            if response.changed() {
                self.stop_analysis();
                self.found.clear();
                self.thumbnails.clear();
                self.discovery_error = None;
            }
            let enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let submit = ui
                .add_enabled(
                    !self.analysis_busy && !self.url.trim().is_empty(),
                    egui::Button::new(RichText::new("Buscar").color(Color32::BLACK))
                        .fill(ACCENT)
                        .min_size(Vec2::new(82., 36.)),
                )
                .clicked();
            if submit || (enter && !self.analysis_busy) {
                self.analyze();
            }
            if ui
                .add_sized([108., 36.], egui::Button::new("Colar link"))
                .on_hover_text("Ler o link copiado e buscar as faixas")
                .clicked()
            {
                self.paste_link();
            }
        });
    }
    fn destination(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(if ui.visuals().dark_mode {
                Color32::from_rgb(24, 30, 23)
            } else {
                Color32::from_rgb(232, 242, 222)
            })
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(62, 79, 47)))
            .corner_radius(7)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(RichText::new("Escolher pasta").color(accent_text(ui)))
                            .clicked()
                        {
                            self.choose_output();
                        }
                        let path = self.state.settings.output_dir.display().to_string();
                        ui.add(egui::Label::new(RichText::new(path).size(12.)).truncate())
                            .on_hover_text(self.state.settings.output_dir.display().to_string());
                        ui.label(
                            RichText::new("Salvar músicas em")
                                .size(11.)
                                .color(muted_color(ui)),
                        );
                    });
                });
            });
        ui.add_space(15.);
    }
    fn queue(&mut self, ui: &mut egui::Ui) {
        self.header(
            ui,
            "Suas músicas",
            "Pesquise, escolha e baixe para sua biblioteca.",
        );
        if !(self.link_open && self.bulk_input) {
            card(ui, |ui| {
                self.search_bar(ui);
            });
        }
        ui.add_space(10.);
        self.destination(ui);
        if self.link_open {
            self.discovery_results(ui);
            return;
        }
        let ready = self
            .state
            .jobs
            .iter()
            .filter(|job| matches!(job.status, Status::Paused | Status::Queued))
            .count();
        let active = self
            .state
            .jobs
            .iter()
            .filter(|job| job.status.active())
            .count();
        let done = self
            .state
            .jobs
            .iter()
            .filter(|job| job.status == Status::Completed)
            .count();
        ui.horizontal(|ui| {
            small(
                ui,
                &format!("{ready} na fila  ·  {active} em andamento  ·  {done} concluídas"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("Mais opções", |ui| {
                    if ui.button("Adicionar arquivos locais").clicked() {
                        self.pick_local();
                        ui.close();
                    }
                    if ui.button("Adicionar vários links").clicked() {
                        self.open_link(String::new());
                        self.bulk_input = true;
                        ui.close();
                    }
                    if ui.button("Importar links TXT/CSV").clicked() {
                        self.import_links();
                        ui.close();
                    }
                    if ui.button("Exportar CSV").clicked() {
                        self.export(false);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Formato e qualidade").clicked() {
                        self.set_view(View::Settings);
                        ui.close();
                    }
                    if !self.state.jobs.is_empty() {
                        ui.separator();
                        ui.label("Mostrar na fila");
                        for (index, label) in ["Todas", "Em andamento", "Concluídas", "Com erro"]
                            .iter()
                            .enumerate()
                        {
                            if ui
                                .selectable_value(&mut self.filter, index as u8, *label)
                                .clicked()
                            {
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui.button("Selecionar todas as faixas").clicked() {
                            self.selected =
                                self.state.jobs.iter().map(|job| job.id.clone()).collect();
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                !self.selected.is_empty(),
                                egui::Button::new("Limpar seleção"),
                            )
                            .clicked()
                        {
                            self.selected.clear();
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                !self.selected.is_empty(),
                                egui::Button::new("Remover selecionadas da lista"),
                            )
                            .clicked()
                        {
                            self.remove = Some(self.selected.iter().cloned().collect());
                            ui.close();
                        }
                    }
                });
                small(
                    ui,
                    &format!(
                        "{} · {} kbps",
                        self.state.settings.format.to_uppercase(),
                        self.state.settings.bitrate
                    ),
                );
            });
        });
        if self.filter != 0 {
            ui.horizontal(|ui| {
                small(
                    ui,
                    &format!(
                        "Filtro: {}",
                        ["Todas", "Em andamento", "Concluídas", "Com erro"][self.filter as usize]
                    ),
                );
                if ui.small_button("Mostrar todas").clicked() {
                    self.filter = 0;
                }
            });
        }
        ui.add_space(5.);
        ui.separator();
        let indices = self
            .state
            .jobs
            .iter()
            .enumerate()
            .filter(|(_, job)| match self.filter {
                1 => job.status.active() || job.status == Status::Queued,
                2 => job.status == Status::Completed,
                3 => job.status == Status::Failed,
                _ => true,
            })
            .map(|(index, _)| index)
            .collect();
        self.rows(ui, indices, false);
        if !self.state.jobs.is_empty() {
            ui.separator();
            let scope: Vec<_> = self
                .state
                .jobs
                .iter()
                .filter(|job| self.selected.is_empty() || self.selected.contains(&job.id))
                .collect();
            let running = scope
                .iter()
                .any(|job| job.status.active() || job.status == Status::Queued);
            let actionable = scope.iter().any(|job| job.status != Status::Completed);
            ui.horizontal(|ui| {
                if !self.selected.is_empty() {
                    small(ui, &format!("{} selecionada(s)", self.selected.len()));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if actionable {
                        let label = match (running, self.selected.is_empty()) {
                            (true, true) => "Pausar fila",
                            (true, false) => "Pausar selecionadas",
                            (false, true) => "Baixar fila",
                            (false, false) => "Baixar selecionadas",
                        };
                        if primary(ui, label).clicked() {
                            self.result(self.engine.action(
                                if running { "pause" } else { "start" },
                                &self.selected.iter().cloned().collect::<Vec<_>>(),
                            ));
                        }
                    }
                });
            });
        }
    }

    fn rows(&mut self, ui: &mut egui::Ui, indices: Vec<usize>, library: bool) {
        if indices.is_empty() {
            let h = (ui.available_height() - 66.).max(180.);
            ui.allocate_ui(Vec2::new(ui.available_width(), h), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((h - 160.).max(0.) / 2.);
                    vinyl(ui);
                    ui.label(
                        RichText::new(if library {
                            "Seu acervo começa na fila."
                        } else {
                            "Sua próxima favorita começa aqui."
                        })
                        .size(20.)
                        .strong(),
                    );
                    ui.label(
                        RichText::new(if library {
                            "As faixas concluídas aparecem aqui."
                        } else {
                            "Use a busca acima ou arraste arquivos para a janela."
                        })
                        .color(muted_color(ui)),
                    );
                });
            });
            return;
        }
        let max = (ui.available_height() - 65.).max(100.);
        egui::ScrollArea::vertical()
            .id_salt(if library {
                "library-rows"
            } else {
                "queue-rows"
            })
            .max_height(max)
            .auto_shrink([false, false])
            .show_rows(ui, 74., indices.len(), |ui, range| {
                for row in range {
                    let j = self.state.jobs[indices[row]].clone();
                    egui::Frame::new()
                        .fill(if self.selected.contains(&j.id) {
                            if ui.visuals().dark_mode {
                                Color32::from_rgb(31, 38, 28)
                            } else {
                                Color32::from_rgb(232, 242, 222)
                            }
                        } else {
                            panel_color(ui)
                        })
                        .corner_radius(4)
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if !library {
                                    let mut selected = self.selected.contains(&j.id);
                                    if ui.checkbox(&mut selected, "").changed() {
                                        if selected {
                                            self.selected.insert(j.id.clone());
                                        } else {
                                            self.selected.remove(&j.id);
                                        }
                                    }
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.menu_button("Mais", |ui| {
                                        for (a, label) in [
                                            ("edit", "Editar tags e capa"),
                                            ("reveal", "Abrir pasta do arquivo"),
                                            ("logs", "Ver detalhes"),
                                            ("source", "Abrir origem"),
                                            ("up", "Mover para cima"),
                                            ("down", "Mover para baixo"),
                                            ("cancel", "Cancelar download"),
                                            ("remove", "Remover da lista"),
                                        ] {
                                            if (a == "reveal" && j.status != Status::Completed)
                                                || (a == "cancel" && j.status == Status::Completed)
                                            {
                                                continue;
                                            }
                                            if ui.button(label).clicked() {
                                                self.job_action(&j, a);
                                                ui.close();
                                            }
                                        }
                                    });
                                    let action = if j.status == Status::Completed {
                                        "listen"
                                    } else if j.status.active() || j.status == Status::Queued {
                                        "pause"
                                    } else {
                                        "start"
                                    };
                                    if ui
                                        .button(match action {
                                            "pause" => "Pausar",
                                            "listen" => "Ouvir",
                                            _ => "Baixar",
                                        })
                                        .clicked()
                                    {
                                        self.job_action(&j, action);
                                    }
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(110., 48.),
                                        Layout::top_down(Align::LEFT),
                                        |ui| {
                                            ui.label(
                                                RichText::new(j.status.label()).size(11.).color(
                                                    if j.status == Status::Completed {
                                                        accent_text(ui)
                                                    } else if j.status == Status::Failed {
                                                        error_text(ui)
                                                    } else {
                                                        muted_color(ui)
                                                    },
                                                ),
                                            );
                                            if j.status.active() {
                                                ui.add(
                                                    egui::ProgressBar::new(j.progress / 100.)
                                                        .desired_width(100.)
                                                        .show_percentage(),
                                                );
                                            } else if j.status == Status::Failed
                                                && ui.small_button("Ver erro").clicked()
                                            {
                                                self.job_action(&j, "logs");
                                            }
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(50., 48.),
                                        Layout::top_down(Align::LEFT),
                                        |ui| {
                                            ui.label(
                                                RichText::new(j.options.format.to_uppercase())
                                                    .size(10.),
                                            );
                                            small(
                                                ui,
                                                &if j.bytes > 0 {
                                                    size(j.bytes)
                                                } else {
                                                    format!("{}k", j.options.bitrate)
                                                },
                                            );
                                        },
                                    );
                                    let width = ui.available_width();
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(width.max(70.), 48.),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            art(ui, &j.entry.title);
                                            ui.vertical(|ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&j.entry.title).strong(),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(&j.entry.title);
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(
                                                            if j.entry.artist.is_empty() {
                                                                &j.entry.source
                                                            } else {
                                                                &j.entry.artist
                                                            },
                                                        )
                                                        .size(11.)
                                                        .color(muted_color(ui)),
                                                    )
                                                    .truncate(),
                                                );
                                            });
                                        },
                                    );
                                });
                            });
                        });
                    ui.add_space(3.);
                }
            });
    }
    fn library(&mut self, ui: &mut egui::Ui) {
        self.header(
            ui,
            "Minha biblioteca",
            "Seu acervo, pronto para o próximo play.",
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Buscar por título, artista ou álbum…")
                    .desired_width(ui.available_width() - 260.),
            );
            egui::ComboBox::from_id_salt("library-sort")
                .selected_text(["Mais recentes", "Título A–Z", "Artista A–Z"][self.sort as usize])
                .show_ui(ui, |ui| {
                    for (i, v) in ["Mais recentes", "Título A–Z", "Artista A–Z"]
                        .iter()
                        .enumerate()
                    {
                        ui.selectable_value(&mut self.sort, i as u8, *v);
                    }
                });
            ui.menu_button("Mais opções", |ui| {
                if ui.button("Exportar M3U").clicked() {
                    self.export(true);
                    ui.close();
                }
                if ui.button("Buscar outra música").clicked() {
                    self.view = View::Queue;
                    self.focus_search = true;
                    ui.close();
                }
            });
        });
        ui.add_space(14.);
        let query = self.query.to_lowercase();
        let mut indices: Vec<usize> = self
            .state
            .jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| {
                j.status == Status::Completed
                    && format!("{} {} {}", j.entry.title, j.entry.artist, j.entry.album)
                        .to_lowercase()
                        .contains(&query)
            })
            .map(|(i, _)| i)
            .collect();
        indices.sort_by(|a, b| {
            let a = &self.state.jobs[*a];
            let b = &self.state.jobs[*b];
            match self.sort {
                1 => a.entry.title.cmp(&b.entry.title),
                2 => a.entry.artist.cmp(&b.entry.artist),
                _ => b.completed_at.cmp(&a.completed_at),
            }
        });
        self.rows(ui, indices, true);
    }
    fn subscriptions(&mut self, ui: &mut egui::Ui) {
        self.header(
            ui,
            "Acompanhamentos",
            "Playlists e canais atualizados enquanto o Pretinho estiver aberto.",
        );
        ui.label(RichText::new("Fontes são verificadas no intervalo configurado. Início automático respeita suas preferências.").color(muted_color(ui)));
        ui.add_space(15.);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for sub in self.state.subscriptions.clone() {
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&sub.title).size(18.).strong());
                            small(ui, &sub.url);
                            small(
                                ui,
                                &format!(
                                    "{} faixas conhecidas • {}",
                                    sub.seen.len(),
                                    if sub.enabled {
                                        "Acompanhando"
                                    } else {
                                        "Pausado"
                                    }
                                ),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Remover").clicked() {
                                self.remove_sub = Some(sub.id.clone());
                            }
                            if ui
                                .button(if sub.enabled { "Pausar" } else { "Ativar" })
                                .clicked()
                            {
                                self.result(self.engine.subscription_action(&sub.id, "toggle"));
                            }
                            if ui.button("Verificar agora").clicked() {
                                self.result(self.engine.subscription_action(&sub.id, "check"));
                            }
                        });
                    });
                    if !sub.error.is_empty() {
                        ui.colored_label(ERROR, &sub.error);
                    }
                });
                ui.add_space(10.);
            }
            if self.state.subscriptions.is_empty() {
                ui.add_space(60.);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Descubra uma vez. Acompanhe sempre.").size(22.));
                    ui.label("Analise uma playlist ou canal e marque Acompanhar novidades.");
                    if primary(ui, "+  Acompanhar fonte").clicked() {
                        self.open_link(String::new());
                    }
                });
            }
        });
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Preferências.").size(30.).strong());
                small(ui, "As opções de saída são aplicadas às novas faixas.");
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "Salvar preferências").clicked()
                    && self
                        .result(self.engine.configure(self.draft.clone()))
                        .is_some()
                {
                    self.message("Preferências salvas.", false);
                }
            });
        });
        ui.add_space(20.);
        egui::ScrollArea::vertical().show(ui,|ui|{card(ui,|ui|{ui.heading("Áudio e arquivos");egui::Grid::new("audio-settings").num_columns(2).spacing([25.,14.]).show(ui,|ui|{
            ui.label("Formato");egui::ComboBox::from_id_salt("format").selected_text(self.draft.format.to_uppercase()).show_ui(ui,|ui|{for f in FORMATS{ui.selectable_value(&mut self.draft.format,f.to_string(),f.to_uppercase());}});ui.end_row();
            ui.label("Taxa de bits");egui::ComboBox::from_id_salt("bitrate").selected_text(format!("{} kbps",self.draft.bitrate)).show_ui(ui,|ui|{for b in [64,128,192,256,320]{ui.selectable_value(&mut self.draft.bitrate,b,format!("{b} kbps"));}});ui.end_row();
            ui.label("Pasta das músicas");ui.horizontal(|ui|{ui.label(self.draft.output_dir.display().to_string());if ui.button("Escolher").clicked()&& let Some(p)=rfd::FileDialog::new().set_directory(&self.draft.output_dir).pick_folder(){self.draft.output_dir=p;}});ui.end_row();
            ui.label("Nome dos arquivos");egui::ComboBox::from_id_salt("naming").selected_text(&self.draft.naming).show_ui(ui,|ui|{for(k,l)in[("artist-title","Artista - Título"),("title","Título"),("index-title","Número - Título")]{ui.selectable_value(&mut self.draft.naming,k.to_string(),l);}});ui.end_row();
        });small(ui,"A taxa de codificação não aumenta a qualidade da fonte. FLAC e WAV não recuperam detalhes já perdidos.");ui.checkbox(&mut self.draft.cover,"Incorporar capa da fonte, quando disponível");ui.checkbox(&mut self.draft.playlist_folders,"Criar uma pasta por playlist");ui.checkbox(&mut self.draft.numbering,"Numerar faixas de playlists");});ui.add_space(15.);
        card(ui,|ui|{ui.heading("Fila e conexão");ui.horizontal(|ui|{ui.label("Downloads simultâneos");ui.add(egui::DragValue::new(&mut self.draft.concurrency).range(1..=4));ui.label("Tentativas extras");ui.add(egui::DragValue::new(&mut self.draft.retries).range(0..=10));});ui.horizontal(|ui|{ui.label("Limite por download (KiB/s, 0 = sem limite)");ui.add(egui::DragValue::new(&mut self.draft.speed_limit).range(0..=102400));});ui.horizontal(|ui|{ui.label("Verificar fontes a cada (min)");ui.add(egui::DragValue::new(&mut self.draft.subscription_minutes).range(15..=10080));});ui.checkbox(&mut self.draft.auto_start,"Iniciar automaticamente ao adicionar");small(ui,"Após reabrir o aplicativo, retome a fila manualmente. Parciais são preservados.");});ui.add_space(15.);
        card(ui,|ui|{ui.heading("Aplicativo");ui.checkbox(&mut self.draft.clipboard,"Oferecer adicionar links copiados");ui.checkbox(&mut self.draft.notifications,"Exibir aviso no aplicativo ao concluir uma faixa");ui.add_enabled(self.tray.is_some(),egui::Checkbox::new(&mut self.draft.close_to_tray,"Fechar para a bandeja"));ui.horizontal(|ui|{ui.label("Aparência");ui.selectable_value(&mut self.draft.theme,"dark".to_string(),"Escuro");ui.selectable_value(&mut self.draft.theme,"light".to_string(),"Claro");});});});
    }
    fn about(&mut self, ui: &mut egui::Ui) {
        self.header(
            ui,
            "Prazer, Pretinho",
            "Seu áudio. Organizado, acessível e no seu computador.",
        );
        card(ui, |ui| {
            ui.heading(format!("Pretinho Audio {}", env!("CARGO_PKG_VERSION")));
            ui.label("Aplicativo nativo em Rust, com interface egui e processamento local por yt-dlp e FFmpeg.");
            ui.label("Sem Electron, Chromium, WebView, Node.js ou servidor de conversão.");
            small(
                ui,
                "Projeto independente, sem vínculo com MediaHuman. Não inclui correspondência Spotify, integração iTunes, login de navegador ou mídia protegida por DRM.",
            );
        });
        ui.add_space(15.);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Diagnóstico");
                if ui
                    .add_enabled(
                        !self.diagnostics_busy,
                        egui::Button::new("Verificar ferramentas"),
                    )
                    .clicked()
                {
                    self.check_tools();
                }
            });
            for (name, result) in &self.diagnostics {
                match result {
                    Ok(version) => {
                        ui.colored_label(accent_text(ui), format!("✓ {name}  {version}"));
                    }
                    Err(err) => {
                        ui.colored_label(error_text(ui), format!("! {name}: {err}"));
                    }
                }
            }
            small(
                ui,
                &format!("Dados e parciais: {}", self.engine.store.dir.display()),
            );
            ui.label("A fila é salva em disco. Remover um registro preserva músicas e arquivos parciais.");
        });
    }
    fn discovery_results(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(if self.searching_youtube {
                "Resultados no YouTube"
            } else {
                "Escolher músicas"
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Voltar à fila").clicked() {
                    self.link_open = false;
                    self.stop_analysis();
                }
            });
        });
        if !self.link_open {
            return;
        }
        if self.bulk_input {
            let label = ui.label("Links de vídeos, playlists ou canais — um por linha");
            ui.add(
                egui::TextEdit::multiline(&mut self.url)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
            if ui
                .add_enabled(!self.analysis_busy, egui::Button::new("Buscar links"))
                .clicked()
            {
                self.analyze();
            }
        }
        if self.analysis_busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(if self.searching_youtube {
                    "Buscando no YouTube…"
                } else {
                    "Lendo faixas e playlists…"
                });
            });
        }
        if let Some(error) = &self.discovery_error {
            ui.colored_label(error_text(ui), error);
        }
        if self.found.is_empty() {
            return;
        }
        let total: usize = self
            .found
            .iter()
            .map(|found| found.value.entries.len())
            .sum();
        if total == 0 {
            ui.add_space(16.);
            ui.label("Nenhum resultado encontrado. Tente o nome da música e do artista.");
            return;
        }
        ui.add_space(10.);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if self.searching_youtube {
                    format!("{total} resultados no YouTube")
                } else {
                    format!("{total} faixa(s) encontrada(s)")
                })
                .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("Seleção", |ui| {
                    if ui.button("Selecionar todas").clicked() {
                        for found in &mut self.found {
                            found.selected = (0..found.value.entries.len()).collect();
                        }
                        ui.close();
                    }
                    if ui.button("Desmarcar todas").clicked() {
                        for found in &mut self.found {
                            found.selected.clear();
                        }
                        ui.close();
                    }
                });
            });
        });
        if total > 10 {
            ui.add(
                egui::TextEdit::singleline(&mut self.result_search)
                    .hint_text("Filtrar faixas desta lista…")
                    .desired_width(f32::INFINITY),
            );
        }
        let query = self.result_search.to_lowercase();
        let thumbnails = &self.thumbnails;
        egui::ScrollArea::vertical()
            .id_salt("discovery-results")
            .max_height((ui.available_height() - 60.).max(100.))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for found in &mut self.found {
                    if found.value.is_playlist {
                        ui.label(RichText::new(&found.value.title).strong());
                        ui.checkbox(&mut found.subscribe, "Acompanhar novidades desta fonte");
                    }
                    for (index, entry) in found.value.entries.iter().enumerate() {
                        if !format!("{} {} {}", entry.display_title, entry.title, entry.artist)
                            .to_lowercase()
                            .contains(&query)
                        {
                            continue;
                        }
                        ui.push_id((&found.value.id, index), |ui| {
                            let mut selected = found.selected.contains(&index);
                            egui::Frame::new()
                                .fill(if selected {
                                    if ui.visuals().dark_mode {
                                        Color32::from_rgb(31, 42, 27)
                                    } else {
                                        Color32::from_rgb(232, 242, 222)
                                    }
                                } else {
                                    panel_color(ui)
                                })
                                .corner_radius(6)
                                .inner_margin(10)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let checkbox = ui.checkbox(&mut selected, "");
                                        let mut changed = checkbox.changed();
                                        if found.value.is_search {
                                            if let Some(ThumbnailState::Ready(texture)) =
                                                thumbnails.get(&entry.thumbnail)
                                            {
                                                let thumbnail = ui.add(
                                                    egui::Image::new((
                                                        texture.id(),
                                                        Vec2::new(112., 63.),
                                                    ))
                                                    .corner_radius(4)
                                                    .sense(egui::Sense::click()),
                                                );
                                                if thumbnail.clicked() {
                                                    selected = !selected;
                                                    changed = true;
                                                }
                                            } else {
                                                let (rect, response) = ui.allocate_exact_size(
                                                    Vec2::new(112., 63.),
                                                    egui::Sense::click(),
                                                );
                                                if response.clicked() {
                                                    selected = !selected;
                                                    changed = true;
                                                }
                                                ui.painter().rect_filled(
                                                    rect,
                                                    4,
                                                    Color32::from_rgb(38, 43, 38),
                                                );
                                                ui.painter().text(
                                                    rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    "♫",
                                                    FontId::proportional(24.),
                                                    ACCENT,
                                                );
                                            }
                                        }
                                        ui.vertical(|ui| {
                                            ui.set_width(ui.available_width());
                                            let title = if entry.display_title.is_empty() {
                                                &entry.title
                                            } else {
                                                &entry.display_title
                                            };
                                            let label = ui.add(
                                                egui::Label::new(RichText::new(title).strong())
                                                    .wrap()
                                                    .sense(egui::Sense::click()),
                                            );
                                            if label.clicked() {
                                                selected = !selected;
                                                changed = true;
                                            }
                                            checkbox.labelled_by(label.id);
                                            let channel = if !entry.channel.is_empty() {
                                                &entry.channel
                                            } else if !entry.artist.is_empty() {
                                                &entry.artist
                                            } else {
                                                &entry.source
                                            };
                                            let duration = if entry.duration > 0. {
                                                time(entry.duration)
                                            } else {
                                                "Duração não informada".into()
                                            };
                                            small(ui, &format!("{channel}  ·  {duration}"));
                                        });
                                        if changed {
                                            if selected {
                                                found.selected.insert(index);
                                            } else {
                                                found.selected.remove(&index);
                                            }
                                        }
                                    });
                                });
                            ui.add_space(4.);
                        });
                    }
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            let count: usize = self.found.iter().map(|found| found.selected.len()).sum();
            ui.label(if count == 0 {
                "Marque as músicas que você quer baixar.".into()
            } else {
                format!("{count} selecionada(s)")
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        count > 0,
                        egui::Button::new(RichText::new("Adicionar à fila").color(Color32::BLACK))
                            .fill(ACCENT),
                    )
                    .clicked()
                {
                    self.add_found();
                }
            });
        });
    }
    fn edit_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.edit.take() else {
            return;
        };
        let mut open = true;
        let mut submit = false;
        egui::Window::new("Editar informações")
            .id(egui::Id::new("edit-tags"))
            .open(&mut open)
            .collapsible(false)
            .default_width(470.)
            .show(ctx, |ui| {
                for (key, label) in [("title", "Título"), ("artist", "Artista"), ("album", "Álbum"), ("genre", "Gênero"), ("date", "Ano / data"), ("track", "Número da faixa")] {
                    let caption = ui.label(label);
                    ui.add_enabled(!edit.busy, egui::TextEdit::singleline(edit.tags.entry(key.into()).or_default()).desired_width(f32::INFINITY)).labelled_by(caption.id);
                }
                if ui.add_enabled(!edit.busy, egui::Button::new("Escolher capa JPG/PNG")).clicked() {
                    edit.cover = rfd::FileDialog::new().add_filter("Capa", &["jpg", "jpeg", "png"]).pick_file();
                }
                if let Some(path) = &edit.cover { small(ui, &path.display().to_string()); }
                small(ui, "Capa personalizada: MP3, M4A e FLAC. Arquivos concluídos recebem backup .bak antes da alteração.");
                if ui.add_enabled(!edit.busy, egui::Button::new(if edit.busy { "Salvando…" } else { "Salvar informações" })).clicked() {
                    submit = true;
                    edit.busy = true;
                }
            });
        if submit {
            let e = self.engine.clone();
            let tx = self.tx.clone();
            let id = edit.id.clone();
            let tags = edit.tags.clone();
            let cover = edit.cover.clone();
            thread::spawn(move || {
                let result = e.edit_tags(&id, tags, cover).map_err(|e| e.to_string());
                let _ = tx.send(Event::TagsDone(result));
                e.notice("Edição de tags finalizada.");
            });
        }
        if open || edit.busy {
            self.edit = Some(edit);
        }
    }
    fn confirmations(&mut self, ctx: &egui::Context) {
        if let Some(ids) = self.remove.clone() {
            egui::Window::new("Remover da lista?")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!(
                        "Remover {} registro(s)? Músicas salvas e parciais serão preservados.",
                        ids.len()
                    ));
                    ui.horizontal(|ui| {
                        if ui.button("Voltar").clicked() {
                            self.remove = None;
                        }
                        if primary(ui, "Remover registros").clicked() {
                            self.result(self.engine.action("remove", &ids));
                            self.remove = None;
                        }
                    });
                });
        }
        if let Some(id) = self.remove_sub.clone() {
            egui::Window::new("Parar de acompanhar?")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("As faixas já adicionadas e músicas salvas serão mantidas.");
                    ui.horizontal(|ui| {
                        if ui.button("Voltar").clicked() {
                            self.remove_sub = None;
                        }
                        if ui.button("Remover acompanhamento").clicked() {
                            self.result(self.engine.subscription_action(&id, "remove"));
                            self.remove_sub = None;
                        }
                    });
                });
        }
        if let Some((title, text)) = self.logs.clone() {
            let mut open = true;
            egui::Window::new("Detalhes da faixa")
                .open(&mut open)
                .default_width(700.)
                .show(ctx, |ui| {
                    ui.label(RichText::new(title).strong());
                    egui::ScrollArea::vertical()
                        .max_height(420.)
                        .show(ui, |ui| {
                            ui.label(RichText::new(text).monospace().size(12.));
                        });
                });
            if !open {
                self.logs = None;
            }
        }
    }
    fn welcome(&mut self, ctx: &egui::Context) {
        if self.state.onboarded {
            return;
        }
        egui::Modal::new(egui::Id::new("welcome")).show(ctx, |ui| {
            ui.set_width(480.);
            small(ui, "BEM-VINDO AO SEU NOVO ACERVO");
            ui.label(RichText::new("Onde suas músicas vão morar?").size(25.).strong());
            ui.label("Escolha a pasta para salvar os áudios. Ela pode ser trocada a qualquer momento no topo da tela inicial.");
            ui.add_space(12.);
            ui.label(self.state.settings.output_dir.display().to_string());
            ui.add_space(12.);
            if ui.button("Escolher outra pasta").clicked() { self.choose_output(); }
            if primary(ui, "Usar esta pasta e começar").clicked() { self.result(self.engine.onboard()); }
        });
    }
    fn player(&mut self, ctx: &egui::Context) {
        let Some(player) = &self.player else { return };
        if player.player.empty() {
            self.player = None;
            return;
        }
        let mut close = false;
        let mut err = None;
        egui::TopBottomPanel::bottom("player")
            .frame(
                egui::Frame::new()
                    .fill(if ctx.style().visuals.dark_mode {
                        Color32::from_rgb(32, 37, 32)
                    } else {
                        Color32::from_rgb(232, 242, 222)
                    })
                    .inner_margin(15),
            )
            .show(ctx, |ui| {
                let p = self.player.as_mut().unwrap();
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&p.title).strong());
                        small(ui, &p.artist);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("✕").clicked() {
                            close = true;
                        }
                        if ui
                            .add(
                                egui::Slider::new(&mut self.volume, 0.0..=1.0)
                                    .text("Volume")
                                    .show_value(false),
                            )
                            .changed()
                        {
                            p.player.set_volume(self.volume);
                        }
                        if ui
                            .button(if p.player.is_paused() { "▶" } else { "Ⅱ" })
                            .clicked()
                        {
                            if p.player.is_paused() {
                                p.player.play()
                            } else {
                                p.player.pause()
                            }
                        }
                        let pos = p.player.get_pos().as_secs_f64();
                        let mut seek = pos;
                        let max = if p.duration > 0. {
                            p.duration
                        } else {
                            pos + 1.
                        };
                        if ui
                            .add(egui::Slider::new(&mut seek, 0.0..=max).show_value(false))
                            .drag_stopped()
                            && let Err(e) = p.player.try_seek(Duration::from_secs_f64(seek))
                        {
                            err = Some(e.to_string());
                        }
                        small(ui, &time(pos));
                    });
                });
            });
        if close {
            self.player = None;
        }
        if let Some(e) = err {
            self.message(e, true);
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.events(ctx);
        self.refresh();
        let mut visuals = if self.state.settings.theme == "light" {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        if self.state.settings.theme == "dark" {
            visuals.panel_fill = BG;
            visuals.window_fill = PANEL;
            visuals.extreme_bg_color = Color32::from_rgb(13, 15, 17);
            visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
            visuals.selection.bg_fill = Color32::from_rgb(56, 79, 39);
            visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
            visuals.widgets.hovered.bg_fill = Color32::from_rgb(43, 49, 39);
        }
        ctx.set_visuals(visuals);
        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.quitting.load(Ordering::Relaxed)
                && self.tray.is_some()
                && self.state.settings.close_to_tray
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            } else {
                self.engine.shutdown();
            }
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        let files: Vec<PathBuf> = dropped.iter().filter_map(|f| f.path.clone()).collect();
        if !files.is_empty() {
            self.result(self.engine.add_local(files));
        }
        let pasted = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Paste(t) = e {
                    Some(t.clone())
                } else {
                    None
                }
            })
        });
        if !ctx.wants_keyboard_input()
            && let Some(text) = pasted
            && http_url(text.trim()).is_ok()
        {
            self.open_link(text);
        }
        self.sidebar(ctx);
        self.player(ctx);
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::new().fill(background(ctx)).inner_margin(9))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    small(ui, "SEUS ARQUIVOS. SEU RITMO.");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        small(
                            ui,
                            &format!(
                                "Pretinho Audio {}  ·  {} em andamento",
                                env!("CARGO_PKG_VERSION"),
                                self.engine.active_count()
                            ),
                        );
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(background(ctx)).inner_margin(26))
            .show(ctx, |ui| match self.view {
                View::Queue => self.queue(ui),
                View::Library => self.library(ui),
                View::Subscriptions => self.subscriptions(ui),
                View::Settings => self.settings(ui),
                View::About => self.about(ui),
            });

        self.edit_dialog(ctx);
        self.confirmations(ctx);
        self.welcome(ctx);
        self.messages
            .retain(|(at, _, _)| at.elapsed() < Duration::from_secs(8));
        if let Some((_, text, error)) = self.messages.last() {
            egui::Area::new(egui::Id::new("notice"))
                .anchor(egui::Align2::RIGHT_BOTTOM, [-20., -45.])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(panel_color(ui))
                        .stroke(Stroke::new(1.0_f32, if *error { ERROR } else { ACCENT }))
                        .corner_radius(7)
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.set_max_width(480.);
                            ui.label(RichText::new(text).color(if *error {
                                error_text(ui)
                            } else {
                                ui.visuals().text_color()
                            }));
                        });
                });
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if let Some(path) = self.smoke.clone() {
            self.smoke_frame += 1;
            if self.smoke_frame >= 5
                && !self.smoke_requested
                && !self.analysis_busy
                && (self
                    .thumbnails
                    .values()
                    .all(|state| !matches!(state, ThumbnailState::Loading))
                    || self.smoke_started.elapsed() > Duration::from_secs(100))
            {
                self.smoke_requested = true;
                println!(
                    "UI_SMOKE {}",
                    serde_json::json!({"results":self.found.iter().map(|found|found.value.entries.len()).sum::<usize>(),"thumbnails":self.thumbnails.len(),"loadedThumbnails":self.thumbnails.values().filter(|state|matches!(state,ThumbnailState::Ready(_))).count(),"discoveryError":self.discovery_error.is_some()})
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = event {
                    let pixels: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    let result = image::save_buffer(
                        &path,
                        &pixels,
                        image.size[0] as u32,
                        image.size[1] as u32,
                        image::ColorType::Rgba8,
                    );
                    if let Err(e) = result {
                        eprintln!("Captura falhou: {e}");
                    }
                    self.quitting.store(true, Ordering::Relaxed);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.analysis_cancel.store(true, Ordering::Relaxed);
        self.engine.shutdown();
    }
}

#[cfg(not(test))]
fn create_tray(
    ctx: &egui::Context,
    engine: Arc<Engine>,
    quitting: Arc<AtomicBool>,
) -> anyhow::Result<tray_icon::TrayIcon> {
    use tray_icon::{
        TrayIconBuilder,
        menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    };
    let menu = Menu::new();
    let show = MenuItem::new("Abrir Pretinho Audio", true, None);
    let start = MenuItem::new("Iniciar fila", true, None);
    let pause = MenuItem::new("Pausar fila", true, None);
    let quit = MenuItem::new("Sair", true, None);
    menu.append_items(&[
        &show,
        &start,
        &pause,
        &PredefinedMenuItem::separator(),
        &quit,
    ])?;
    let (show_id, start_id, pause_id, quit_id) = (
        show.id().clone(),
        start.id().clone(),
        pause.id().clone(),
        quit.id().clone(),
    );
    let context = ctx.clone();
    let e = engine.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if event.id == show_id {
            context.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            context.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else if event.id == start_id {
            if let Err(err) = e.action("start", &[]) {
                e.notice(err.to_string());
            }
        } else if event.id == pause_id {
            if let Err(err) = e.action("pause", &[]) {
                e.notice(err.to_string());
            }
        } else if event.id == quit_id {
            quitting.store(true, Ordering::Relaxed);
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        context.request_repaint();
    })));
    let context = ctx.clone();
    tray_icon::TrayIconEvent::set_event_handler(Some(move |event| {
        if matches!(event, tray_icon::TrayIconEvent::DoubleClick { .. }) {
            context.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            context.send_viewport_cmd(egui::ViewportCommand::Focus);
            context.request_repaint();
        }
    }));
    let img = image::load_from_memory(include_bytes!("../assets/icon.png"))?
        .resize_exact(24, 24, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let icon = tray_icon::Icon::from_rgba(img.into_raw(), 24, 24)?;
    Ok(TrayIconBuilder::new()
        .with_tooltip("Pretinho Audio")
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .build()?)
}
fn small(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(11.).color(muted_color(ui)));
}
fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .strong()
                .color(Color32::from_rgb(25, 38, 18)),
        )
        .fill(ACCENT),
    )
}
fn card(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(panel_color(ui))
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(8)
        .inner_margin(19)
        .show(ui, draw);
}
fn size(n: u64) -> String {
    if n > 1048576 {
        format!("{:.1} MiB", n as f64 / 1048576.)
    } else {
        format!("{} KiB", n / 1024)
    }
}
fn time(n: f64) -> String {
    format!("{}:{:02}", (n as u64) / 60, (n as u64) % 60)
}
fn art(ui: &mut egui::Ui, title: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.), egui::Sense::hover());
    let c = title.bytes().fold(0u8, |a, b| a.wrapping_add(b));
    ui.painter().rect_filled(
        rect,
        6,
        Color32::from_rgb(40 + c % 30, 45 + c % 20, 38 + c % 25),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "♫",
        FontId::proportional(24.),
        ACCENT,
    );
}
fn vinyl(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(130., 115.), egui::Sense::hover());
    let center = rect.center();
    let p = ui.painter();
    p.circle_filled(center, 48., Color32::from_rgb(26, 29, 30));
    for r in (21..48).step_by(4) {
        p.circle_stroke(
            center,
            r as f32,
            Stroke::new(1.0_f32, Color32::from_rgb(46, 51, 49)),
        );
    }
    p.circle_filled(center, 19., ACCENT);
    p.text(
        center,
        egui::Align2::CENTER_CENTER,
        "p",
        FontId::proportional(23.),
        Color32::BLACK,
    );
}

fn background(ctx: &egui::Context) -> Color32 {
    if ctx.style().visuals.dark_mode {
        BG
    } else {
        Color32::from_rgb(244, 244, 239)
    }
}
fn panel_color(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        PANEL
    } else {
        Color32::from_rgb(253, 253, 249)
    }
}
fn muted_color(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        MUTED
    } else {
        Color32::from_rgb(95, 105, 91)
    }
}
fn accent_text(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        ACCENT
    } else {
        Color32::from_rgb(61, 103, 35)
    }
}
fn error_text(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        ERROR
    } else {
        Color32::from_rgb(164, 48, 43)
    }
}
fn waveform(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(29., 39.), egui::Sense::hover());
    for (i, h) in [17., 28., 36., 24., 12.].iter().enumerate() {
        let center = egui::pos2(rect.min.x + 3. + i as f32 * 5.5, rect.center().y);
        ui.painter().rect_filled(
            egui::Rect::from_center_size(center, Vec2::new(3., *h)),
            2,
            accent_text(ui),
        );
    }
}

fn read_clipboard() -> Result<String, String> {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get_text())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    fn discovery_engine() -> (tempfile::TempDir, Arc<Engine>) {
        let dir = tempfile::tempdir().unwrap();
        let tools = pretinho_audio::engine::Tools::from_dir(&dir.path().join("missing-tools"));
        let engine = Engine::new(dir.path().join("state"), tools).unwrap();
        let mut settings = engine.snapshot().settings;
        settings.output_dir = dir.path().join("music");
        engine.configure(settings).unwrap();
        engine.onboard().unwrap();
        (dir, engine)
    }

    fn search_fixture() -> Inspection {
        discovery::search_results(&serde_json::json!({"entries":[
            {"id":"aqz-KE-bpKQ","ie_key":"Youtube","title":"Primeira música","channel":"Primeiro canal","duration":120},
            {"id":"YE7VzlLtp-4","ie_key":"Youtube","title":"Segunda música","channel":"Segundo canal","duration":180}
        ]}),"música").unwrap()
    }

    #[test]
    fn choosing_a_search_result_adds_only_the_checked_video() {
        let (_dir, engine) = discovery_engine();
        let (previous, _) = engine
            .add(vec![Entry {
                url: "https://example.com/already-queued".into(),
                title: "Já estava na fila".into(),
                ..Default::default()
            }])
            .unwrap();
        let mut harness = Harness::new_eframe(|cc| App::new(cc, engine.clone(), None));
        harness.set_size(Vec2::new(950., 650.));
        harness.run_steps(3);
        harness.state_mut().selected = previous.iter().cloned().collect();
        harness.state_mut().open_link("música".into());
        let generation = harness.state().generation;
        harness
            .state()
            .tx
            .send(Event::Inspected(generation, Ok(search_fixture())))
            .unwrap();
        harness.run_steps(3);
        assert!(harness.state().found[0].selected.is_empty());
        assert_eq!(engine.snapshot().jobs.len(), 1);
        harness.get_by_label("Segunda música").click();
        harness.run_steps(3);
        assert_eq!(harness.state().found[0].selected, HashSet::from([1]));
        harness.get_by_label("Adicionar à fila").click();
        harness.run_steps(3);
        let state = engine.snapshot();
        assert_eq!(state.jobs.len(), 2);
        assert_eq!(state.jobs[1].entry.media_id, "YE7VzlLtp-4");
        assert!(state.jobs[1].entry.playlist.is_empty());
        assert_eq!(state.jobs[1].status, Status::Paused);
        assert_eq!(
            harness.state().selected,
            HashSet::from([state.jobs[1].id.clone()])
        );
        assert!(!harness.state().selected.contains(&previous[0]));
        assert!(!harness.state().link_open);
        engine.shutdown();
    }

    #[test]
    fn typing_a_song_and_pressing_enter_uses_youtube_search() {
        let (_dir, engine) = discovery_engine();
        let mut harness = Harness::new_eframe(|cc| App::new(cc, engine.clone(), None));
        harness.set_size(Vec2::new(1280., 830.));
        harness.state_mut().focus_search = true;
        harness.run_steps(3);
        harness
            .get_by_label("Link ou nome da música")
            .type_text("Daft Punk Get Lucky");
        harness.run_steps(3);
        assert_eq!(harness.state().url, "Daft Punk Get Lucky");
        harness.key_press(egui::Key::Enter);
        harness.run_steps(3);
        assert!(harness.state().link_open);
        assert!(harness.state().searching_youtube);
        assert!(engine.snapshot().jobs.is_empty());
        engine.shutdown();
    }

    #[test]
    fn clipboard_button_handles_failure_and_starts_link_lookup_without_downloading() {
        let (_dir, engine) = discovery_engine();
        let mut harness = Harness::new_eframe(|cc| App::new(cc, engine.clone(), None));
        harness.set_size(Vec2::new(1280., 830.));
        harness.run_steps(3);
        harness.state_mut().url = "Minha pesquisa".into();
        harness.state_mut().clipboard_reader = || Err("clipboard unavailable".into());
        harness.get_by_label("Colar link").click();
        harness.run_steps(3);
        assert_eq!(harness.state().url, "Minha pesquisa");
        assert!(!harness.state().link_open);
        harness.state_mut().clipboard_reader = || Ok("texto sem link".into());
        harness.get_by_label("Colar link").click();
        harness.run_steps(3);
        assert_eq!(harness.state().url, "Minha pesquisa");
        harness.state_mut().clipboard_reader = || Ok("  https://example.com/audio  ".into());
        harness.get_by_label("Colar link").click();
        harness.run_steps(3);
        assert_eq!(harness.state().url, "https://example.com/audio");
        assert!(harness.state().link_open);
        assert!(!harness.state().searching_youtube);
        assert!(engine.snapshot().jobs.is_empty());
        engine.shutdown();
    }

    #[test]
    fn cancelled_search_cannot_replace_results_and_advanced_actions_remain_available() {
        let (_dir, engine) = discovery_engine();
        let mut harness = Harness::new_eframe(|cc| App::new(cc, engine.clone(), None));
        harness.set_size(Vec2::new(1280., 830.));
        harness.run_steps(3);
        harness.get_by_label("Mais opções").click();
        harness.run_steps(3);
        harness.get_by_label("Importar links TXT/CSV");
        harness.get_by_label("Exportar CSV");
        harness.get_by_label("Adicionar vários links");
        harness.state_mut().open_link("busca anterior".into());
        let old_generation = harness.state().generation;
        harness.state_mut().open_link("nova busca".into());
        harness
            .state()
            .tx
            .send(Event::Inspected(old_generation, Ok(search_fixture())))
            .unwrap();
        harness.run_steps(3);
        assert!(harness.state().found.is_empty());
        assert_eq!(harness.state().url, "nova busca");
        assert!(engine.snapshot().jobs.is_empty());
        engine.shutdown();
    }

    #[test]
    fn onboarding_preferences_and_invalid_link_through_real_widgets() {
        let root = std::env::var_os("PRETINHO_TEST_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("pretinho-audio-tests"));
        fs::create_dir_all(&root).unwrap();
        let dir = tempfile::tempdir_in(root).unwrap();
        let engine = Engine::new(
            dir.path().join("state"),
            pretinho_audio::engine::Tools::from_dir(
                &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bin"),
            ),
        )
        .unwrap();
        let mut settings = engine.snapshot().settings;
        settings.output_dir = dir.path().join("music");
        engine.configure(settings).unwrap();
        let mut harness = Harness::new_eframe(|cc| App::new(cc, engine.clone(), None));
        harness.set_size(Vec2::new(1280., 830.));
        harness.run_steps(3);
        harness.get_by_label("Usar esta pasta e começar").click();
        harness.run_steps(3);
        assert!(engine.snapshot().onboarded);
        harness.get_by_label("Preferências").click();
        harness.run_steps(3);
        assert!(matches!(harness.state().view, View::Settings));
        harness.get_by_label("Claro").scroll_to_me();
        harness.run_steps(3);
        harness.get_by_label("Claro").click();
        harness.run_steps(2);
        harness.get_by_label("Salvar preferências").click();
        harness.run_steps(3);
        assert_eq!(engine.snapshot().settings.theme, "light");
        assert!(!harness.ctx.style().visuals.dark_mode);
        harness.get_by_label("Fila de downloads").click();
        harness.run_steps(3);
        harness.state_mut().url = "file:///not-allowed".into();
        harness.run_steps(2);
        harness.get_by_label("Buscar").click();
        harness.run_steps(2);
        for _ in 0..100 {
            thread::sleep(Duration::from_millis(10));
            harness.step();
            if !harness.state().analysis_busy {
                break;
            }
        }
        assert!(!harness.state().analysis_busy);
        assert!(harness.state().discovery_error.is_some());
        assert!(engine.snapshot().jobs.is_empty());
        engine.shutdown();
    }

    #[test]
    fn queue_start_and_library_through_real_widgets() {
        let root = std::env::temp_dir().join("pretinho-audio-tests");
        fs::create_dir_all(&root).unwrap();
        let dir = tempfile::tempdir_in(root).unwrap();
        let tools = pretinho_audio::engine::Tools::from_dir(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bin"),
        );
        let file = dir.path().join("Tom de validação.wav");
        let args = [
            "-nostdin",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
        ]
        .map(str::to_string)
        .into_iter()
        .chain([file.display().to_string()])
        .collect::<Vec<_>>();
        pretinho_audio::process::run(
            &tools.ffmpeg,
            &args,
            Arc::new(AtomicBool::new(false)),
            Duration::from_secs(20),
            |_| {},
        )
        .unwrap();
        let engine = Engine::new(dir.path().join("state"), tools).unwrap();
        let mut settings = engine.snapshot().settings;
        settings.output_dir = dir.path().join("music");
        engine.configure(settings).unwrap();
        engine.onboard().unwrap();
        let (ids, _) = engine.add_local(vec![file]).unwrap();
        let mut harness = Harness::new_eframe(|cc| App::new(cc, engine.clone(), None));
        harness.set_size(Vec2::new(1280., 830.));
        harness.run_steps(3);
        harness.get_by_label("Baixar fila").click();
        harness.run_steps(2);
        let started = Instant::now();
        while engine.job(&ids[0]).unwrap().status != Status::Completed {
            assert!(started.elapsed() < Duration::from_secs(30));
            assert_ne!(engine.job(&ids[0]).unwrap().status, Status::Failed);
            thread::sleep(Duration::from_millis(30));
            harness.step();
        }
        harness.run_steps(3);
        harness.get_by_label("Minha biblioteca").click();
        harness.run_steps(3);
        assert!(matches!(harness.state().view, View::Library));
        assert!(engine.job(&ids[0]).unwrap().output_path.is_file());
        harness.get_by_label("Tom de validação");
        engine.shutdown();
    }
}
