// In flowlang/src/rustcmd.rs

use ndata::dataobject::*;
use ndata::dataarray::DataArray;
use ndata::databytes::DataBytes;
use ndata::data::Data;

use crate::code::*;
use crate::DataStore;


pub type Transform = fn(DataObject) -> DataObject;

#[derive(Debug)]
pub struct RustCmd {
    func: Transform,
}

impl RustCmd {
    pub fn detail(_id: String, t: Transform, io: String) -> DataObject {
        // Create a new object to hold the command's details.
        let mut cmd_details = DataObject::new();

        // Store the function pointer by casting it to an integer.
        cmd_details.put_int("transform_ptr", t as i64);
        cmd_details.put_string("io", &io);

        cmd_details
    }

    pub fn new(id: &str) -> RustCmd {
      let cmd_map = DataStore::globals().get_object("RUST_COMMANDS");

      if !cmd_map.has(id) {
          panic!("No such command {}", id);
      }

      let cmd_details = cmd_map.get_object(id);
      let ptr_val = cmd_details.get_int("transform_ptr");

      // Unsafely cast the integer back into a function pointer.
      unsafe {
        let func_ptr: Transform = std::mem::transmute::<usize, Transform>(ptr_val as usize);

        RustCmd {
            func: func_ptr,
        }
      }
    }

    pub fn exists(id: &str) -> bool {
      let cmd_map = DataStore::globals().get_object("RUST_COMMANDS");
      cmd_map.has(id)
    }

    /// Runs the command's wrapper. A wrapper built with `guard` marks a caught failure
    /// (a panic in the command, a missing parameter, a parameter of the wrong type) with
    /// `FAILED`; that comes back here as `Err(CodeException::Fail)` with code "command" and
    /// the original message, so a failure can never be mistaken for a returned value.
    pub fn execute(&self, args: DataObject) -> Result<DataObject, CodeException> {
        let o = (self.func)(args);
        match failure_of(&o) {
            Some(msg) => Err(CodeException::command(&msg)),
            None => Ok(o),
        }
    }

    /// `RustCmd::new(id).execute(args)` for generated `api.rs` functions: the wrapper's result
    /// object (`{"a": value}`) on success. A failure of the callee panics with the callee's
    /// own message, which the calling command's `guard` catches, so the message travels up
    /// nested calls unchanged.
    pub fn call(id: &str, args: DataObject) -> DataObject {
        match RustCmd::new(id).execute(args) {
            Ok(o) => o,
            Err(e) => panic!("{}", e),
        }
    }
}

/// The key a wrapper sets on its result object, beside `a`, when the command FAILED. Its value
/// is the message. A command that merely RETURNS `{"status": "err"}` does not carry it.
pub const FAILED: &str = "nn_failed";

/// A command's Rust return value, packed under `a` in the wrapper's result object.
pub trait CommandResult {
    fn put_result(self, o: &mut DataObject);
}
impl CommandResult for String { fn put_result(self, o: &mut DataObject) { o.put_string("a", &self); } }
impl CommandResult for f64 { fn put_result(self, o: &mut DataObject) { o.put_float("a", self); } }
impl CommandResult for i64 { fn put_result(self, o: &mut DataObject) { o.put_int("a", self); } }
impl CommandResult for bool { fn put_result(self, o: &mut DataObject) { o.put_boolean("a", self); } }
impl CommandResult for DataObject { fn put_result(self, o: &mut DataObject) { o.put_object("a", self); } }
impl CommandResult for DataArray { fn put_result(self, o: &mut DataObject) { o.put_array("a", self); } }
impl CommandResult for DataBytes { fn put_result(self, o: &mut DataObject) { o.put_bytes("a", self); } }
impl CommandResult for Data { fn put_result(self, o: &mut DataObject) { o.set_property("a", self); } }

/// The text of a caught panic.
pub fn panic_message(err: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = err.downcast_ref::<&str>() { s.to_string() }
    else if let Some(s) = err.downcast_ref::<String>() { s.clone() }
    else { "Unknown panic occurred".to_string() }
}

/// The result object of a failed command: `{"nn_failed": msg, "a": {"status": "err", "msg": msg}}`.
/// `a` keeps the shape older readers of a raw wrapper result expect; `FAILED` is what tells a
/// failure from a returned value.
pub fn failure(msg: &str) -> DataObject {
    let mut e = DataObject::new();
    e.put_string("status", "err");
    e.put_string("msg", msg);
    let mut o = DataObject::new();
    o.put_object("a", e);
    o.put_string(FAILED, msg);
    o
}

/// The message of a failed wrapper result, None for a result that is not a failure.
pub fn failure_of(o: &DataObject) -> Option<String> {
    if !o.has(FAILED) { return None; }
    Some(Data::as_string(o.get_property(FAILED)))
}

/// The whole body of a generated `execute` wrapper. Checks that every declared parameter is
/// present, then runs `f` (parameter extraction + the command) inside `catch_unwind`.
///
/// It is generic, so it is compiled into the crate that calls it: in a hot-loaded dylib the
/// catch happens inside that dylib, and no panic unwinds across the FFI boundary (where Rust
/// aborts the process). Parameters are checked before anything reads them, and extraction
/// runs inside the guard, so a missing or mistyped parameter is a failure result as well.
pub fn guard<R: CommandResult, F: FnOnce() -> R>(o: &DataObject, params: &[&str], f: F) -> DataObject {
    for p in params {
        if !o.has(p) { return failure(&format!("missing required parameter: {}", p)); }
    }
    // AssertUnwindSafe: DataObject is a handle into the global store, which the command body
    // mutates under this same guard anyway.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => {
            let mut out = DataObject::new();
            r.put_result(&mut out);
            out
        }
        Err(err) => failure(&panic_message(&*err)),
    }
}
