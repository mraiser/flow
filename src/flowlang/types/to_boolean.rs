use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: Data = o.get_property("a");
        to_boolean(arg_0)
    })
}

pub fn to_boolean(a: Data) -> bool {
let s = Data::as_string(a);
s.parse::<bool>().unwrap()
}
