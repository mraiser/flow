use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: DataObject = o.get_object("a");
        keys(arg_0)
    })
}

pub fn keys(a: DataObject) -> DataArray {
let mut ja = DataArray::new();
for key in a.keys() {
  ja.push_string(&key);
}
ja
}
