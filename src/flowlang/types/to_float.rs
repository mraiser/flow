use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: Data = o.get_property("a");
        to_float(arg_0)
    })
}

pub fn to_float(a: Data) -> f64 {
let s = Data::as_string(a);
s.parse::<f64>().unwrap()
}
