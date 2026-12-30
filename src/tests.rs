use super::*;
use phone::Progress;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Write},
    os::unix::fs::symlink,
    path::Path,
};
const BASE: Place = Place {
    volume: 55,
    parent: ROOT,
};
#[derive(Default)]
struct Fake {
    nodes: HashMap<Place, Vec<Item>>,
    data: HashMap<u32, Vec<u8>>,
    next: u32,
    truncate: bool,
}
impl Fake {
    fn add(&mut self, place: Place, name: &str, data: Option<Vec<u8>>) -> Item {
        self.next += 1;
        let item = Item {
            id: self.next,
            name: name.into(),
            size: data.as_ref().map_or(0, |v| v.len() as u64),
            modified: 1620000000,
            folder: data.is_none(),
        };
        if let Some(bytes) = data {
            self.data.insert(item.id, bytes);
        }
        self.nodes.entry(place).or_default().push(item.clone());
        item
    }
}
impl Phone for Fake {
    fn name(&self) -> &str {
        "Test phone"
    }
    fn volumes(&mut self) -> Result<Vec<Volume>> {
        Ok(vec![
            Volume {
                id: 55,
                name: "Internal storage".into(),
                capacity: 10000,
                free: 8000,
                readonly: false,
            },
            Volume {
                id: 66,
                name: "SD".into(),
                capacity: 5000,
                free: 3000,
                readonly: true,
            },
        ])
    }
    fn list(&mut self, p: Place) -> Result<Vec<Item>> {
        Ok(self.nodes.get(&p).cloned().unwrap_or_default())
    }
    fn mkdir(&mut self, p: Place, name: &str) -> Result<u32> {
        Ok(self.add(p, name, None).id)
    }
    fn receive(&mut self, id: u32, mut file: &File, progress: &mut Progress) -> Result<()> {
        let bytes = &self.data[&id];
        let len = bytes.len() - usize::from(self.truncate && !bytes.is_empty());
        file.write_all(&bytes[..len]).unwrap();
        if !progress(len as u64, bytes.len() as u64) {
            return Err("stop".into());
        }
        Ok(())
    }
    fn send(
        &mut self,
        p: Place,
        name: &str,
        mut file: &File,
        progress: &mut Progress,
    ) -> Result<()> {
        let mut data = vec![];
        file.read_to_end(&mut data).unwrap();
        if !progress(data.len() as u64, data.len() as u64) {
            return Err("stop".into());
        }
        self.add(p, name, Some(data));
        Ok(())
    }
}
fn receive(p: &mut Fake, items: Vec<Item>, dest: &Path) -> Result<copy::Report> {
    let cancel = AtomicBool::new(false);
    let mut noop = |_: copy::Update| {};
    let mut task = copy::Job::new(p, &cancel, &mut noop);
    task.download(BASE, items, dest)?;
    Ok(task.report)
}
#[test]
fn roundtrip_nested_unicode_binary_empty_and_duplicate_names() {
    let dir = tempfile::tempdir().unwrap();
    let album = dir.path().join("Photos 🚲");
    fs::create_dir_all(album.join("2026/empty")).unwrap();
    let bytes: Vec<u8> = (0..=255).cycle().take(1048697).collect();
    fs::write(album.join("2026/കാട്.bin"), &bytes).unwrap();
    fs::write(album.join("blank.txt"), []).unwrap();
    let mut p = Fake::default();
    p.add(BASE, "PHOTOS 🚲", None);
    let cancel = AtomicBool::new(false);
    let mut updates = vec![];
    let mut watch = |u: copy::Update| updates.push((u.done, u.total, u.index, u.count));
    let mut task = copy::Job::new(&mut p, &cancel, &mut watch);
    task.upload(BASE, &[album], None).unwrap();
    assert_eq!(
        (task.report.files, task.report.folders, task.report.renamed),
        (2, 3, 1)
    );
    assert_eq!(updates[0], (0, bytes.len() as u64, 1, 2));
    let item = p.list(BASE).unwrap().pop().unwrap();
    assert_eq!(item.name, "Photos 🚲 (2)");
    let r = receive(&mut p, vec![item], dir.path()).unwrap();
    let out = &r.saved[0];
    assert_eq!(fs::read(out.join("2026/കാട്.bin")).unwrap(), bytes);
    assert!(out.join("2026/empty").is_dir());
    assert_eq!(fs::metadata(out.join("blank.txt")).unwrap().len(), 0);
    assert_eq!(r.bytes, bytes.len() as u64);
}
#[test]
fn download_keeps_existing_files_and_dangling_links() {
    let t = tempfile::tempdir().unwrap();
    let mut p = Fake::default();
    fs::write(t.path().join("a.tar.gz"), b"original").unwrap();
    symlink(t.path().join("missing"), t.path().join("a.tar (2).gz")).unwrap();
    let i = p.add(BASE, "a.tar.gz", Some(vec![1, 2]));
    let r = receive(&mut p, vec![i], t.path()).unwrap();
    assert_eq!(fs::read(t.path().join("a.tar.gz")).unwrap(), b"original");
    assert_eq!(fs::read(t.path().join("a.tar (3).gz")).unwrap(), vec![1, 2]);
    assert_eq!(r.renamed, 1);
}
#[test]
fn incomplete_download_never_appears_and_temp_is_removed() {
    let t = tempfile::tempdir().unwrap();
    let mut p = Fake {
        truncate: true,
        ..Fake::default()
    };
    let i = p.add(BASE, "video.mp4", Some(vec![0; 1024]));
    assert!(
        receive(&mut p, vec![i], t.path())
            .unwrap_err()
            .contains("Incomplete")
    );
    assert_eq!(fs::read_dir(t.path()).unwrap().count(), 0);
}
#[test]
fn cancel_during_copy_removes_partial() {
    let t = tempfile::tempdir().unwrap();
    let mut p = Fake::default();
    let i = p.add(BASE, "a", Some(vec![2; 64]));
    let cancel = AtomicBool::new(false);
    let mut watch = |_: copy::Update| cancel.store(true, Ordering::Relaxed);
    let mut job = copy::Job::new(&mut p, &cancel, &mut watch);
    assert!(job.download(BASE, vec![i], t.path()).is_err());
    assert_eq!(fs::read_dir(t.path()).unwrap().count(), 0);
}
#[test]
fn path_traversal_and_folder_cycles_fail_before_writing() {
    let t = tempfile::tempdir().unwrap();
    let mut p = Fake::default();
    for name in [".", "..", "../x", "/tmp/test", "a/b", "\0", "x\ny", ""] {
        let i = p.add(BASE, name, Some(vec![1]));
        assert!(receive(&mut p, vec![i], t.path()).is_err());
    }
    let node = p.add(BASE, "Folder", None);
    p.nodes.insert(BASE.child(node.id), vec![node.clone()]);
    assert!(receive(&mut p, vec![node], t.path()).is_err());
    assert_eq!(fs::read_dir(t.path()).unwrap().count(), 0);
}
#[test]
fn upload_space_and_symlink_checks_are_preflighted() {
    let t = tempfile::tempdir().unwrap();
    let mut p = Fake::default();
    let file = t.path().join("source");
    fs::write(&file, b"123").unwrap();
    let link = t.path().join("link");
    symlink(&file, &link).unwrap();
    let cancel = AtomicBool::new(false);
    assert!(
        copy::Job::new(&mut p, &cancel, &mut |_| {})
            .upload(BASE, &[file], Some(2))
            .is_err()
    );
    assert!(
        copy::Job::new(&mut p, &cancel, &mut |_| {})
            .upload(BASE, &[t.path().into()], None)
            .is_err()
    );
    assert!(p.nodes.is_empty());
}
#[test]
fn navigation_storage_selection_and_stale_command_guard() {
    let mut p = Fake::default();
    let folder = p.add(BASE, "Download", None);
    p.add(BASE.child(folder.id), "a", Some(vec![2]));
    let mut b = Browser::default();
    b.open(Box::new(p)).unwrap();
    let mut cmd = Command {
        action: "enter".into(),
        id: folder.id,
        revision: b.revision,
        ..Default::default()
    };
    b.command(&cmd).unwrap();
    assert_eq!(b.items[0].name, "a");
    assert_eq!(b.path.len(), 2);
    cmd.action = "mkdir".into();
    cmd.name = "books".into();
    assert!(b.command(&cmd).is_err());
    cmd.revision = b.revision;
    b.command(&cmd).unwrap();
    assert_eq!(b.items.len(), 2);
    cmd.revision = b.revision;
    assert!(b.command(&cmd).is_err());
    cmd.action = "back".into();
    cmd.id = ROOT;
    b.command(&cmd).unwrap();
    assert_eq!(b.path.len(), 1);
    cmd.revision = b.revision;
    cmd.id = 66;
    cmd.action = "volume".into();
    b.command(&cmd).unwrap();
    assert!(b.items.is_empty());
    cmd.revision = b.revision;
    cmd.action = "mkdir".into();
    assert!(b.command(&cmd).is_err());
    b.disconnect();
    assert!(b.phone.is_none());
    assert!(b.items.is_empty());
}
