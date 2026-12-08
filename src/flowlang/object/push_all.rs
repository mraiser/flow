use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: DataArray = o.get_array("a");
        let arg_1: DataArray = o.get_array("b");
        push_all(arg_0, arg_1)
    })
}

pub fn push_all(a: DataArray, b: DataArray) -> DataArray {
a.clone().join(b);
a
}
