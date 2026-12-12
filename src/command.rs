use ndata::dataobject::*;
use ndata::data::Data;

use crate::code::*;
use crate::datastore::*;
use crate::case::*;
use crate::rustcmd::*;

#[cfg(feature="java_runtime")]
use crate::javacmd::*;
#[cfg(feature="javascript_runtime")]
use crate::jscmd::*;
use crate::pycmd::*;

#[derive(Debug)]
pub enum Source {
  Flow(Case),
  Rust(RustCmd),
  #[cfg(feature="java_runtime")]
  Java(JavaCmd),
  #[cfg(feature="javascript_runtime")]
  JavaScript(JSCmd),
  Python(PyCmd),
}

#[derive(Debug)]
pub struct Command {
  pub name: String,
  pub lib: String,
  pub id: String,
  pub lang: String,
  pub src: Source,
  pub return_type: String,
  pub params: Vec<(String, String)>,
  pub readers: Vec<String>,
  pub writers: Vec<String>,
}

impl Command {
  pub fn exists(lib:&str, id:&str) -> bool {
    let store = DataStore::new();
    let src = store.get_data(lib, id);
    let data = src.get_object("data");
    let typ = &data.get_string("type");
    let codename = &data.get_string(typ);
    let code = store.get_data(lib, codename).get_object("data");
    match typ.as_ref() {
      "flow" => {
        return code.has("flow");
      },
      "rust" => {
        //println!("I HAVE FOUND {}", codename);
        return RustCmd::exists(codename);
      },
      #[cfg(feature="java_runtime")]
      "java" => {
        // FIXME
        return true;
      },
      // "js" and "javascript" are the same language (newbound's dev.code
      // writes the latter); "typescript"/"ts" run in the same engine.
      #[cfg(feature="javascript_runtime")]
      "js" | "javascript" | "typescript" | "ts" => {
        return JSCmd::exists(lib, id);
      },
      "python" => {
        // Runnable when its generated source exists (flowb writes it).
        return std::path::Path::new(&PyCmd::get_path(lib, id)).exists();
      },
      _ => panic!("Unknown command type {}", typ),
    };
  }

  pub fn new(lib:&str, id:&str) -> Command {
    let store = DataStore::new();
    let src = store.get_data(lib, id);
    let mut readers = Vec::new();
    let mut writers = Vec::new();
    if src.has("readers") { 
      for r in src.get_array("readers").objects() { readers.push(r.string()); }
    }
    if src.has("writers") { 
      for w in src.get_array("writers").objects() { writers.push(w.string()); }
    }
    let data = src.get_object("data");
    let typ = &data.get_string("type");
    let name = &data.get_string("name");
    
    let codename = &data.get_string(typ);
    let code = store.get_data(lib, codename).get_object("data");
    let ret = &code.get_string("returntype");
    
    let p = &code.get_array("params");
    let mut params: Vec<(String, String)> = Vec::new();
    for d in p.objects() {
      let d = d.object();
      let a = d.get_string("name");
      let b = d.get_string("type");
      params.push((a,b));
    }
    
    let code = match typ.as_ref() {
      "flow" => {
        let s = code.get_object("flow");
        let case = Case::from_data(s);
        Source::Flow(case)
      },
      "rust" => {
        let codename:&str = &data.get_string("rust");
        Source::Rust(RustCmd::new(codename))
      },
      #[cfg(feature="java_runtime")]
      "java" => {
        Source::Java(JavaCmd::new(lib, id))
      },
      #[cfg(feature="javascript_runtime")]
      "js" | "javascript" | "typescript" | "ts" => {
        Source::JavaScript(JSCmd::new(lib, id))
      },
      "python" => {
        Source::Python(PyCmd::new(lib, id))
      },
      _ => panic!("Unknown command type {}", typ),
    };

    DataStore::gc();
    
    return Command {
      name: name.to_string(),
      lib: lib.to_string(),
      id: id.to_string(),
      lang: typ.to_string(),
      src: code, 
      return_type: ret.to_string(),
      params: params,
      readers: readers,
      writers: writers,
    };
  }
  
