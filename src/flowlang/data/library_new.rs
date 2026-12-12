use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use std::fs;


use crate::datastore::*;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["lib", "readers", "writers"], || {
        let arg_0: String = o.get_string("lib");
        let arg_1: DataArray = o.get_array("readers");
        let arg_2: DataArray = o.get_array("writers");
        library_new(arg_0, arg_1, arg_2)
    })
}

pub fn library_new(lib: String, readers: DataArray, writers: DataArray) -> i64 {
let store = DataStore::new();
let mut path = store.root.join(lib);
if !path.exists() { let _ = fs::create_dir_all(&path).unwrap(); }

let mut meta = DataObject::new();
meta.put_string("username", "system");
meta.put_array("readers", readers);
meta.put_array("writers", writers);

path = path.join("meta.json");
fs::write(path, meta.to_string()).expect("Unable to write file");

// FIXME
// fireEvent("newdb", meta);

1

}
