use ndata::dataobject::DataObject;
use std::fs;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["path"], || {
        let arg_0: String = o.get_string("path");
        read_all_string(arg_0)
    })
}

pub fn read_all_string(path: String) -> String {
fs::read_to_string(&path).unwrap()
}
