mod copy;
mod phone;
#[cfg(test)]
mod tests;

use phone::{Android, Item, Phone, Place, ROOT, Result, Volume};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char},
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

unsafe extern "C" {
    fn ferry_run(html: *const c_char);
    fn ferry_event(json: *const c_char);
    fn ferry_preview(path: *const c_char);
}
#[unsafe(no_mangle)]
extern "C" fn ferry_cancel_requested() -> bool {
    COPYING.load(Ordering::Acquire) && CANCEL.load(Ordering::Acquire)
}
static QUEUE: OnceLock<mpsc::Sender<Command>> = OnceLock::new();
static CANCEL: AtomicBool = AtomicBool::new(false);
static COPYING: AtomicBool = AtomicBool::new(false);

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
struct Command {
    action: String,
    revision: u64,
    id: u32,
    ids: Vec<u32>,
    name: String,
    paths: Vec<PathBuf>,
    dest: PathBuf,
}
impl Command {
    fn transfer(&self) -> bool {
        matches!(self.action.as_str(), "upload" | "download" | "preview")
    }
}
fn emit(value: Value) {
    let payload = CString::new(value.to_string()).expect("valid JSON");
    unsafe { ferry_event(payload.as_ptr()) }
}

#[unsafe(no_mangle)]
extern "C" fn ferry_submit(ptr: *const c_char) {
    if ptr.is_null() {
        return;
    }
    let Ok(c) = serde_json::from_slice::<Command>(unsafe { CStr::from_ptr(ptr).to_bytes() }) else {
        emit(json!({"type":"error","message":"Invalid file selection. Select the files again."}));
        return;
    };
    if c.action == "cancel" {
        CANCEL.store(true, Ordering::Release);
        return;
    }
    if c.transfer() {
        if COPYING.swap(true, Ordering::AcqRel) {
            return;
        }
        CANCEL.store(false, Ordering::Release);
    }
    if let Some(queue) = QUEUE.get() {
        let _ = queue.send(c);
    }
}
#[unsafe(no_mangle)]
extern "C" fn ferry_copying() -> bool {
    COPYING.load(Ordering::Acquire)
}

