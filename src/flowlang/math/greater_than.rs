use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: Data = o.get_property("a");
        let arg_1: Data = o.get_property("b");
        greater_than(arg_0, arg_1)
    })
}

pub fn greater_than(a: Data, b: Data) -> bool {
if a.is_number() && b.is_number() {
  if a.is_float() {
    if b.is_float() {
      return a.float() > b.float();
    }
    return a.float() > (b.int() as f64);
  }
  if b.is_int() {
    return a.int() > b.int();
  }
  return (a.int() as f64) > b.float();
}
a.string().cmp(&b.string()).is_gt()
}
