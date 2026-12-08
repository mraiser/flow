use ndata::dataobject::DataObject;
use std::fs::metadata;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["path"], || {
        let arg_0: String = o.get_string("path");
        is_dir(arg_0)
    })
}

pub fn is_dir(path: String) -> bool {
let md = metadata(&path).unwrap();
md.is_dir()
}
