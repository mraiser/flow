use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: Data = o.get_property("a");
        let arg_1: Data = o.get_property("b");
        remove(arg_0, arg_1)
    })
}

pub fn remove(a: Data, b: Data) -> Data {
if a.is_array() {
  let mut aa = a.array();
  let b = b.int() as usize;
  aa.remove_property(b)
}
else {
  let mut aa = a.object();
  let b = b.string();
  aa.remove_property(&b);
}
a
}
