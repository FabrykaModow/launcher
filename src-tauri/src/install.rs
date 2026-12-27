use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Seek, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use zip::ZipArchive;

const BACKUP: &str = ".fabryka-modow-ch2-1.1";
pub type Report<'a> = dyn Fn(&str, u64) -> Result<()> + 'a;

#[derive(Deserialize, serde::Serialize)]
struct Entry {
    path: String,
    bytes: u64,
    sha256: String,
}

#[derive(Deserialize, serde::Serialize)]
pub struct Release {
    #[serde(default, rename = "modId")]
    pub mod_id: Option<String>,
    pub url: String,
    pub sha256: String,
    bytes: u64,
    version: String,
    files: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Plan {
    Current {
        existed: Vec<bool>,
        release: Release,
    },
    Legacy(Vec<bool>),
}

impl Release {
    pub fn validate(&self) -> Result<()> {
        let zip = self.url.strip_prefix("https://r2.retii.dev/").unwrap_or("");
        ensure!(
            zip.ends_with(".zip")
                && zip.split('/').all(|segment| !segment.is_empty()
                    && segment != "."
                    && segment != ".."
                    && segment
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))),
            "Nieprawidłowy adres ZIP."
        );
        let valid_hash = |s: &str| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit());
        ensure!(
            valid_hash(&self.sha256) && (1..=8_589_934_592).contains(&self.bytes),
            "Nieprawidłowe dane ZIP."
        );
        let mut seen = std::collections::HashSet::new();
        let mut total = 0u64;
        for entry in &self.files {
            let (folder, name) = entry
                .path
                .split_once('/')
                .context("Nieprawidłowa ścieżka")?;
            let stem = name.split('.').next().unwrap_or("").trim().to_uppercase();
            ensure!(
                ((folder == "Paks" && name.to_ascii_lowercase().ends_with("_p.pak"))
                    || (folder == "Movies" && name.ends_with(".mp4")))
                    && name.len() <= 200
                    && !stem.is_empty()
                    && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                    && !(stem.len() == 4
                        && (stem.starts_with("COM") || stem.starts_with("LPT"))
                        && stem.as_bytes()[3].is_ascii_digit())
                    && name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_ .-()".contains(&c))
                    && seen.insert(entry.path.to_ascii_lowercase())
                    && valid_hash(&entry.sha256),
                "Nieprawidłowy plik wydania."
            );
            total = total.saturating_add(entry.bytes);
        }
        ensure!(
            total <= 17_179_869_184 && self.files.iter().any(|e| e.path.starts_with("Paks/")),
            "Nieprawidłowa lista plików."
        );
        Ok(())
    }
}

fn entries() -> Vec<Entry> {
    serde_json::from_str(include_str!("../release.json")).expect("release.json")
}

