use ndata::dataobject::DataObject;
use std::thread;

use crate::command::Command;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["lib", "ctl", "cmd", "params"], || {
        let arg_0: String = o.get_string("lib");
        let arg_1: String = o.get_string("ctl");
        let arg_2: String = o.get_string("cmd");
        let arg_3: DataObject = o.get_object("params");
        thread(arg_0, arg_1, arg_2, arg_3)
    })
}

pub fn thread(lib: String, ctl: String, cmd: String, params: DataObject) -> i64 {
thread::spawn(move || {
  let cmd = Command::lookup(&lib, &ctl, &cmd);
  if let Err(e) = cmd.execute(params) { eprintln!("{}:{} (in a thread) {}", cmd.lib, cmd.name, e); }
});
1
}
