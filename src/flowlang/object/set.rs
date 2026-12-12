use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["object", "key", "value"], || {
        let arg_0: DataObject = o.get_object("object");
        let arg_1: String = o.get_string("key");
        let arg_2: Data = o.get_property("value");
        set(arg_0, arg_1, arg_2)
    })
}

pub fn set(object: DataObject, key: String, value: Data) -> DataObject {
object.clone().set_property(&key, value);
object
}
