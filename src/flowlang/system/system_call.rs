use ndata::dataobject::DataObject;
use std::process::Command;
use std::process::Stdio;
use ndata::dataarray::DataArray;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["command"], || {
        let arg_0: DataArray = o.get_array("command");
        system_call(arg_0)
    })
}

pub fn system_call(command: DataArray) -> DataObject {
let mut out = DataObject::new();

let mut command = command.clone();
let a = command.get_string(0);
command.remove_property(0);

let mut args = Vec::<String>::new();
for arg in command.objects() {
  args.push(arg.string());
}

let cmd = Command::new(&a)
  .args(args)
  .stderr(Stdio::piped())
  .stdout(Stdio::piped())
  .spawn();

if cmd.is_err() {
  let msg = "Unable to execute system call ".to_string()+&a+" "+&command.to_string();
  println!("{}", msg);
  out.put_string("err", &msg);
  out.put_string("status", "err");
}
else {
  let cmd = cmd.unwrap();
  let output = cmd.wait_with_output().unwrap();
  let result = std::str::from_utf8(&output.stdout).unwrap();
  let error = std::str::from_utf8(&output.stderr).unwrap();

  out.put_string("status", "ok");
  out.put_string("out", result);
  out.put_string("err", error);
}

out

}
