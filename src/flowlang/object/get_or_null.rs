use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: Data = o.get_property("a");
        let arg_1: Data = o.get_property("b");
        get_or_null(arg_0, arg_1)
    })
}

pub fn get_or_null(a: Data, b: Data) -> Data {
if a.is_object(){
  let a = a.object();
  let b = b.string();
  if a.has(&b) {
    return a.get_property(&b);
  }
  return Data::DNull;
}
else if a.is_array() {
  let a = a.array();
  let b = b.int() as usize;
  if b < a.len() {
    return a.get_property(b);
  }
  return Data::DNull;
}
panic!("The get operation is not supported for this type ({:?})", a);
}
