#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod gui;
use anyhow::{Context, Result};
use fs2::FileExt;
use pretinho_audio::{
    engine::{Engine, Tools},
    model::*,
};
use std::{
    fs::{self, OpenOptions},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

fn data_dir() -> PathBuf {
    std::env::var_os("PRETINHO_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            dirs::config_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("pretinho-audio")
        })
}
fn main() {
    if let Err(err) = run() {
        eprintln!("{err:#}");
        if !std::env::args().any(|a| a.starts_with("--test") || a == "--diagnostics") {
            rfd::MessageDialog::new()
                .set_title("Não foi possível iniciar")
                .set_description(format!("{err:#}"))
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let tools = Tools::discover();
    if let Some(index) = args.iter().position(|arg| arg == "--test-thumbnail") {
        let image = pretinho_audio::thumbnail::load(
            args.get(index + 1).context("Informe a URL da miniatura.")?,
        )?;
        println!("{}x{}", image.size[0], image.size[1]);
        return Ok(());
    }
    if args.iter().any(|a| a == "--diagnostics") {
        let mut failed = false;
        for (name, result) in tools.diagnostics() {
            failed |= result.is_err();
            println!("{name}: {}", result.unwrap_or_else(|e| format!("ERRO {e}")));
        }
        if failed {
            anyhow::bail!("Há ferramentas auxiliares indisponíveis.");
        }
        return Ok(());
    }
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(dir.join("instance.lock"))?;
    if lock.try_lock_exclusive().is_err() {
        fs::write(dir.join("activate.request"), b"open")?;
        return Ok(());
    }
    let engine = Engine::new(dir.clone(), tools)?;
    if let Some(index) = args.iter().position(|arg| arg == "--test-search") {
        let found = engine.search_youtube(
            args.get(index + 1).context("Informe a pesquisa.")?,
            Arc::new(AtomicBool::new(false)),
        )?;
        println!(
            "{}",
            serde_json::json!({"query":found.title,"count":found.entries.len(),"results":found.entries})
        );
        engine.shutdown();
        return Ok(());
    }
    if let Some(index) = args.iter().position(|a| a == "--test-convert") {
        let input = PathBuf::from(
            args.get(index + 1)
                .context("Informe o arquivo de entrada.")?,
        );
        let mut settings = engine.snapshot().settings;
        settings.auto_start = true;
        if let Some(format) = args.get(index + 2) {
            settings.format = format.clone();
        }
        engine.configure(settings)?;
        let (ids, _) = engine.add_local(vec![input])?;
        anyhow::ensure!(!ids.is_empty(), "O arquivo de teste já está neste perfil.");
        let start = Instant::now();
        loop {
            let job = engine.job(&ids[0])?;
            if job.status == Status::Completed {
                println!("{}", job.output_path.display());
                break;
            }
            if job.status == Status::Failed {
                anyhow::bail!(job.message);
            }
            if start.elapsed() > Duration::from_secs(90) {
                engine.shutdown();
                anyhow::bail!("Tempo limite de conversão.");
            }
            thread::sleep(Duration::from_millis(100));
        }
        engine.shutdown();
        return Ok(());
    }
    if let Some(index) = args.iter().position(|a| a == "--test-inspect") {
        let found = engine.inspect(
            args.get(index + 1).context("Informe o link.")?,
            Arc::new(AtomicBool::new(false)),
        )?;
        println!("{}: {} faixa(s)", found.title, found.entries.len());
        return Ok(());
    }
    if let Some(index) = args.iter().position(|a| a == "--test-download") {
        let found = engine.inspect(
            args.get(index + 1)
                .context("Informe o link público de teste.")?,
            Arc::new(AtomicBool::new(false)),
        )?;
        anyhow::ensure!(
            found.entries.len() == 1,
            "O teste aceita somente uma faixa."
        );
        let (ids, _) = engine.add(found.entries)?;
        anyhow::ensure!(!ids.is_empty(), "A faixa de teste já está no perfil.");
        engine.action("start", &ids)?;
        let started = Instant::now();
        loop {
            let job = engine.job(&ids[0])?;
            if job.status == Status::Completed {
                println!("{}", job.output_path.display());
                break;
            }
            if job.status == Status::Failed || started.elapsed() > Duration::from_secs(240) {
                engine.shutdown();
                anyhow::bail!("Download de teste: {}", job.message);
            }
            thread::sleep(Duration::from_millis(100));
        }
        engine.shutdown();
        return Ok(());
    }
    let smoke = args
        .iter()
        .position(|a| a == "--test-ui")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    let activation_dir = dir.clone();
    let context_holder: Arc<std::sync::Mutex<Option<eframe::egui::Context>>> =
        Arc::new(std::sync::Mutex::new(None));
    let holder = context_holder.clone();
    let closing = engine.clone();
    thread::spawn(move || {
        while !closing.closing.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_secs(1));
            let file = activation_dir.join("activate.request");
            if file.is_file() {
                let _ = fs::remove_file(file);
                if let Some(ctx) = holder.lock().unwrap().as_ref() {
                    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
                    ctx.request_repaint();
                }
            }
        }
    });
    let image = image::load_from_memory(include_bytes!("../assets/icon.png"))?
        .resize_exact(64, 64, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let icon = eframe::egui::IconData {
        rgba: image.into_raw(),
        width: 64,
        height: 64,
    };
    let native = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Pretinho Audio")
            .with_inner_size([1280., 830.])
            .with_min_inner_size([950., 650.])
            .with_icon(icon),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let app_engine = engine.clone();
    eframe::run_native(
        "Pretinho Audio",
        native,
        Box::new(move |cc| {
            *context_holder.lock().unwrap() = Some(cc.egui_ctx.clone());
            Ok(Box::new(gui::App::new(cc, app_engine, smoke)))
        }),
    )
    .map_err(|e| anyhow::anyhow!(e.to_string()))?;
    engine.shutdown();
    drop(lock);
    Ok(())
}
