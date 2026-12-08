use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b"], || {
        let arg_0: String = o.get_string("a");
        let arg_1: i64 = o.get_int("b");
        right(arg_0, arg_1)
    })
}

pub fn right(a: String, b: i64) -> String {
let b = b as usize;
let b = a.len() - b;
a[b..].to_string()
}
