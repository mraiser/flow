use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: DataObject = o.get_object("a");
        let arg_1: String = o.get_string("b");
        has(arg_0, arg_1)
    })
}

pub fn has(a: DataObject, b: String) -> bool {
a.has(&b)
}
