use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: String = o.get_string("a");
        trim(arg_0)
    })
}

pub fn trim(a: String) -> String {
a.trim().to_string()
}
