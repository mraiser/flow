use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: String = o.get_string("a");
        let arg_1: String = o.get_string("b");
        starts_with(arg_0, arg_1)
    })
}

pub fn starts_with(a: String, b: String) -> bool {
a.starts_with(&b)
}
