use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: Data = o.get_property("a");
        length(arg_0)
    })
}

pub fn length(a: Data) -> i64 {
if a.is_string() { return a.string().len() as i64; }
else {
  return a.array().len() as i64
}
}
