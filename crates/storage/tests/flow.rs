use oblik_storage::{backup, create, verify, Registry};

#[test]
fn create_open_and_backup() {
    let d = tempfile::tempdir().unwrap();
    let (db, copy) = (d.path().join("Склад.oblik"), d.path().join("копія.oblik"));
    create(&db).unwrap();
    verify(&db).unwrap();
    backup(&db, &copy).unwrap();
    verify(&copy).unwrap();
    assert!(backup(&db, &copy).is_err(), "копію не можна перезаписати");
    assert!(create(&db).is_err(), "базу не можна перезаписати");
}

#[test]
fn foreign_and_missing_files_are_rejected() {
    let d = tempfile::tempdir().unwrap();
    let other = d.path().join("x.oblik");
    std::fs::write(&other, "не база").unwrap();
    assert!(verify(&other).is_err());
    let missing = d.path().join("нема.oblik");
    assert!(verify(&missing).is_err());
    assert!(!missing.exists());
}

#[test]
fn registry_survives_reload() {
    let d = tempfile::tempdir().unwrap();
    let list = d.path().join("cfg/bases.json");
    let db = d.path().join("a.oblik");
    create(&db).unwrap();
    let mut r = Registry::load(&list).unwrap();
    r.add(" База А ", &db).unwrap();
    assert!(r.add("база а", &d.path().join("b")).is_err());
    assert!(r.add("Інша", &db).is_err());
    r.rename("База А", "База а").unwrap();
    r.rename("База а", "База Б").unwrap();
    assert_eq!(Registry::load(&list).unwrap().entries()[0].name, "База Б");
    r.remove("База Б").unwrap();
    assert!(Registry::load(&list).unwrap().entries().is_empty());
    assert!(db.exists(), "вилучення зі списку не видаляє файл");
}

#[test]
fn damaged_list_is_reported_not_overwritten() {
    let d = tempfile::tempdir().unwrap();
    let list = d.path().join("bases.json");
    std::fs::write(&list, "{зламано").unwrap();
    assert!(Registry::load(&list).is_err());
    assert_eq!(std::fs::read_to_string(&list).unwrap(), "{зламано");
}

#[test]
fn portable_mark_moves_registry_next_to_program() {
    let program = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let file = || oblik_storage::registry_file(Some(program.path()), config.path());
    assert_eq!(file(), config.path().join("bases.json"));
    std::fs::write(program.path().join("oblik.portable"), "").unwrap();
    assert_eq!(file(), program.path().join("bases.json"));
}
