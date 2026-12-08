use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use std::fs;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["path"], || {
        let arg_0: String = o.get_string("path");
        list(arg_0)
    })
}

pub fn list(path: String) -> DataArray {
let mut a = DataArray::new();

for file in fs::read_dir(&path).unwrap() {
  let name = file.unwrap().file_name();
  a.push_string(&name.into_string().unwrap());
}

a
}
