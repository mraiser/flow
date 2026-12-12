//! The command contract (0.3.52): a command that FAILS is `Err`, never a value.
//!
//! Before, a generated wrapper that caught a panic (or a missing parameter) returned
//! `{"a": {"status": "err", "msg"}}` - the same shape as a JSONObject command that returned
//! that object on purpose - and every caller that formatted it answered
//! `{"status": "ok", "data": {"status": "err"}}`: a caught error read as success.

use flowlang::code::CodeException;
use flowlang::command::{Command, Source};
use flowlang::datastore::DataStore;
use flowlang::rustcmd::{failure_of, guard, RustCmd, FAILED};
use ndata::dataarray::DataArray;
use ndata::dataobject::DataObject;

fn ok_string(o: DataObject) -> DataObject { guard(&o, &["name"], || { let n: String = o.get_string("name"); format!("hi {}", n) }) }
fn ok_bool(o: DataObject) -> DataObject { guard(&o, &[], || true) }
fn ok_int(o: DataObject) -> DataObject { guard(&o, &["n"], || { let n: i64 = o.get_int("n"); n + 1 }) }
fn ok_array(o: DataObject) -> DataObject { guard(&o, &[], || { let mut a = DataArray::new(); a.push_int(7); a }) }
fn panics(o: DataObject) -> DataObject { guard(&o, &[], || -> DataObject { panic!("the trainer fell over: {}", 42) }) }
fn panics_str(o: DataObject) -> DataObject { guard(&o, &[], || -> bool { panic!("plain str") }) }
/// a JSONObject command that RETURNS an error object - a value, not a failure
fn returns_err_object(o: DataObject) -> DataObject {
  guard(&o, &[], || { let mut e = DataObject::new(); e.put_string("status", "err"); e.put_string("msg", "no such job"); e })
}
fn returns_flat(o: DataObject) -> DataObject {
  guard(&o, &[], || { let mut e = DataObject::new(); e.put_int("count", 3); e })
}
/// what a generated api.rs function does: a failing callee re-panics with its message
fn nested(o: DataObject) -> DataObject {
  guard(&o, &[], || -> String { RustCmd::call("cc_panics", DataObject::new()).get_string("a") })
}

fn register(id: &str, f: fn(DataObject) -> DataObject) {
  DataStore::globals().get_object("RUST_COMMANDS").put_object(id, RustCmd::detail(id.to_string(), f, "".to_string()));
}

fn command(id: &str, return_type: &str, params: &[(&str, &str)]) -> Command {
  Command {
    name: id.to_string(), lib: "test".to_string(), id: id.to_string(), lang: "rust".to_string(),
    src: Source::Rust(RustCmd::new(id)), return_type: return_type.to_string(),
    params: params.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
    readers: Vec::new(), writers: Vec::new(),
  }
}

fn msg_of(e: &CodeException) -> String { e.to_string() }

