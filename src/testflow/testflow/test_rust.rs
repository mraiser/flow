use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: String = o.get_string("a");
        test_rust(arg_0)
    })
}

pub fn test_rust(a: String) -> String {
"Hello ".to_string()+&a+" from rust"
}
