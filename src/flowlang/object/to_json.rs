use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: DataObject = o.get_object("a");
        to_json(arg_0)
    })
}

pub fn to_json(a: DataObject) -> String {
a.to_string()

}
