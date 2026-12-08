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
for (k,v) in data.objects() {
  let s = format!("{}={}\n",k,Data::as_string(v));
  file.write_all(s.as_bytes()).unwrap();
}
"OK".to_string()
}
