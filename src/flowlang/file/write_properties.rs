use ndata::dataobject::DataObject;
use std::fs::File;
use std::io::Write;
use ndata::data::Data;
pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["path", "data"], || {
        let arg_0: String = o.get_string("path");
        let arg_1: DataObject = o.get_object("data");
        write_properties(arg_0, arg_1)
    })
}

pub fn write_properties(path: String, data: DataObject) -> String {
let mut file = File::create(path).unwrap();
// A DataObject yields its pairs in hash-map order, which differs from write to
// write. The lines are written in sorted key order, so the same content always
// gives the same file, byte for byte.
let mut pairs: Vec<(String, String)> = Vec::new();
for (k,v) in data.objects() {
  // One pair per line: a line break inside a key or value would start a new
  // line, which read_properties takes as another pair. Each becomes a space.
  let k = k.replace(&['\n', '\r'][..], " ");
  let v = Data::as_string(v).replace(&['\n', '\r'][..], " ");
  pairs.push((k, v));
}
pairs.sort();
for (k,v) in pairs {
  let s = format!("{}={}\n",k,v);
  file.write_all(s.as_bytes()).unwrap();
}
"OK".to_string()
}
