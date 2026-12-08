use ndata::dataobject::DataObject;
use std::path::Path;
pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["path"], || {
        let arg_0: String = o.get_string("path");
        exists(arg_0)
    })
}

pub fn exists(path: String) -> bool {
Path::new(&path).exists()
}
