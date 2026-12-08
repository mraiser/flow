use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: String = o.get_string("a");
        object_from_json(arg_0)
    })
}

pub fn object_from_json(a: String) -> DataObject {
DataObject::from_string(&a)

}