fn safe_path(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(
                meta.file_attributes() & 0x400 == 0,
                "Wykryto dowiązanie w folderze gry."
            );
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn project(root: &Path) -> Option<(u8, &'static crate::layout::Rules)> {
    crate::layout::current().project(root.parent()?.file_name()?)
}

fn is_chapter_one(root: &Path) -> bool {
    matches!(project(root), Some((1, _)))
}

fn content_chapter(root: &Path) -> Option<u8> {
    if !root.file_name()?.eq_ignore_ascii_case("Content") {
        return None;
    }
    let (chapter, rules) = project(root)?;
    let markers = &rules.markers;
    let paks = root.join("Paks");
    let movies = root.join("Movies");
    if !safe_path(&paks).ok()? || !safe_path(&movies).ok()? || !movies.is_dir() {
        return None;
    }
    markers
        .iter()
        .any(|name| paks.join(name).is_file())
        .then_some(chapter)
}

pub fn scan(start: &Path) -> [Option<PathBuf>; 3] {
    use std::collections::VecDeque;
    let mut found = [None, None, None];
    for (index, rules) in crate::layout::current().rules().into_iter().enumerate() {
        found[index] = rules.paths.iter().find_map(|path| {
            let mut dir = start.to_owned();
            for component in path.split('/') {
                dir.push(component);
                if !safe_path(&dir).ok()? {
                    return None;
                }
            }
            (content_chapter(&dir) == Some(index as u8 + 1)).then_some(dir)
        });
    }
    if found[0].is_some() && found[1].is_some() {
        return found;
    }
    let mut pending = VecDeque::from([start.to_owned()]);
    while let Some(dir) = pending.pop_front() {
        if let Some(chapter) = content_chapter(&dir) {
            found[usize::from(chapter - 1)].get_or_insert(dir);
            if found[0].is_some() && found[1].is_some() {
                break;
            }
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut children = entries
            .flatten()
            .filter_map(|entry| {
                let metadata = entry.metadata().ok()?;
                (metadata.is_dir() && metadata.file_attributes() & 0x400 == 0).then(|| entry.path())
            })
            .collect::<Vec<_>>();
        children.sort();
        pending.extend(children);
    }
    found
}

pub fn locate_chapter(start: &Path, chapter: u8) -> Option<PathBuf> {
    match chapter {
        1 | 2 => scan(start)[usize::from(chapter - 1)].take(),
        _ => None,
    }
}

fn backup(root: &Path) -> PathBuf {
    root.parent().unwrap().join(if is_chapter_one(root) {
        ".fabryka-modow-ch1"
    } else {
        BACKUP
    })
}

fn validate(root: &Path) -> Result<()> {
    ensure!(
        content_chapter(root).is_some(),
        "Nie znaleziono plików rozdziału."
    );
    if is_chapter_one(root) {
        for dir in root.ancestors().skip(1).take(2) {
            safe_path(dir)?;
        }
    }
    for dir in [
        root.to_owned(),
        root.join("Paks"),
        root.join("Movies"),
        backup(root),
    ] {
        safe_path(&dir)?;
    }
    Ok(())
}

pub fn installed_info(root: &Path) -> Option<(String, String, String)> {
    let dir = backup(root);
    let path = dir.join("plan.json");
    if !dir.join("installed").is_file()
        || !safe_path(&dir).ok()?
        || !safe_path(&path).ok()?
        || path.metadata().ok()?.len() > 131072
    {
        return None;
    }
    match serde_json::from_slice(&fs::read(path).ok()?).ok()? {
        Plan::Current { release, .. } => Some((
            release.sha256,
            release.version,
            release.mod_id.unwrap_or_else(|| {
                if is_chapter_one(root) {
                    "ch1".into()
                } else {
                    "ch2".into()
                }
            }),
        )),
        Plan::Legacy(_) => Some((
            "9631113d8f01560c9a96e7a6af3fa5fa99e54c3c4c4cf755dadfab97abed0873".into(),
            "1.1".into(),
            "ch2".into(),
        )),
    }
}

pub fn state(root: &Path) -> &'static str {
    let dir = backup(root);
    if previous(root).exists() {
        "recovery"
    } else if dir.join("installed").is_file() {
        "installed"
    } else if dir.exists() {
        "recovery"
    } else if project(root).is_some_and(|(_, rules)| {
        rules
            .manual_paks
            .iter()
            .any(|name| root.join("Paks").join(name).is_file())
    }) {
        "manual"
    } else {
        "ready"
    }
}

fn digest(
    mut input: impl Read,
    mut output: impl Write,
    limit: u64,
    mut progress: impl FnMut(u64) -> Result<()>,
) -> Result<String> {
    let mut sha = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];
    let mut total = 0;
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        ensure!(total <= limit, "Plik przekracza oczekiwany rozmiar.");
        progress(total)?;
        sha.update(&buffer[..n]);
        output.write_all(&buffer[..n])?;
    }
    ensure!(total == limit, "Niepełny plik. Pobierz wydanie ponownie.");
    Ok(format!("{:x}", sha.finalize()))
}

fn verification<'a>(
    list: &[Entry],
    stage: &'static str,
    from: u64,
    to: u64,
    report: &'a Report<'_>,
) -> impl FnMut(u64) -> Result<()> + 'a {
    let total = list.iter().map(|f| f.bytes).sum::<u64>().max(1);
    let mut last = None;
    move |count| {
        let percent = from + count * (to - from) / total;
        if last != Some(percent) {
            report(stage, percent)?;
            last = Some(percent);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, serde::Serialize)]
