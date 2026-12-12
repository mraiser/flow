use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: Data = o.get_property("a");
        let arg_1: Data = o.get_property("b");
        equals(arg_0, arg_1)
    })
}

pub fn equals(a: Data, b: Data) -> bool {
Data::equals(a, b)
}
