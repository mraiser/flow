use ndata::dataobject::DataObject;
use std::fs::File;
use std::io;
use std::io::BufRead;
pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["path"], || {
        let arg_0: String = o.get_string("path");
        read_properties(arg_0)
    })
}

pub fn read_properties(path: String) -> DataObject {
let mut o = DataObject::new();
let file = File::open(path).unwrap();
let lines = io::BufReader::new(file).lines();
for line in lines {
  if let Ok(oneline) = line {
    if !oneline.starts_with("#") {
      let oneline = str::replace(&oneline, "\\!", "!");
      let pair: Vec<_> = oneline.splitn(2, "=").collect();
      if pair.len() > 1 {
        o.put_string(&pair[0], &pair[1]);
      }
    }
  }
}
o

}
