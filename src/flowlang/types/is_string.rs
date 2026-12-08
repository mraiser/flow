use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: Data = o.get_property("a");
        is_string(arg_0)
    })
}

pub fn is_string(a: Data) -> bool {
a.is_string()
}