#[test]
fn command_contract() {
  flowlang::init("data");
  register("cc_string", ok_string);
  register("cc_bool", ok_bool);
  register("cc_int", ok_int);
  register("cc_array", ok_array);
  register("cc_panics", panics);
  register("cc_panics_str", panics_str);
  register("cc_err_object", returns_err_object);
  register("cc_flat", returns_flat);
  register("cc_nested", nested);

  // ---- the wrapper: success keeps the {"a": value} shape, with no failure marker
  let mut args = DataObject::new();
  args.put_string("name", "bob");
  let o = RustCmd::new("cc_string").execute(args.clone()).expect("ok");
  assert_eq!(o.get_string("a"), "hi bob");
  assert!(!o.has(FAILED) && failure_of(&o).is_none());

  // ---- a panic is Err with the panic's own message (String and &str payloads)
  let e = RustCmd::new("cc_panics").execute(DataObject::new()).expect_err("a panic must be Err");
  assert_eq!(msg_of(&e), "the trainer fell over: 42");
  let env = e.to_envelope();
  assert_eq!(env.get_string("status"), "err");
  assert_eq!(env.get_string("msg"), "the trainer fell over: 42");
  assert!(!env.has("flow_error"), "a command failure is not a flow failure");
  let e = RustCmd::new("cc_panics_str").execute(DataObject::new()).expect_err("Err");
  assert_eq!(msg_of(&e), "plain str");

  // ---- a missing parameter and a parameter of the wrong type are Err too, not aborts
  let e = RustCmd::new("cc_string").execute(DataObject::new()).expect_err("missing param");
  assert_eq!(msg_of(&e), "missing required parameter: name");
  let mut bad = DataObject::new();
  bad.put_string("n", "seven");
  assert!(RustCmd::new("cc_int").execute(bad).is_err(), "get_int on a string must be Err");

  // ---- a RETURNED error object is a value: Ok, and no marker
  let o = RustCmd::new("cc_err_object").execute(DataObject::new()).expect("a returned object is Ok");
  assert_eq!(o.get_object("a").get_string("status"), "err");
  assert!(!o.has(FAILED));

  // ---- nested calls: the callee's message reaches the outer caller unchanged
  let e = RustCmd::new("cc_nested").execute(DataObject::new()).expect_err("nested failure");
  assert_eq!(msg_of(&e), "the trainer fell over: 42");

  // ---- respond(): the one response shape, by return type
  let (r, failed) = command("cc_string", "String", &[("name", "String")]).respond(args.clone());
  assert!(!failed);
  assert_eq!(r.get_string("status"), "ok");
  assert_eq!(r.get_string("msg"), "hi bob");

  let (r, failed) = command("cc_bool", "Boolean", &[]).respond(DataObject::new());
  assert!(!failed && r.get_string("status") == "ok" && r.get_boolean("data"));

  let mut n = DataObject::new();
  n.put_string("n", "41"); // cast from the string an HTTP query carries
  let (r, failed) = command("cc_int", "Integer", &[("n", "Integer")]).respond(n);
  assert!(!failed && r.get_int("data") == 42);

  let (r, _) = command("cc_array", "JSONArray", &[]).respond(DataObject::new());
  assert_eq!(r.get_array("data").get_int(0), 7);

  let (r, failed) = command("cc_flat", "FLAT", &[]).respond(DataObject::new());
  assert!(!failed && r.get_string("status") == "ok" && r.get_int("count") == 3 && !r.has("data"));

  // THE TICKET: a Boolean / String / JSONObject command that panics answers status err
  for rt in ["Boolean", "String", "JSONObject", "JSONArray", "Integer", "Any", "FLAT"] {
    let (r, failed) = command("cc_panics", rt, &[]).respond(DataObject::new());
    assert!(failed, "{}: a panic is a failure", rt);
    assert_eq!(r.get_string("status"), "err", "{}: {}", rt, r.to_string());
    assert_eq!(r.get_string("msg"), "the trainer fell over: 42", "{}", rt);
    assert!(!r.has("data"), "{}: the error must not be nested under data: {}", rt, r.to_string());
  }

  // a missing parameter and arguments that do not fit are failures as well
  let (r, failed) = command("cc_string", "String", &[("name", "String")]).respond(DataObject::new());
  assert!(failed && r.get_string("status") == "err" && r.get_string("msg") == "missing required parameter: name");
  let mut bad = DataObject::new();
  bad.put_string("n", "seven");
  let (r, failed) = command("cc_int", "Integer", &[("n", "Integer")]).respond(bad);
  assert!(failed && r.get_string("status") == "err" && r.get_string("msg").contains("must be an Integer"), "{}", r.to_string());

  // a RETURNED error object is left alone: JSONObject nests it under an ok response,
  // FLAT (where the returned object IS the response) answers it as it is - and neither
  // counts as a failure
  let (r, failed) = command("cc_err_object", "JSONObject", &[]).respond(DataObject::new());
  assert!(!failed);
  assert_eq!(r.get_string("status"), "ok");
  assert_eq!(r.get_object("data").get_string("msg"), "no such job");
  let (r, failed) = command("cc_err_object", "FLAT", &[]).respond(DataObject::new());
  assert!(!failed && r.get_string("status") == "err" && r.get_string("msg") == "no such job");

  // ---- a real generated wrapper, through the store
  let cmd = Command::lookup("testflow", "testflow", "test_rust");
  let mut a = DataObject::new();
  a.put_string("a", "world");
  let (r, failed) = cmd.respond(a);
  assert!(!failed && r.get_string("msg") == "Hello world from rust", "{}", r.to_string());
  let (r, failed) = cmd.respond(DataObject::new());
  assert!(failed && r.get_string("msg") == "missing required parameter: a", "{}", r.to_string());
}
