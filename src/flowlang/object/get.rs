use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: Data = o.get_property("a");
        let arg_1: Data = o.get_property("b");
        get(arg_0, arg_1)
    })
}

pub fn get(a: Data, b: Data) -> Data {
if a.is_object(){
  return a.object().get_property(&b.string());
}
else if a.is_array() {
  return a.array().get_property(b.int() as usize);
}
else {
  panic!("The get operation is not supported for this type ({:?})", a);
}
}
