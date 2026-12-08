use ndata::dataobject::DataObject;
use crate::datastore::*;
use std::path::Path;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["lib"], || {
        let arg_0: String = o.get_string("lib");
        library_exists(arg_0)
    })
}

pub fn library_exists(lib: String) -> bool {
let store = DataStore::new();
let path = store.get_data_file(&lib, "tasklists");
Path::new(&path).parent().unwrap().exists()
}
