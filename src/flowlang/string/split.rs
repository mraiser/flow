use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: String = o.get_string("a");
        let arg_1: String = o.get_string("b");
        split(arg_0, arg_1)
    })
}

pub fn split(a: String, b: String) -> DataArray {
let sa = a.split(&b);
let mut ja = DataArray::new();
for i in sa {
  ja.push_string(&i);
}
ja
}