pub struct Transfer {
    download: f64,
    write: f64,
    seconds: u64,
    remaining: u64,
}
type OnTransfer<'a> = dyn Fn(u64, Transfer) -> Result<()> + 'a;

fn check_space(root: &Path, required: u64) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<_> = root.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    if unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    ensure!(
        free >= required,
        "Za mało miejsca. Potrzeba {} MB, wolne {} MB.",
        required.div_ceil(1000000),
        free / 1000000
    );
    Ok(())
}

fn partial_path(root: &Path, hash: &str) -> Result<std::path::PathBuf> {
    ensure!(
        hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()),
        "Nieprawidłowa suma ZIP."
    );
    Ok(root.with_file_name(format!(".fm-{hash}.part")))
}

pub fn discard_partial(root: &Path, hash: &str) -> Result<()> {
    validate(root)?;
    let path = partial_path(root, hash)?;
    if safe_path(&path)? {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn archive<R: Read>(
    release: &Release,
    source: impl FnOnce(u64) -> Result<(R, bool)>,
    path: &Path,
    extra: u64,
    report: &Report,
    transfer: &OnTransfer,
) -> Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    let disk = path.parent().unwrap();
    safe_path(path)?;
    let mut file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .share_mode(0)
        .open(path)?;
    let mut received = file.metadata()?.len();
    if received > release.bytes {
        file.set_len(0)?;
        received = 0;
    }
    let required = release.files.iter().map(|e| e.bytes).sum::<u64>() + extra + 67108864;
    check_space(disk, required + release.bytes - received)?;
    if received < release.bytes {
        if received > 0 {
            report("Wznawianie pobierania", received * 65 / release.bytes)?;
        }
        let (mut input, resumed) = source(received)?;
        if !resumed && received > 0 {
            check_space(disk, required + release.bytes)?;
            file.set_len(0)?;
            received = 0;
        }
        file.seek(std::io::SeekFrom::End(0))?;
        let mut writer = std::io::BufWriter::with_capacity(512 * 1024, &file);
        let mut since = Instant::now();
        let mut written = received;
        let mut average = 0.0;
        let mut n = received;
        let mut buf = vec![0; 256 * 1024];
        while n < release.bytes {
            let len = input.read(&mut buf)?;
            ensure!(
                len > 0,
                "Przerwano pobieranie. Spróbuj ponownie, aby je wznowić."
            );
            n += len as u64;
            ensure!(n <= release.bytes, "Nieprawidłowy rozmiar ZIP.");
            writer.write_all(&buf[..len])?;
            let elapsed = since.elapsed().as_secs_f64();
            if elapsed >= 0.75 {
                let flushed = file.metadata()?.len();
                let speed = (n - received) as f64 / elapsed;
                average = if average == 0.0 {
                    speed
                } else {
                    average * 0.65 + speed * 0.35
                };
                let remaining = release.bytes - n;
                transfer(
                    n * 65 / release.bytes,
                    Transfer {
                        download: speed / 1e6,
                        write: (flushed - written) as f64 / elapsed / 1e6,
                        seconds: (remaining as f64 / average).ceil() as u64,
                        remaining,
                    },
                )?;
                written = flushed;
                received = n;
                since = Instant::now();
            }
        }
        writer.flush()?;
    }
    file.rewind()?;
    let mut last = None;
    let hash = digest(&mut file, std::io::sink(), release.bytes, |n| {
        let p = 65 + n * 3 / release.bytes;
        if last != Some(p) {
            report("Sprawdzanie archiwum", p)?;
            last = Some(p);
        }
        Ok(())
    })?;
    if !hash.eq_ignore_ascii_case(&release.sha256) {
        drop(file);
        fs::remove_file(path)?;
        bail!("Nieprawidłowa suma ZIP. Ponów pobieranie.");
    }
    file.rewind()?;
    Ok(file)
}

pub fn install(
    release: &Release,
    root: &Path,
    report: &Report,
    transfer: &OnTransfer,
) -> Result<()> {
    install_from(release, root, report, transfer, |offset| {
        let mut request = ureq::Agent::config_builder()
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_body(Some(Duration::from_secs(3600)))
            .build()
            .new_agent()
            .get(&release.url)
            .header("Accept-Encoding", "identity");
        if offset > 0 {
            request = request.header("Range", format!("bytes={offset}-"));
        }
        let response = request.call().context("Nie udało się pobrać dubbingu")?;
        let resumed = response.status().as_u16() == 206;
        if resumed {
            let expected = format!("bytes {}-{}/{}", offset, release.bytes - 1, release.bytes);
            ensure!(
                response
                    .headers()
                    .get("content-range")
                    .is_some_and(|v| v == expected.as_str()),
                "Nieprawidłowy zakres pobierania."
            );
        } else {
            ensure!(response.status().as_u16() == 200, "Brak pliku dubbingu.");
        }
        Ok((response.into_body().into_reader(), resumed))
    })
}
fn install_from<R: Read>(
    release: &Release,
    root: &Path,
    report: &Report,
    transfer: &OnTransfer,
    source: impl FnOnce(u64) -> Result<(R, bool)>,
) -> Result<()> {
    validate(root)?;
    release.validate()?;
    let updating = state(root) == "installed";
    ensure!(
        updating || state(root) == "ready",
        "Wykryto istniejącą instalację. Odśwież stan gry."
    );
    let dir = backup(root);
    let work = tempfile::Builder::new()
        .prefix(".fm-stage-")
        .tempdir_in(root.parent().unwrap())?;
    let list = &release.files;
    report("Pobieranie dubbingu", 0)?;
    let partial = partial_path(root, &release.sha256)?;
    let mut extra = 0u64;
    if updating {
        let (flags, _) = read_plan(&dir)?;
        for (i, exists) in flags.iter().enumerate() {
            if *exists {
                let saved = dir.join(i.to_string());
                ensure!(
                    safe_path(&saved)? && saved.is_file(),
                    "Brak kopii oryginału."
                );
                extra = extra
                    .checked_add(saved.metadata()?.len())
                    .context("Za duża kopia")?;
            }
        }
    }
    let mut zip = ZipArchive::new(archive(release, source, &partial, extra, report, transfer)?)?;
    let mut progress = verification(list, "Sprawdzanie plików", 68, 97, report);
    let mut verified = 0;
    for (i, entry) in list.iter().enumerate() {
        progress(verified)?;
        let part = zip.by_name(&entry.path)?;
        let mut out = File::create(work.path().join(i.to_string()))?;
        ensure!(
            digest(part, &mut out, entry.bytes, |n| progress(verified + n))?
                == entry.sha256.to_ascii_lowercase(),
            "Nieprawidłowa zawartość pliku {}",
            entry.path
        );
        out.sync_all()?;
        verified += entry.bytes;
    }
    drop(zip);
    validate(root)?;
    report("Tworzenie kopii zapasowej", 98)?;

    ensure!(
        state(root) == if updating { "installed" } else { "ready" },
        "Zmieniono stan gry."
    );
    if updating {
        let prev = previous(root);
        fs::rename(&dir, &prev)?;
        let outcome = stage_previous(root, &prev).and_then(|_| commit(root, release, &work));
        if let Err(err) = outcome {
            recover(root)?;
            return Err(err);
        }
        finish_previous(root)?;
    } else {
        commit(root, release, &work)?;
    }
    let _ = fs::remove_file(partial);
    Ok(())
}

fn previous(root: &Path) -> PathBuf {
    root.with_file_name(if is_chapter_one(root) {
        ".fm-previous-ch1"
    } else {
        ".fm-previous-ch2"
    })
}

fn read_plan(dir: &Path) -> Result<(Vec<bool>, Vec<Entry>)> {
    ensure!(safe_path(dir)?, "Brak kopii.");
    let plan = dir.join("plan.json");

    ensure!(
        safe_path(&plan)? && plan.metadata()?.len() <= 131072,
        "Brak prawidłowego planu przywracania."
    );
    let (existed, list) = match serde_json::from_slice(&fs::read(&plan)?)? {
        Plan::Legacy(flags) => (flags, entries()),
        Plan::Current { existed, release } => {
            release.validate()?;
            (existed, release.files)
        }
    };
    ensure!(existed.len() == list.len(), "Nieprawidłowa kopia zapasowa.");

    Ok((existed, list))
}

fn matches_entry(path: &Path, e: &Entry, progress: impl FnMut(u64) -> Result<()>) -> Result<bool> {
    if !safe_path(path)? {
        return Ok(false);
    }
    let file = File::open(path)?;
    Ok(file.metadata()?.len() == e.bytes
        && digest(file, std::io::sink(), e.bytes, progress)?.eq_ignore_ascii_case(&e.sha256))
}

pub fn matches_release(root: &Path, release: &Release, report: &Report) -> Result<bool> {
    validate(root)?;
    release.validate()?;
    let mut progress = verification(&release.files, "Weryfikacja dubbingu", 0, 97, report);
    let mut offset = 0;
    for e in &release.files {
        progress(offset)?;
        if !matches_entry(&root.join(&e.path), e, |n| progress(offset + n))? {
            return Ok(false);
        }
        offset += e.bytes;
    }
    Ok(true)
}

fn stage_previous(root: &Path, prev: &Path) -> Result<()> {
    let (flags, list) = read_plan(prev)?;
    for (i, e) in list.iter().enumerate() {
        let target = root.join(&e.path);
        if safe_path(&target)? {
            ensure!(target.is_file(), "Nieprawidłowy plik gry.");
            fs::rename(&target, prev.join(format!("live-{i}")))?;
        } else {
            File::create_new(prev.join(format!("missing-{i}")))?;
        }
        if flags[i] {
            fs::copy(prev.join(i.to_string()), target)?;
        }
    }
    Ok(())
}

fn finish_previous(root: &Path) -> Result<()> {
    let prev = previous(root);
    let (_, list) = read_plan(&prev)?;
    let temp = tempfile::Builder::new()
        .prefix(".fm-edits-")
        .tempdir_in(root.parent().unwrap())?
        .keep();
    for (i, e) in list.iter().enumerate() {
        let live = prev.join(format!("live-{i}"));
        if safe_path(&live)? && !matches_entry(&live, e, |_| Ok(()))? {
            let to = temp.join(&e.path);
            fs::create_dir_all(to.parent().unwrap())?;
            fs::rename(live, to)?;
        }
    }
    let discard = tempfile::tempdir_in(root.parent().unwrap())?;
    fs::rename(prev, discard.path().join("old"))?;
    let _ = fs::remove_dir(temp);
    Ok(())
}

fn recover(root: &Path) -> Result<()> {
    let prev = previous(root);
    let (flags, list) = read_plan(&prev)?;
    let dir = backup(root);
    if safe_path(&dir)? {
        if dir.join("installed").is_file() {
            return finish_previous(root);
        }
        if dir.join("plan.json").is_file() {
            restore_current(root, &|_, _| Ok(()))?;
        } else {
            fs::remove_dir(&dir)?;
        }
    }
    for (i, e) in list.iter().enumerate() {
        let target = root.join(&e.path);
        let live = prev.join(format!("live-{i}"));
        if safe_path(&live)? {
            safe_path(&target)?;
            fs::rename(live, target)?;
        } else if safe_path(&prev.join(format!("missing-{i}")))? {
            if flags[i] && safe_path(&target)? {
                fs::remove_file(target)?;
            }
            fs::remove_file(prev.join(format!("missing-{i}")))?;
        }
    }
    fs::rename(prev, dir)?;
    Ok(())
}

fn commit(root: &Path, release: &Release, work: &tempfile::TempDir) -> Result<()> {
    let dir = backup(root);
    let list = &release.files;
    let mut existed = Vec::new();
    for entry in list {
        let path = root.join(&entry.path);
        let exists = safe_path(&path)?;
        ensure!(!exists || path.is_file(), "Nieprawidłowy plik gry.");
        ensure!(
            !exists || !entry.path.starts_with("Paks/"),
            "Usuń ręcznie zainstalowany pakiet przed instalacją."
        );
        existed.push(exists);
    }
    ensure!(!dir.exists(), "Zmieniono pliki gry. Spróbuj ponownie.");
    let plan = work.path().join("plan.json");
    fs::write(
        &plan,
        serde_json::to_vec(&serde_json::json!({"existed":existed,"release":release}))?,
    )?;
    ensure!(plan.metadata()?.len() <= 131072, "Za duży plan instalacji.");
    fs::create_dir(&dir)?;
    if let Err(e) = fs::rename(plan, dir.join("plan.json")) {
        let _ = fs::remove_dir(&dir);
        return Err(e.into());
    }
    let result = (|| -> Result<()> {
        for (i, entry) in list.iter().enumerate() {
            let path = root.join(&entry.path);
            if existed[i] {
                fs::rename(&path, dir.join(i.to_string()))?;
            }
            ensure!(
                !path.try_exists()?,
                "Plik gry zmienił się podczas instalacji."
            );
            fs::rename(work.path().join(i.to_string()), path)?;
        }
        File::create(dir.join("installed"))?;
        Ok(())
    })();
    if let Err(err) = result {
        restore_current(root, &|_, _| Ok(()))
            .context("Instalacja przerwana. Wybierz przywracanie plików")?;
        return Err(err.context("Cofnięto instalację. Spróbuj ponownie"));
    }
    Ok(())
}

pub fn restore(root: &Path, report: &Report) -> Result<()> {
    validate(root)?;
    if safe_path(&previous(root))? {
        report("Odzyskiwanie instalacji", 98)?;
        return recover(root);
    }
    restore_current(root, report)
}
fn restore_current(root: &Path, report: &Report) -> Result<()> {
    let dir = backup(root);
    let plan = dir.join("plan.json");
    let done = dir.join("installed");
    let (existed, list) = read_plan(&dir)?;
    let complete = safe_path(&done)?;
    let mut actions = Vec::new();
    let mut progress = verification(&list, "Sprawdzanie instalacji", 0, 97, report);
    let mut verified = 0;
    for (i, entry) in list.iter().enumerate() {
        let offset = verified;
        progress(offset)?;
        verified += entry.bytes;
        let original = dir.join(i.to_string());
        let target = root.join(&entry.path);
        let saved = safe_path(&original)?;
        ensure!(
            !saved || (existed[i] && original.is_file()),
            "Nieprawidłowa kopia zapasowa."
        );
        if existed[i] && !saved {
            ensure!(!complete, "Brak kopii pliku {}.", entry.path);
            continue;
        }
        let present = safe_path(&target)?;
        if present {
            let file = File::open(&target)?;
            if file.metadata()?.len() != entry.bytes
                || digest(file, std::io::sink(), entry.bytes, |n| progress(offset + n))?
                    != entry.sha256.to_ascii_lowercase()
            {
                bail!(
                    "Plik {} został zmieniony poza launcherem. Zachowano plik i kopię zapasową.",
                    entry.path
                );
            }
        }
        actions.push((target, original, present, saved));
    }
    report("Przywracanie plików gry", 98)?;
    if complete {
        fs::remove_file(done)?;
    }
    for (target, original, present, saved) in actions {
        if present {
            fs::remove_file(&target)?;
        }
        if saved {
            fs::rename(original, target)?;
        }
    }
    fs::remove_file(plan)?;
    fs::remove_dir(dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_repair_update_and_rollback() -> Result<()> {
        let (_sandbox, root) = game();
        let movie = root.join("Movies/intro.mp4");
        fs::write(&movie, b"original")?;
        let report = |_: &str, _: u64| Ok(());
        let transfer = |_: u64, _: Transfer| Ok(());
        assert!(check_space(&root, u64::MAX).is_err());
        let mut r = fixture();
        let partial = partial_path(&root, &r.sha256)?;
        fs::write(&partial, b"partial")?;
        assert!(discard_partial(&root, "../other").is_err());
        assert!(partial.exists());
        discard_partial(&root, &r.sha256)?;
        assert!(!partial.exists());
        for version in ["1.1", "1.2"] {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            r.version = version.into();
            r.files.clear();
            for path in [format!("Paks/v{version}_P.pak"), "Movies/intro.mp4".into()] {
                zip.start_file(&path, zip::write::SimpleFileOptions::default())?;
                zip.write_all(version.as_bytes())?;
                r.files.push(Entry {
                    path,
                    bytes: 3,
                    sha256: format!("{:x}", Sha256::digest(version.as_bytes())),
                });
            }
            let data = zip.finish()?.into_inner();
            r.sha256 = format!("{:x}", Sha256::digest(&data));
            r.bytes = data.len() as u64;
            assert!(
                install_from(&r, &root, &report, &transfer, |_| Ok((&data[..20], false))).is_err()
            );
            install_from(&r, &root, &report, &transfer, |offset| {
                assert_eq!(offset, 20);
                Ok((&data[20..], true))
            })?;
            assert!(matches_release(&root, &r, &report)?);
            fs::write(&movie, b"bad")?;
            assert!(!matches_release(&root, &r, &report)?);
            fs::remove_file(root.join(&r.files[0].path))?;
            install_from(&r, &root, &report, &transfer, |_| {
                Ok((data.as_slice(), false))
            })?;
            assert!(matches_release(&root, &r, &report)?);
            fs::rename(backup(&root), previous(&root))?;
            stage_previous(&root, &previous(&root))?;
            assert_eq!(state(&root), "recovery");
            restore(&root, &report)?;
            assert!(matches_release(&root, &r, &report)?);
        }
        assert!(!root.join("Paks/v1.1_P.pak").exists());
        restore(&root, &report)?;
        assert_eq!(fs::read(movie)?, b"original");
        Ok(())
    }
    #[test]
    #[ignore = "requires Chapter 1 Christmas release ZIP and catalog"]
    fn chapter_one_christmas_round_trip() -> Result<()> {
        let zip = std::env::var("FM_TEST_CHRISTMAS_ARCHIVE")?;
        let catalog: serde_json::Value =
            serde_json::from_slice(&fs::read(std::env::var("FM_TEST_CATALOG")?)?)?;
        let release: Release =
            serde_json::from_value(catalog["games"][0]["mods"][0]["release"].clone())?;
        let (sandbox, chapter_two) = game();
        let chapter_one = sandbox
            .path()
            .join("WindowsNoEditor/Poppy_Playtime/Content");
        fs::create_dir_all(chapter_one.join("Paks"))?;
        fs::create_dir_all(chapter_one.join("Movies"))?;
        fs::write(
            chapter_one.join("Paks/pakchunk0-WindowsNoEditor.pak"),
            b"original pak",
        )?;
        let movie = chapter_one.join("Movies/Intro.mp4");
        fs::write(&movie, b"original movie")?;
        assert_eq!(locate_chapter(sandbox.path(), 1), Some(chapter_one.clone()));
        assert_eq!(locate_chapter(sandbox.path(), 2), Some(chapter_two.clone()));
        let report = |_: &str, _: u64| Ok(());
        install_from(&release, &chapter_one, &report, &|_, _| Ok(()), |_| {
            Ok((File::open(&zip)?, false))
        })?;
        assert!(matches_release(&chapter_one, &release, &report)?);
        assert_eq!(state(&chapter_two), "ready");
        restore(&chapter_one, &report)?;
        assert_eq!(fs::read(movie)?, b"original movie");
        assert_eq!(state(&chapter_one), "ready");
        Ok(())
    }

    fn fixture() -> Release {
        Release {
            mod_id: None,
            url: "https://r2.retii.dev/test.zip".into(),
            version: "1.1".into(),
            sha256: "9631113d8f01560c9a96e7a6af3fa5fa99e54c3c4c4cf755dadfab97abed0873".into(),
            bytes: 1_283_165_610,
            files: entries(),
        }
    }
    #[test]
    fn rejects_unsafe_data() {
        let mut release = fixture();
        release.validate().unwrap();
        release.url = "https://r2.retii.dev/pp/ch2/test.zip".into();
        release.validate().unwrap();
        let mut bad = fixture();
        bad.url = "https://r2.retii.dev/../test.zip".into();
        assert!(bad.validate().is_err());
        release.files[0].path = "Paks/../evil_P.pak".into();
        assert!(release.validate().is_err());
    }
    fn game() -> (tempfile::TempDir, PathBuf) {
        let sandbox = tempfile::tempdir().unwrap();
        let content = sandbox.path().join("Playtime4_Prototype/ch2_pro/Content");
        fs::create_dir_all(content.join("Movies")).unwrap();
        fs::create_dir_all(content.join("Paks")).unwrap();
        fs::write(content.join("Paks/ch2_pro-Windows.pak"), b"original").unwrap();
        (sandbox, content)
    }

    #[test]
    fn nested_chapters() {
        let sandbox = tempfile::tempdir().unwrap();
        let base = sandbox.path().join("Poppy Playtime");
        let one = base.join("extra/archives/pc/Poppy_Playtime/Content");
        let two = base.join("WindowsNoEditor/Playtime_Prototype4/Content");
        let other = base.join("Launcher/Content");
        for dir in [&one, &two, &other] {
            fs::create_dir_all(dir.join("Paks")).unwrap();
            fs::create_dir_all(dir.join("Movies")).unwrap();
            fs::write(dir.join("Paks/pakchunk0-WindowsNoEditor.pak"), b"game").unwrap();
        }
        assert_eq!(scan(&base), [Some(one.clone()), Some(two.clone()), None]);
        assert_eq!(locate_chapter(&base, 2), Some(two.clone()));
        assert!(content_chapter(&other).is_none());
        fs::remove_dir(two.join("Movies")).unwrap();
        assert_eq!(scan(&base), [Some(one), None, None]);
    }

    #[test]
    fn steam_chapter_two() {
        let sandbox = tempfile::tempdir().unwrap();
        let content = sandbox
            .path()
            .join("Playtime_Prototype4/Playtime_Prototype4/Content");
        fs::create_dir_all(content.join("Movies")).unwrap();
        fs::create_dir_all(content.join("Paks")).unwrap();
        assert!(locate_chapter(sandbox.path(), 2).is_none());
        fs::write(
            content.join("Paks/Playtime_Prototype4-WindowsNoEditor.pak"),
            b"game",
        )
        .unwrap();
        assert_eq!(locate_chapter(sandbox.path(), 2).as_ref(), Some(&content));
        validate(&content).unwrap();
    }
    #[test]
    fn paths_and_bad_archive() {
        let (sandbox, content) = game();
        assert_eq!(locate_chapter(sandbox.path(), 2), Some(content.clone()));
        assert_eq!(locate_chapter(&content, 2), Some(content.clone()));
        assert!(locate_chapter(&sandbox.path().join("WindowsNoEditor"), 2).is_none());
        let zip = sandbox.path().join("wrong.zip");
        fs::write(&zip, b"wrong").unwrap();
        assert!(install_from(
            &fixture(),
            &content,
            &|_, _| Ok(()),
            &|_, _| Ok(()),
            |_| Ok((File::open(&zip)?, false))
        )
        .is_err());
        assert_eq!(state(&content), "ready");
        fs::write(content.join(&entries()[0].path), b"manual").unwrap();
        assert_eq!(state(&content), "manual");
        assert!(restore(&content, &|_, _| Ok(())).is_err());
    }

    #[test]
    #[ignore = "requires FM_TEST_ARCHIVE"]
    fn real_release_round_trip() -> Result<()> {
        let (_sandbox, content) = game();
        let archive = PathBuf::from(std::env::var("FM_TEST_ARCHIVE")?);
        let files = entries();
        let movie = content.join(&files[1].path);
        fs::write(&movie, b"original movie")?;
        let report = |_: &str, _: u64| Ok(());
        install_from(
            &fixture(),
            &content,
            &report,
            &|_, stats| {
                assert!(stats.download > 0.0);
                Ok(())
            },
            |_| Ok((File::open(&archive)?, false)),
        )?;
        assert_eq!(state(&content), "installed");
        assert_eq!(
            installed_info(&content).map(|v| v.0),
            Some(fixture().sha256)
        );
        for file in &files {
            assert_eq!(content.join(&file.path).metadata()?.len(), file.bytes);
        }
        let saved = content.with_file_name("edited");
        fs::rename(&movie, &saved)?;
        fs::write(&movie, b"external edit")?;
        assert!(restore(&content, &report).is_err());
        assert_eq!(fs::read(&movie)?, b"external edit");
        fs::rename(saved, &movie)?;
        restore(&content, &report)?;
        assert_eq!(state(&content), "ready");
        assert_eq!(fs::read(movie)?, b"original movie");
        assert_eq!(
            fs::read(content.join("Paks/ch2_pro-Windows.pak"))?,
            b"original"
        );
        assert!(!content.join(&files[0].path).exists());
        Ok(())
    }
}