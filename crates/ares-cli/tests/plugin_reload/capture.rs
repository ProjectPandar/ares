use super::*;

#[test]
fn rejects_disagreeing_pair_reads_without_replacing_the_accepted_revision() {
    let dir = fixture();
    let declaration = declaration();
    let a = guest('A');
    let accepted = revision(&a, &declaration);
    let overrides = selection(7);
    let mut session = Session::open(&dir);
    session.slice("first.gcode", &overrides, &accepted, "built");

    let path = dir.join(DECLARATION);
    fs::remove_file(&path).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    session.start("mixed.gcode", &overrides);
    // The first reader holds the FIFO open. The second read will open the replacement.
    let mut first = fs::OpenOptions::new().write(true).open(&path).unwrap();
    let updated = [declaration.as_slice(), b"\n"].concat();
    atomic_replace(&path, &updated);
    first.write_all(&declaration).unwrap();
    drop(first);
    session.error(&accepted, "plugin files changed while capturing the pair");
    assert!(!dir.join("mixed.gcode").exists());

    session.slice(
        "stable.gcode",
        &overrides,
        &revision(&a, &updated),
        "reused",
    );
    compare(&dir, "stable.gcode", &overrides, "\n; guest A mode 7\n");
    session.close();
}
