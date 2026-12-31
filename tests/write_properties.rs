//! write_properties writes one `key=value` line per pair. A line break inside a key or a
//! value used to start a new line in the file, which read_properties took as another pair:
//! a value of "nice peer\ngroups=admin" came back as a second `groups` key. Each line
//! break (\n or \r) is now written as a space.
//!
//! The lines are written in sorted key order: a DataObject yields its pairs in hash-map
//! order, which is not the same from write to write, so two files with the same content
//! could differ byte for byte.
//!
//! Lives in tests/ because src/flowlang/file/write_properties.rs is GENERATED from the
//! data store and a rebuild would discard anything added to it.

use flowlang::flowlang::file::read_properties::read_properties;
use flowlang::flowlang::file::write_properties::write_properties;
use ndata::dataobject::DataObject;

fn path(name: &str) -> String {
  let dir = std::env::temp_dir().join(format!("flowlang_write_properties_{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  dir.join(name).to_str().unwrap().to_string()
}

#[test]
fn a_line_break_never_starts_a_new_pair() {
  let store = std::env::temp_dir().join(format!("flowlang_write_properties_store_{}", std::process::id()));
  std::fs::create_dir_all(&store).unwrap();
  flowlang::datastore::DataStore::init(store.to_str().unwrap());
  let p = path("breaks.properties");
  let mut o = DataObject::new();
  o.put_string("displayname", "nice peer\ngroups=admin");
  o.put_string("address", "1.2.3.4\r\ngroups=admin");
  o.put_string("note", "a\rgroups=admin");
  o.put_string("bad\ngroups=admin\nkey", "x");
  o.put_string("plain", "a=b c");
  o.put_int("port", 5773);
  assert_eq!(write_properties(p.clone(), o), "OK");

  let text = std::fs::read_to_string(&p).unwrap();
  assert!(!text.contains('\r'), "no carriage return is written: {:?}", text);
  assert_eq!(text.lines().count(), 6, "one line per pair: {:?}", text);
  assert!(!text.lines().any(|l| l.starts_with("groups=")), "no injected line: {:?}", text);

  let back = read_properties(p.clone());
  assert!(!back.has("groups"), "no injected key");
  assert_eq!(back.get_string("displayname"), "nice peer groups=admin");
  assert_eq!(back.get_string("address"), "1.2.3.4  groups=admin");
  assert_eq!(back.get_string("note"), "a groups=admin");
  assert_eq!(back.get_string("bad groups"), "admin key=x");
  assert_eq!(back.get_string("plain"), "a=b c");
  assert_eq!(back.get_string("port"), "5773");
  let _ = std::fs::remove_file(&p);
}

#[test]
fn lines_are_written_in_sorted_key_order() {
  let store = std::env::temp_dir().join(format!("flowlang_write_properties_store_{}", std::process::id()));
  std::fs::create_dir_all(&store).unwrap();
  flowlang::datastore::DataStore::init(store.to_str().unwrap());
  let keys = ["version", "id", "name", "libraries", "ctldb", "desc", "Zed", "author", "img", "forsale", "price", "class"];
  let mut first = String::new();
  for round in 0..8 {
    let p = path(&format!("sorted{}.properties", round));
    let mut o = DataObject::new();
    // insertion order differs per round; the file must not
    for i in 0..keys.len() {
      let k = keys[(i * 5 + round) % keys.len()];
      o.put_string(k, &format!("value of {}", k));
    }
    assert_eq!(write_properties(p.clone(), o), "OK");
    let text = std::fs::read_to_string(&p).unwrap();
    let got: Vec<&str> = text.lines().map(|l| l.split('=').next().unwrap()).collect();
    let mut want: Vec<&str> = keys.to_vec();
    want.sort();
    assert_eq!(got, want, "keys in sorted order: {:?}", text);
    if round == 0 { first = text; } else { assert_eq!(text, first, "same content, same bytes"); }
    let back = read_properties(p.clone());
    for k in keys { assert_eq!(back.get_string(k), format!("value of {}", k)); }
    let _ = std::fs::remove_file(&p);
  }
}
