use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a", "b", "c"], || {
        let arg_0: String = o.get_string("a");
        let arg_1: i64 = o.get_int("b");
        let arg_2: i64 = o.get_int("c");
        substring(arg_0, arg_1, arg_2)
    })
}

pub fn substring(a: String, b: i64, c: i64) -> String {
let b = b as usize;
let c = c as usize;
a[b..c].to_string()
}
