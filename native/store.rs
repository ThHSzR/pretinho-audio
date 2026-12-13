use crate::model::*;
use anyhow::{Context, Result, bail};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

pub struct Store {
    pub dir: PathBuf,
    pub warning: String,
}
impl Store {
    pub fn load(dir: PathBuf) -> Result<(Self, State)> {
        fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        let file = dir.join("state.json");
        let mut warning = String::new();
        let mut state = if file.exists() {
            match Self::read(&file) {
                Ok(s) => s,
                Err(_) => {
                    fs::copy(
                        &file,
                        dir.join(format!(
                            "state.corrupt-{}.json",
                            chrono::Utc::now().timestamp_millis()
                        )),
                    )?;
                    warning =
                        "Estado recuperado do backup. A cópia danificada foi preservada.".into();
                    Self::read(&dir.join("state.json.bak")).context("Estado e backup não puderam ser lidos. Os arquivos foram preservados; restaure o backup antes de continuar.")?
                }
            }
        } else {
            State::default()
        };
        state.schema = 2;
        state.settings.validate()?;
        for j in &mut state.jobs {
            j.key = entry_key(&j.entry, &j.options.format);
            if j.status.active() || j.status == Status::Queued {
                j.status = Status::Paused;
                j.message = "Retome quando quiser. Parciais preservados.".into();
            }
        }
        let store = Self { dir, warning };
        store.save(&state)?;
        Ok((store, state))
    }
    fn read(file: &Path) -> Result<State> {
        let value: serde_json::Value = serde_json::from_reader(File::open(file)?)?;
        if ![1, 2].contains(&value.get("schema").and_then(|v| v.as_u64()).unwrap_or(0))
            || !value.get("jobs").is_some_and(|v| v.is_array())
        {
            bail!("Estado incompatível.");
        }
        Ok(serde_json::from_value(value)?)
    }
    pub fn save(&self, state: &State) -> Result<()> {
        let file = self.dir.join("state.json");
        let temp = self.dir.join("state.json.tmp");
        let mut options = OpenOptions::new();
        options.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut out = options.open(&temp)?;
        out.write_all(&serde_json::to_vec_pretty(state)?)?;
        out.sync_all()?;
        drop(out);
        if file.exists() && Self::read(&file).is_ok() {
            fs::copy(&file, self.dir.join("state.json.bak"))?;
        }
        fs::rename(&temp, &file).context("Não foi possível gravar o estado da fila.")?;
        Ok(())
    }
}
pub fn unique_copy(source: &Path, dir: &Path, name: &str) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let name = Path::new(name);
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let ext = name.extension().unwrap_or_default().to_string_lossy();
    for n in 0..10000 {
        let target = dir.join(if n == 0 {
            name.to_path_buf()
        } else {
            PathBuf::from(format!("{stem} ({}).{ext}", n + 1))
        });
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
        {
            Ok(mut output) => {
                let result = (|| -> Result<()> {
                    let mut input = File::open(source)?;
                    std::io::copy(&mut input, &mut output)?;
                    output.sync_all()?;
                    Ok(())
                })();
                if let Err(e) = result {
                    drop(output);
                    let _ = fs::remove_file(&target);
                    return Err(e);
                }
                return Ok(target);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    bail!("Há arquivos demais com o mesmo nome no destino.")
}
