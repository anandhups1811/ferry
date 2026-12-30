//! Plan the whole selection before copying. This catches unsupported entries,
//! path tricks and folder loops up front and gives a meaningful byte total.
use crate::phone::{Item, Phone, Place, ROOT, Result};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, SystemTime},
};

pub fn component(name: &str) -> Result<()> {
    if name.is_empty()
        || matches!(name, "." | "..")
        || name.contains(['/', '\0'])
        || name.chars().any(char::is_control)
    {
        return Err(format!(
            "Unsafe or unsupported filename {name:?}. Rename it and try again."
        ));
    }
    Ok(())
}
pub fn phone_name(name: &str) -> Result<()> {
    component(name)?;
    if name.encode_utf16().count() > 254
        || name.len() > 255
        || name.trim().is_empty()
        || name.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
    {
        return Err(format!(
            "Rename “{name}” to a shorter name without special characters."
        ));
    }
    Ok(())
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> String + '_ {
    move |e| format!("{} — {e}", path.display())
}

fn available(
    name: &str,
    folder: bool,
    mut taken: impl FnMut(&str) -> Result<bool>,
) -> Result<String> {
    if !taken(name)? {
        return Ok(name.to_owned());
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !folder && !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (name, String::new()),
    };
    for i in 2..=10000 {
        let candidate = format!("{stem} ({i}){ext}");
        if !taken(&candidate)? {
            return Ok(candidate);
        }
    }
    Err(format!(
        "Too many copies of “{name}”. Choose another destination."
    ))
}

enum From {
    Mac(PathBuf),
    Phone(u32),
}
struct Node {
    from: From,
    name: String,
    size: u64,
    modified: i64,
    children: Option<Vec<Node>>,
}

#[derive(Default, Serialize, Debug)]
pub struct Report {
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
    pub renamed: u64,
    pub saved: Vec<PathBuf>,
}
#[derive(Serialize)]
pub struct Update<'a> {
    pub name: &'a str,
    pub done: u64,
    pub total: u64,
    pub index: u64,
    pub count: u64,
}

