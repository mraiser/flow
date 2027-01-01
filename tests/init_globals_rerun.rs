//! init_globals is rerun while the server runs: a library install or update
//! (dev.fetch_lib, github import/remove), saving app settings, deleting or
//! unpublishing a library. Each rerun used to give every app a brand-new
//! system.apps.<app> object.
//!
//! Apps keep live state on that object and hold on to it from their own
//! threads. The camera's capture loop, for one, keeps writing its pid,
//! streams and last_keyframe to the object it started with. After a rerun
//! the server looked up the new, empty object: live viewers got no video
//! while recording carried on (Stanley, 2026-12-31, after a library update).
//!
//! A rerun now keeps the object of every app that is still configured and
//! refreshes only its "runtime" and "app" properties. An app that was
//! dropped from apps= goes away; a new one gets a new object.
//!
//! One test function: init_globals works on the process's current folder
//! and the shared globals, so the steps must not run in parallel.

use flowlang::appserver::init_globals;
use flowlang::datastore::DataStore;
use std::fs;
use std::path::Path;

fn write(root: &Path, rel: &str, text: &str) {
  let p = root.join(rel);
  fs::create_dir_all(p.parent().unwrap()).unwrap();
  fs::write(p, text).unwrap();
}

#[test]
fn a_rerun_keeps_each_running_apps_object() {
  let root = std::env::temp_dir().join(format!("flowlang_init_globals_rerun_{}", std::process::id()));
  let _ = fs::remove_dir_all(&root);
  fs::create_dir_all(root.join("data")).unwrap();
  write(&root, "config.properties", "apps=app,camera\n");
  write(&root, "runtime/app/app.properties", "name=App\n");
  write(&root, "runtime/camera/app.properties", "name=Camera\nversion=1\n");
  write(&root, "runtime/camera/botd.properties", "device=libcamera:0\n");
  std::env::set_current_dir(&root).unwrap();
  DataStore::init(root.join("data").to_str().unwrap());

  // Server start.
  let system = init_globals();
  let mut camera = system.get_object("apps").get_object("camera");
  assert_eq!(camera.get_object("app").get_string("version"), "1");

  // The camera starts capturing: state on its object, and a thread that
  // keeps this very object (here: the `camera` handle).
  let mut streams = ndata::dataobject::DataObject::new();
  streams.put_string("viewer1", "stream");
  camera.put_string("pid", "cap1");
  camera.put_boolean("cap1", true);
  camera.put_object("streams", streams);

  // A library update rewrites the camera's files, then reruns init_globals.
  write(&root, "runtime/camera/app.properties", "name=Camera\nversion=2\n");
  write(&root, "runtime/camera/botd.properties", "device=libcamera:1\n");
  let system = init_globals();
  let apps = system.get_object("apps");
  let now = apps.get_object("camera");

  // What a new viewer sees is what the capture thread writes to.
  camera.put_int("last_keyframe", 12345);
  assert!(now.has("last_keyframe"), "system.apps.camera is no longer the object the capture writes to");
  assert_eq!(now.get_string("pid"), "cap1");
  assert!(now.get_boolean("cap1"));
  assert!(now.get_object("streams").has("viewer1"));

  // Its configuration is refreshed from disk all the same.
  assert_eq!(now.get_object("app").get_string("version"), "2");
  assert_eq!(now.get_object("runtime").get_string("device"), "libcamera:1");
  assert_eq!(now.get_string("id"), "camera");

  // An app taken out of apps= goes; a new app gets its own, fresh object.
  write(&root, "config.properties", "apps=app,nebula\n");
  write(&root, "runtime/nebula/app.properties", "name=Nebula\n");
  let system = init_globals();
  let apps = system.get_object("apps");
  assert!(!apps.has("camera"));
  let nebula = apps.get_object("nebula");
  assert_eq!(nebula.get_object("app").get_string("name"), "Nebula");
  assert!(!nebula.has("pid"));

  // And a camera added back starts clean: no state from its earlier run.
  write(&root, "config.properties", "apps=app,camera\n");
  let system = init_globals();
  assert!(!system.get_object("apps").get_object("camera").has("pid"));

  let _ = fs::remove_dir_all(&root);
}
