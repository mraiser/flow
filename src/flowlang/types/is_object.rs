use ndata::dataobject::DataObject;
use ndata::data::Data;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: Data = o.get_property("a");
        is_object(arg_0)
    })
}

pub fn is_object(a: Data) -> bool {
a.is_object()
}