pub struct Job<'a> {
    pub phone: &'a mut dyn Phone,
    pub cancel: &'a AtomicBool,
    pub report: Report,
    notify: &'a mut dyn FnMut(Update),
    last: Option<Instant>,
    total: u64,
    count: u64,
}
impl<'a> Job<'a> {
    pub fn new(
        phone: &'a mut dyn Phone,
        cancel: &'a AtomicBool,
        notify: &'a mut dyn FnMut(Update),
    ) -> Self {
        Self {
            phone,
            cancel,
            notify,
            report: Report::default(),
            last: None,
            total: 0,
            count: 0,
        }
    }
    fn check(&self, depth: usize) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err("Transfer cancelled.".into());
        }
        if depth > 128 {
            return Err("This folder is nested too deeply to copy.".into());
        }
        Ok(())
    }
    fn count_file(&mut self, size: u64) -> Result<()> {
        self.count += 1;
        self.total = self
            .total
            .checked_add(size)
            .ok_or("Invalid file size reported by the device.")?;
        Ok(())
    }
    fn plan_phone(
        &mut self,
        place: Place,
        item: Item,
        depth: usize,
        seen: &mut HashSet<u32>,
    ) -> Result<Node> {
        self.check(depth)?;
        component(&item.name)?;
        if item.id == ROOT || item.id == 0 || !seen.insert(item.id) {
            return Err(
                "The phone returned a duplicate or invalid file ID. Refresh and retry.".into(),
            );
        }
        let children = if item.folder {
            let sub = place.child(item.id);
            let mut children = vec![];
            for child in self.phone.list(sub)? {
                children.push(self.plan_phone(sub, child, depth + 1, seen)?)
            }
            Some(children)
        } else {
            self.count_file(item.size)?;
            None
        };
        Ok(Node {
            from: From::Phone(item.id),
            name: item.name,
            size: item.size,
            modified: item.modified,
            children,
        })
    }
    fn plan_mac(&mut self, path: &Path, depth: usize) -> Result<Node> {
        self.check(depth)?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Select a named file or folder.")?;
        phone_name(name)?;
        let metadata = fs::symlink_metadata(path).map_err(io(path))?;
        let children = if metadata.is_dir() {
            let mut children = vec![];
            for entry in fs::read_dir(path).map_err(io(path))? {
                let entry = entry.map_err(io(path))?;
                if entry.file_name() == ".DS_Store" {
                    continue;
                }
                children.push(self.plan_mac(&entry.path(), depth + 1)?);
            }
            Some(children)
        } else if metadata.is_file() {
            self.count_file(metadata.len())?;
            None
        } else {
            return Err(format!(
                "“{name}” is a link or special file. Select regular files and folders only."
            ));
        };
        Ok(Node {
            from: From::Mac(path.to_owned()),
            name: name.into(),
            size: metadata.len(),
            modified: 0,
            children,
        })
    }

    pub fn download(&mut self, place: Place, items: Vec<Item>, dest: &Path) -> Result<()> {
        let mut nodes = vec![];
        let mut seen = HashSet::new();
        for item in items {
            nodes.push(self.plan_phone(place, item, 0, &mut seen)?);
        }
        self.write_mac(dest, nodes, true)
    }
    fn write_mac(&mut self, dest: &Path, nodes: Vec<Node>, root: bool) -> Result<()> {
        for n in nodes {
            self.check(0)?;
            let filename = available(&n.name, n.children.is_some(), |s| {
                let target = dest.join(s);
                match fs::symlink_metadata(&target) {
                    Ok(_) => Ok(true),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
                    Err(e) => Err(io(&target)(e)),
                }
            })?;
            if filename != n.name {
                self.report.renamed += 1
            }
            let path = dest.join(&filename);
            if let Some(children) = n.children {
                fs::create_dir(&path).map_err(io(&path))?;
                self.report.folders += 1;
                if root {
                    self.report.saved.push(path.clone())
                }
                self.write_mac(&path, children, false)?;
            } else if let From::Phone(id) = n.from {
                let tmp = tempfile::Builder::new()
                    .prefix(".ferry-")
                    .tempfile_in(dest)
                    .map_err(io(&path))?;
                self.stream(&filename, n.size, |p, cb| p.receive(id, tmp.as_file(), cb))?;
                let file = tmp.as_file();
                let actual = file.metadata().map_err(io(&path))?.len();
                if actual != n.size {
                    return Err(format!(
                        "Incomplete copy of “{filename}”. Expected {} bytes and received {actual}.",
                        n.size
                    ));
                }
                if n.modified > 0 {
                    if let Some(time) =
                        SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(n.modified as u64))
                    {
                        let _ = file.set_modified(time);
                    }
                }
                file.sync_all().map_err(io(&path))?;
                tmp.persist_noclobber(&path)
                    .map_err(|e| io(&path)(e.error))?;
                if root {
                    self.report.saved.push(path)
                }
                self.report.files += 1;
                self.report.bytes += n.size;
            }
        }
        Ok(())
    }
    pub fn upload(&mut self, place: Place, paths: &[PathBuf], free: Option<u64>) -> Result<()> {
        let mut nodes = vec![];
        for path in paths {
            nodes.push(self.plan_mac(path, 0)?);
        }
        if free.is_some_and(|space| space < self.total) {
            return Err("There isn’t enough free space on this storage.".into());
        }
        self.write_phone(place, nodes)
    }
    fn write_phone(&mut self, place: Place, nodes: Vec<Node>) -> Result<()> {
        self.check(0)?;
        if nodes.is_empty() {
            return Ok(());
        }
        let mut taken: HashSet<_> = self
            .phone
            .list(place)?
            .into_iter()
            .map(|item| item.name.to_lowercase())
            .collect();
        for n in nodes {
            self.check(0)?;
            let name = available(&n.name, n.children.is_some(), |s| {
                Ok(taken.contains(&s.to_lowercase()))
            })?;
            phone_name(&name)?;
            if name != n.name {
                self.report.renamed += 1
            }
            taken.insert(name.to_lowercase());
            if let Some(children) = n.children {
                let child = self.phone.mkdir(place, &name)?;
                self.report.folders += 1;
                self.write_phone(place.child(child), children)?;
            } else if let From::Mac(path) = n.from {
                let file = OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                    .open(&path)
                    .map_err(io(&path))?;
                let meta = file.metadata().map_err(io(&path))?;
                if !meta.is_file() || meta.len() != n.size {
                    return Err(format!("“{name}” changed during the transfer. Try again."));
                }
                self.stream(&name, n.size, |p, cb| p.send(place, &name, &file, cb))?;
                self.report.files += 1;
                self.report.bytes += n.size;
            }
        }
        Ok(())
    }
    fn stream(
        &mut self,
        name: &str,
        size: u64,
        action: impl FnOnce(&mut dyn Phone, &mut crate::phone::Progress) -> Result<()>,
    ) -> Result<()> {
        let mut progress = |sent: u64, total: u64| {
            if self.cancel.load(Ordering::Relaxed) {
                return false;
            }
            if self
                .last
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(90))
            {
                let bytes = if total > 0 {
                    ((sent.min(total) as u128 * size as u128) / total as u128) as u64
                } else {
                    sent.min(size)
                };
                (self.notify)(Update {
                    name,
                    done: self.report.bytes + bytes,
                    total: self.total,
                    index: self.report.files + 1,
                    count: self.count,
                });
                self.last = Some(Instant::now());
            }
            true
        };
        if !progress(0, size) {
            return Err("Transfer cancelled.".into());
        }
        let result = action(self.phone, &mut progress);
        self.check(0)?;
        result.map_err(|e| format!("“{name}” — {e}"))
    }
}