  pub fn lookup(lib:&str, ctl:&str, cmd:&str) -> Command {
    let id;
    {
      let store = DataStore::new();
      id = store.lookup_cmd_id(lib, ctl, cmd);
    }
    Command::new(lib, &id)
  }
  
  /// Cast `params` in place to this command's declared parameter types, as the generated
  /// wrapper reads them (`builder::util::lookup_rust_api_data_type`): Integer, Float, Boolean,
  /// JSONObject and JSONArray are converted; Any and InputStream pass through unchanged; String
  /// and every other type become a string. A missing `Any` parameter becomes null. Panics with
  /// `try_cast_params`'s message when a value does not fit.
  pub fn cast_params(&self, params:DataObject) {
    if let Err(e) = self.try_cast_params(params) { panic!("{}", e); }
  }

  /// `cast_params` without the panic: Err names the parameter, its declared type and the value
  /// that does not fit. Parameters before the one at fault are already cast.
  pub fn try_cast_params(&self, mut params:DataObject) -> Result<(), String> {
    for p in &self.params {
      let n = &p.0;
      let t = &p.1;
      if params.has(&n) {
        let d = params.get_property(&n);
        let bad = |d: &Data| -> String {
          let mut v = if d.is_string() { format!("{:?}", d.string()) } else { Data::as_string(d.clone()) };
          if v.chars().count() > 60 { v = format!("{}...", v.chars().take(60).collect::<String>()); }
          format!("parameter '{}' of {}:{} must be {} {}, not {}", n, self.lib, self.name, if t == "Integer" { "an" } else { "a" }, t, v)
        };
        if t == "Integer" { 
          if d.is_int() { params.put_int(&n, d.int()); }
          else { match Data::as_string(d.clone()).parse::<i64>() { Ok(v) => params.put_int(&n, v), Err(_) => return Err(bad(&d)) } }
        }
        else if t == "Float" { 
          if d.is_float() { params.put_float(&n, d.float()); }
          else { match Data::as_string(d.clone()).parse::<f64>() { Ok(v) => params.put_float(&n, v), Err(_) => return Err(bad(&d)) } }
        }
        else if t == "Boolean" { 
          if d.is_boolean() { params.put_boolean(&n, d.boolean()); }
          else { match Data::as_string(d.clone()).parse::<bool>() { Ok(v) => params.put_boolean(&n, v), Err(_) => return Err(bad(&d)) } }
        }
        else if t == "JSONObject" { 
          if d.is_object() { params.put_object(&n, d.object()); }
          else {
            match DataObject::try_from_string(&Data::as_string(d.clone())) {
              Ok(o) => params.put_object(&n, o),
              Err(_) => return Err(bad(&d)),
            }
          }
        }
        else if t == "JSONArray" { 
          if d.is_array() { params.put_array(&n, d.array()); }
          else {
            // ndata has no fallible array parser: parse it as the value of an object's key
            let wrapped = DataObject::try_from_string(&format!("{{\"v\":{}}}", Data::as_string(d.clone())));
            match wrapped {
              Ok(o) if o.has("v") && o.get_property("v").is_array() => params.put_array(&n, o.get_array("v")),
              _ => return Err(bad(&d)),
            }
          }
        }
        else if t == "Any" || t == "InputStream" {
          // As is: the generated wrapper reads Any with get_property (any value) and
          // InputStream with get_bytes. Both used to fall through to the string cast below,
          // so a list passed as Any arrived as the text "[1,2,3]" and bytes broke get_bytes.
        }
        else { 
          if d.is_string() { params.put_string(&n, &d.string()); }
          else { params.put_string(&n, &Data::as_string(d)); }
        }
      }
      else if t == "Any" { params.put_null(&n); }
    }
    Ok(())
  }
  
  pub fn execute(&self, args: DataObject) -> Result<DataObject, CodeException> {
    if let Source::Flow(f) = &self.src { 
      let mut finish = false;
      let o = Code::execute_case(f, args, &mut finish);
      DataStore::gc();
      return o;
    }
    if let Source::Rust(r) = &self.src {
      return r.execute(args);
    }
    #[cfg(feature="java_runtime")]
    {
      if let Source::Java(r) = &self.src {
        return r.execute(args);
      }
    }
    #[cfg(feature="javascript_runtime")]
    {
      if let Source::JavaScript(r) = &self.src {
        return r.execute(args);
      }
    }
    {
      if let Source::Python(r) = &self.src {
        return r.execute(args);
      }
    }
    panic!("Language not supported: {:?}", &self.src);
  }
  
