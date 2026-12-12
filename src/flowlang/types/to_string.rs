use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: Data = o.get_property("a");
        to_string(arg_0)
    })
}

pub fn to_string(a: Data) -> String {
Data::as_string(a)
}
