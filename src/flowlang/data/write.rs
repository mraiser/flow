use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use crate::datastore::*;
use crate::flowlang::system::time::time;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["lib", "id", "data", "readers", "writers"], || {
        let arg_0: String = o.get_string("lib");
        let arg_1: String = o.get_string("id");
        let arg_2: DataObject = o.get_object("data");
        let arg_3: DataArray = o.get_array("readers");
        let arg_4: DataArray = o.get_array("writers");
        write(arg_0, arg_1, arg_2, arg_3, arg_4)
    })
}

pub fn write(lib: String, id: String, data: DataObject, readers: DataArray, writers: DataArray) -> DataObject {
let store = DataStore::new();
let mut o = DataObject::new();
o.put_string("id", &id);
o.put_object("data", data);
o.put_string("username", "system");
o.put_int("time", time());  
o.put_array("readers", readers);
o.put_array("writers", writers);
store.set_data(&lib, &id, o.clone());
o

}
