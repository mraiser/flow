use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: Data = o.get_property("a");
        let arg_1: Data = o.get_property("b");
        index_of(arg_0, arg_1)
    })
}

pub fn index_of(a: Data, b: Data) -> i64 {
if a.is_array() {
  let a = a.array();
  let mut i = 0;
  let n = a.len();
  while i<n {
    let d = a.get_property(i);
    if Data::equals(d,b.clone()) { return i as i64; }
    i = i + 1;
  }
}
else {
  let a = a.string();
  let i = a.find(&b.string());
  if i.is_some() { return i.unwrap() as i64; }
}
-1

}