#[derive(Clone, Serialize)]
struct Crumb {
    id: u32,
    name: String,
}
#[derive(Default)]
struct Browser {
    phone: Option<Box<dyn Phone>>,
    volumes: Vec<Volume>,
    place: Option<Place>,
    path: Vec<Crumb>,
    items: Vec<Item>,
    revision: u64,
    previews: Vec<tempfile::TempDir>,
}
impl Browser {
    fn disconnect(&mut self) {
        self.phone = None;
        self.volumes.clear();
        self.place = None;
        self.path.clear();
        self.items.clear();
        self.revision += 1;
    }
    fn snapshot(&self) -> Value {
        json!({"type":"state","revision":self.revision,"device":self.phone.as_ref().map(|p|p.name()),
        "volumes":self.volumes,"volume":self.place.map(|p|p.volume),"path":self.path,"items":self.items})
    }
    fn open(&mut self, phone: Box<dyn Phone>) -> Result<()> {
        self.disconnect();
        self.phone = Some(phone);
        self.check_storage()?;
        self.goto_volume(self.volumes[0].id)
    }
    fn check_storage(&mut self) -> Result<()> {
        let volumes = self
            .phone
            .as_mut()
            .ok_or("Connect your phone first.")?
            .volumes();
        match volumes {
            Ok(v) if !v.is_empty() => {
                self.volumes = v;
                Ok(())
            }
            e => {
                self.disconnect();
                Err(e
                    .err()
                    .unwrap_or("No storage is available. Unlock the phone to continue.".into()))
            }
        }
    }
    fn goto_volume(&mut self, id: u32) -> Result<()> {
        let name = self
            .volumes
            .iter()
            .find(|v| v.id == id)
            .ok_or("Storage is unavailable.")?
            .name
            .clone();
        self.navigate(id, vec![Crumb { id: ROOT, name }])
    }
    fn navigate(&mut self, volume: u32, path: Vec<Crumb>) -> Result<()> {
        let parent = path.last().ok_or("Missing folder.")?.id;
        let place = Place { volume, parent };
        let items = self
            .phone
            .as_mut()
            .ok_or("Connect a phone first.")?
            .list(place);
        match items {
            Ok(items) => {
                self.place = Some(place);
                self.items = items;
                self.path = path;
                self.revision += 1;
                Ok(())
            }
            Err(message) => {
                if self.place.is_none() {
                    self.disconnect()
                } else {
                    self.check_storage()?;
                }
                Err(message)
            }
        }
    }
    fn refresh(&mut self) -> Result<()> {
        self.check_storage()?;
        let volume = self.place.ok_or("Connect your phone first.")?.volume;
        if self.volumes.iter().any(|v| v.id == volume) {
            self.navigate(volume, self.path.clone())
        } else {
            self.goto_volume(self.volumes[0].id)
        }
    }
    fn location(&self, c: &Command) -> Result<Place> {
        if c.revision != self.revision {
            return Err("The open folder changed. Select your files again.".into());
        }
        self.place.ok_or("Connect your phone first.".into())
    }
    fn writable(&self, p: Place) -> Result<&Volume> {
        let vol = self
            .volumes
            .iter()
            .find(|v| v.id == p.volume)
            .ok_or("Storage is unavailable.")?;
        if vol.readonly {
            Err("This storage is read-only.".into())
        } else {
            Ok(vol)
        }
    }
    fn command(&mut self, c: &Command) -> Result<()> {
        match c.action.as_str() {
            "scan" => {
                self.disconnect();
                if let Some(phone) = Android::open()? {
                    self.open(Box::new(phone))?;
                }
                Ok(())
            }
            "disconnect" => {
                self.disconnect();
                Ok(())
            }
            "refresh" => self.refresh(),
            _ => {
                let place = self.location(c)?;
                match c.action.as_str() {
                    "volume" => self.goto_volume(c.id),
                    "enter" => {
                        let folder = self
                            .items
                            .iter()
                            .find(|i| i.folder && i.id == c.id)
                            .ok_or("Folder not found. Refresh and retry.")?;
                        let mut path = self.path.clone();
                        path.push(Crumb {
                            id: folder.id,
                            name: folder.name.clone(),
                        });
                        self.navigate(place.volume, path)
                    }
                    "back" => {
                        let i = self
                            .path
                            .iter()
                            .position(|v| v.id == c.id)
                            .ok_or("Unknown folder.")?;
                        self.navigate(place.volume, self.path[..=i].to_vec())
                    }
                    "mkdir" => {
                        self.writable(place)?;
                        let name = c.name.trim();
                        copy::phone_name(name)?;
                        let p = self.phone.as_mut().unwrap();
                        if p.list(place)?
                            .iter()
                            .any(|f| f.name.to_lowercase() == name.to_lowercase())
                        {
                            return Err("That name is already in use. Choose another name.".into());
                        }
                        p.mkdir(place, name)?;
                        self.refresh()
                    }
                    _ => Err("Unknown action.".into()),
                }
            }
        }
    }
    fn transfer(&mut self, c: &Command, report: &mut copy::Report) -> Result<()> {
        let place = self.location(c)?;
        let mut preview = None;
        let mut notify = |update: copy::Update| emit(json!({"type":"progress","update":update}));
        if c.action == "upload" {
            if c.paths.is_empty() || c.paths.iter().any(|p| !p.is_absolute()) {
                return Err("Choose files to upload.".into());
            }
            self.check_storage()?;
            let v = self.writable(place)?;
            let free = (v.capacity > 0).then_some(v.free);
            let mut task =
                copy::Job::new(self.phone.as_mut().unwrap().as_mut(), &CANCEL, &mut notify);
            let result = task.upload(place, &c.paths, free);
            *report = task.report;
            result?;
        } else {
            if c.ids.is_empty() {
                return Err("Select files to copy.".into());
            }
            let lookup: std::collections::HashMap<_, _> =
                self.items.iter().map(|i| (i.id, i)).collect();
            let items = c
                .ids
                .iter()
                .map(|id| {
                    lookup
                        .get(id)
                        .map(|x| (*x).clone())
                        .ok_or("File selection changed. Refresh and retry.")
                })
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let dest = if c.action == "preview" {
                if items.len() != 1 || items[0].folder {
                    return Err("Select one file to preview.".into());
                }
                let tmp = tempfile::Builder::new()
                    .prefix("Ferry-")
                    .tempdir()
                    .map_err(|e| e.to_string())?;
                let path = tmp.path().to_owned();
                preview = Some(tmp);
                path
            } else {
                if !c.dest.is_absolute() || !c.dest.is_dir() {
                    return Err("Choose a folder on your Mac.".into());
                }
                c.dest.clone()
            };
            let mut task =
                copy::Job::new(self.phone.as_mut().unwrap().as_mut(), &CANCEL, &mut notify);
            let result = task.download(place, items, &dest);
            *report = task.report;
            result?;
        }
        if let Some(tmp) = preview {
            let path = CString::new(report.saved[0].as_os_str().as_encoded_bytes())
                .map_err(|_| "Invalid preview filename.")?;
            self.previews.push(tmp);
            unsafe { ferry_preview(path.as_ptr()) }
        }
        Ok(())
    }
}

fn worker(rx: mpsc::Receiver<Command>) {
    let mut browser = Browser::default();
    for c in rx {
        if c.action == "quit" {
            break;
        }
        if c.action == "closePreview" {
            browser.previews.clear();
            continue;
        }
        if c.transfer() {
            let mut report = copy::Report::default();
            let result = browser.transfer(&c, &mut report);
            let cancelled = result.is_err() && CANCEL.load(Ordering::Acquire);
            COPYING.store(false, Ordering::Release);
            let refresh = if browser.phone.is_some() && c.action == "upload" {
                browser.refresh().err()
            } else if browser.phone.is_some() && result.is_err() {
                browser.check_storage().err()
            } else {
                None
            };
            emit(
                json!({"type":"finished","report":report,"error":result.err(),"cancelled":cancelled,
                "refreshError":refresh,"state":browser.snapshot()}),
            );
        } else {
            let result = browser.command(&c);
            let mut state = browser.snapshot();
            state["action"] = json!(c.action);
            state["error"] = json!(result.err());
            emit(state);
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--probe") {
        let result = Android::open().and_then(|p| match p {
            None => Ok(json!({"connected":false})),
            Some(mut p) => {
                let volumes = p.volumes()?;
                Ok(json!({"connected":true,"device":p.name(),"volumes":volumes}))
            }
        });
        match result {
            Ok(value) => println!("{value}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return;
    }
    let html = include_str!("../ui/index.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("<!--ART-->", include_str!("../ui/connect.svg"))
        .replace("/*APP*/", include_str!("../ui/app.js"));
    let html = CString::new(html).unwrap();
    let (tx, rx) = mpsc::channel();
    QUEUE.set(tx.clone()).unwrap();
    let background = thread::spawn(|| worker(rx));
    unsafe { ferry_run(html.as_ptr()) }
    CANCEL.store(true, Ordering::Release);
    let _ = tx.send(Command {
        action: "quit".into(),
        ..Default::default()
    });
    let _ = background.join();
}