  /// `execute` for a caller that answers someone else (an HTTP request, a websocket message,
  /// a peer, a tool call): casts `args` to the declared parameter types, runs the command,
  /// and never panics. Arguments that do not fit, a failed flow, a failed Rust / Python /
  /// JavaScript command and a panic on the way are all `Err`.
  pub fn run(&self, args: DataObject) -> Result<DataObject, CodeException> {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    match catch_unwind(AssertUnwindSafe(|| {
      if let Err(m) = self.try_cast_params(args.clone()) { return Err(CodeException::command(&m)); }
      self.execute(args)
    })) {
      Ok(r) => r,
      Err(p) => Err(CodeException::command(&crate::rustcmd::panic_message(&*p))),
    }
  }

  /// The response object for a successful run's raw result `o` (what `execute` returned:
  /// `{"a": value}` for a Rust, Python or JavaScript command, the outputs for a flow), by the
  /// command's declared return type:
  /// - FLAT: the returned object IS the response;
  /// - String: `{"msg": value}`;
  /// - anything else: `{"data": value}`;
  /// with `"status": "ok"` added when the response carries no status of its own. A value the
  /// command RETURNED stays where it is: a JSONObject command that returns
  /// `{"status": "err"}` answers `{"status": "ok", "data": {"status": "err"}}`. Only a real
  /// failure (`Err` from `execute` / `run`) is an error response - see `respond`.
  pub fn format_result(&self, o: DataObject) -> DataObject {
    let keys = o.clone().keys();
    let mut d;
    if o.has("status") && o.get_property("status").is_string() && o.get_string("status") == "err" {
      d = o;
    }
    else if self.return_type == "FLAT" {
      if self.lang == "flow" && keys.len() > 1 { d = o; }
      else if o.has("a") { d = o.get_object("a"); }
      else if o.has("data") { d = o.get_object("data"); }
      else if keys.is_empty() { d = o; } // nothing delivered (a flow that terminated before any output)
      else { d = o.get_property(&keys[0]).object(); } // panics if the only value is not an object
    }
    else {
      d = DataObject::new();
      let v;
      if o.has("a") { v = o.get_property("a"); }
      else if o.has("data") { v = o.get_property("data"); }
      else if o.has("msg") { v = o.get_property("msg"); }
      else if keys.is_empty() { v = Data::DNull; }
      else if self.lang == "flow" && keys.len() > 1 { v = Data::DObject(o.data_ref); } // a multi-output flow: the whole result
      else { v = o.get_property(&keys[0]); }
      if self.return_type == "String" { d.set_property("msg", v); } else { d.set_property("data", v); }
    }
    if !d.has("status") { d.put_string("status", "ok"); }
    d
  }

  /// Run the command and answer the one response shape every surface uses (HTTP, websocket,
  /// peer calls, app.exec, tools): `format_result` of the result on success, the failure's
  /// envelope `{"status": "err", "msg", ["flow_error"]}` otherwise. Never panics. The bool is
  /// true when the command FAILED (as opposed to returning something, whatever it says).
  pub fn respond(&self, args: DataObject) -> (DataObject, bool) {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    match self.run(args) {
      Ok(o) => match catch_unwind(AssertUnwindSafe(|| self.format_result(o))) {
        Ok(d) => (d, false),
        Err(p) => (CodeException::command(&format!("{}:{} returned a result that does not fit its return type {}: {}", self.lib, self.name, self.return_type, crate::rustcmd::panic_message(&*p))).to_envelope(), true),
      },
      Err(e) => (e.to_envelope(), true),
    }
  }

  pub fn src(&self) -> Case {
    if let Source::Flow(f) = &self.src { f.duplicate() } else { panic!("Not flow code"); }
  }
}

