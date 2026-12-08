use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use std::fs;

use crate::flowlang::system::execute_command::*;
pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["path", "recursive", "lib", "ctl", "cmd"], || {
        let arg_0: String = o.get_string("path");
        let arg_1: bool = o.get_boolean("recursive");
        let arg_2: String = o.get_string("lib");
        let arg_3: String = o.get_string("ctl");
        let arg_4: String = o.get_string("cmd");
        visit(arg_0, arg_1, arg_2, arg_3, arg_4)
    })
}

pub fn visit(path: String, recursive: bool, lib: String, ctl: String, cmd: String) -> DataArray {
let mut a = DataArray::new();

for file in fs::read_dir(&path).unwrap() {
  let path = file.unwrap().path();
  let name = &path.display().to_string();
  let mut args = DataObject::new();
  args.put_string("path", &name);
  let o = execute_command(lib.to_owned(), ctl.to_owned(), cmd.to_owned(), args);
  if o.has("a") {
    a.push_property(o.get_property("a"));
  }
  
  if recursive && path.is_dir() {
    let a2 = visit(name.to_string(), recursive, lib.to_owned(), ctl.to_owned(), cmd.to_owned());
    a.join(a2);
  }
}

a
}
