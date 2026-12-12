use ndata::dataobject::DataObject;
use crate::datastore::*;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &[], || {
        root()
    })
}

pub fn root() -> String {
let store = DataStore::new();
store.root.canonicalize().unwrap().to_str().unwrap().to_string()

}
