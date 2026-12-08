use ndata::dataobject::DataObject;
use crate::datastore::*;
use std::path::Path;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["lib", "id"], || {
        let arg_0: String = o.get_string("lib");
        let arg_1: String = o.get_string("id");
        exists(arg_0, arg_1)
    })
}

pub fn exists(lib: String, id: String) -> bool {
let store = DataStore::new();
let path = store.get_data_file(&lib, &id);
Path::new(&path).exists()
}
