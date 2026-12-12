use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: Data = o.get_property("a");
        let arg_1: Data = o.get_property("b");
        plus(arg_0, arg_1)
    })
}

pub fn plus(a: Data, b: Data) -> Data {
if a.is_number() && b.is_number() {
  if a.is_float() || b.is_float() { 
    let c = a.float() + b.float();
    return Data::DFloat(c); 
  }
  else {
    let c = a.int() + b.int();
    return Data::DInt(c);
  }
}  
else {
  let c = Data::as_string(a)+&Data::as_string(b);
  return Data::DString(c.to_owned());
}

}
