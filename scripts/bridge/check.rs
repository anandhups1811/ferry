#[test]
fn native_mtp_bridge_copy() {
    let mut p = Android::open().unwrap().unwrap();
    assert_eq!(p.name(), "Bridge test");
    let vols = p.volumes().unwrap();
    assert_eq!(vols[0].name, "Shared storage");
    let root = Place {
        volume: vols[0].id,
        parent: ROOT,
    };
    let parent = p.mkdir(root, "Test").unwrap();
    let dirs = p.list(root).unwrap();
    assert!(dirs[0].folder && dirs[0].id == parent);
    let place = root.child(parent);
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("photo-🌊.PNG");
    let bytes: Vec<u8> = (0..=255).cycle().take(1333333).collect();
    fs::write(&path, &bytes).unwrap();
    let cancel = AtomicBool::new(false);
    let mut no_op = |_: copy::Update| {};
    let mut task = copy::Job::new(&mut p, &cancel, &mut no_op);
    task.upload(place, &[path], Some(vols[0].free)).unwrap();
    let files = p.list(place).unwrap();
    assert_eq!(files[0].name, "photo-🌊.PNG");
    assert_eq!(files[0].size, bytes.len() as u64);
    let mut steps = 0;
    let f = tempfile::tempfile().unwrap();
    assert!(
        p.receive(files[0].id, &f, &mut |sent, total| {
            assert!(sent <= total);
            steps += 1;
            steps < 3
        })
        .is_err()
    );
    assert_eq!(steps, 3);
    assert_eq!(f.metadata().unwrap().len(), 24576);
    let mut noop = |_: copy::Update| {};
    let mut job = copy::Job::new(&mut p, &cancel, &mut noop);
    job.download(place, files, t.path()).unwrap();
    assert_eq!(job.report.renamed, 1);
    assert_eq!(fs::read(&job.report.saved[0]).unwrap(), bytes);
}
