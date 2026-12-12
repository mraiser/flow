use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: bool = o.get_boolean("a");
        let arg_1: bool = o.get_boolean("b");
        or(arg_0, arg_1)
    })
}

pub fn or(a: bool, b: bool) -> bool {
a || b
}
