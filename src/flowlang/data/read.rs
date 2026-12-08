use ndata::dataobject::DataObject;
use crate::datastore::*;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["lib", "id"], || {
        let arg_0: String = o.get_string("lib");
        let arg_1: String = o.get_string("id");
        read(arg_0, arg_1)
    })
}

pub fn read(lib: String, id: String) -> DataObject {
let store = DataStore::new();
store.get_data(&lib, &id)
}
