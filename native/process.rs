use anyhow::{Context, Result, bail};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    c
}
pub fn run(
    exe: &Path,
    args: &[String],
    cancel: Arc<AtomicBool>,
    timeout: Duration,
    mut line: impl FnMut(&str),
) -> Result<String> {
    if cancel.load(Ordering::Relaxed) {
        bail!("Operação interrompida.");
    }
    let mut child = command(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("Não foi possível iniciar {}", exe.display()))?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let (tx, rx) = crossbeam_channel::bounded::<(bool, String)>(512);
    let a = tx.clone();
    let reader1 = thread::spawn(move || {
        for l in BufReader::new(stdout).lines() {
            match l {
                Ok(l) => {
                    if a.send((true, l)).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let reader2 = thread::spawn(move || {
        for l in BufReader::new(stderr).lines() {
            match l {
                Ok(l) => {
                    if tx.send((false, l)).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let start = Instant::now();
    let mut output = String::new();
    let mut errors = String::new();
    let mut stopped = false;
    let mut exit = None;
    loop {
        while let Ok((out, l)) = rx.try_recv() {
            line(&l);
            if out {
                output.push_str(&l);
                output.push('\n');
            } else {
                errors.push_str(&l);
                errors.push('\n');
                if errors.len() > 30000 {
                    errors = errors
                        .chars()
                        .rev()
                        .take(20000)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect();
                }
            }
        }
        if exit.is_none()
            && (cancel.load(Ordering::Relaxed)
                || start.elapsed() > timeout
                || output.len() > 32 * 1024 * 1024)
            && !stopped
        {
            stopped = true;
            #[cfg(windows)]
            {
                let _ = command(Path::new("taskkill"))
                    .args(["/PID", &child.id().to_string(), "/T", "/F"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            #[cfg(unix)]
            {
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGTERM);
                }
            }
            let _ = child.kill();
        }
        if exit.is_none() {
            exit = child.try_wait()?;
        }
        if exit.is_some() && rx.is_empty() && reader1.is_finished() && reader2.is_finished() {
            break;
        }
        thread::sleep(Duration::from_millis(35));
    }
    let _ = reader1.join();
    let _ = reader2.join();
    if cancel.load(Ordering::Relaxed) {
        bail!("Operação interrompida.");
    }
    if stopped {
        bail!("Tempo limite ou limite de saída excedido.");
    }
    if !exit.unwrap().success() {
        bail!("{}", redact(errors.trim()));
    }
    Ok(output)
}
pub fn redact(text: &str) -> String {
    static RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r#"https?://[^\s\"']+"#).unwrap());
    RE.replace_all(text, |caps: &regex::Captures| {
        url::Url::parse(&caps[0])
            .map(|u| {
                format!(
                    "{}{}{}",
                    u.origin().ascii_serialization(),
                    u.path(),
                    if u.query().is_some() {
                        "?[parâmetros omitidos]"
                    } else {
                        ""
                    }
                )
            })
            .unwrap_or_else(|_| "[URL]".into())
    })
    .chars()
    .take(5000)
    .collect()
}
