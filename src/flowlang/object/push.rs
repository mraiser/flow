use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: DataArray = o.get_array("a");
        let arg_1: Data = o.get_property("b");
        push(arg_0, arg_1)
    })
}

pub fn push(a: DataArray, b: Data) -> DataArray {
a.clone().push_property(b);
a
}
