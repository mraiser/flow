use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["a"], || {
        let arg_0: String = o.get_string("a");
        array_from_json(arg_0)
    })
}

pub fn array_from_json(a: String) -> DataArray {
DataArray::from_string(&a)

}
