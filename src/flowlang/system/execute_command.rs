use ndata::dataobject::DataObject;
use crate::command::*;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["lib", "ctl", "cmd", "params"], || {
        let arg_0: String = o.get_string("lib");
        let arg_1: String = o.get_string("ctl");
        let arg_2: String = o.get_string("cmd");
        let arg_3: DataObject = o.get_object("params");
        execute_command(arg_0, arg_1, arg_2, arg_3)
    })
}

pub fn execute_command(lib: String, ctl: String, cmd: String, params: DataObject) -> DataObject {
let cmd = Command::lookup(&lib, &ctl, &cmd);
let ret = cmd.return_type.to_owned();
let o = match cmd.execute(params) { Ok(o) => o, Err(e) => panic!("{}", e) };

if ret == "FLAT" { return o; }

let key;
if o.has("data") { key = "data".to_string(); }
else if o.has("msg") { key = "msg".to_string(); }
else if o.has("a") { key = "a".to_string(); }
else {
  let params = o.clone().keys();
  if params.len() == 0 { 
    return o; 
  }
  key = params[0].to_owned();
}
let val = o.get_property(&key);
let mut o = DataObject::new();
if ret == "String" { o.set_property("msg", val); }
else { o.set_property("data", val); }
o.put_string("status", "ok");
o

}
