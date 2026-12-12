use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: Data = o.get_property("a");
        stdout(arg_0)
    })
}

pub fn stdout(a: Data) -> i64 {
println!("{}",Data::as_string(a));
1
}
