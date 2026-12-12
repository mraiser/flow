use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &[], || {
        list_resources()
    })
}

pub fn list_resources() -> DataObject {
let mut out = DataObject::new();
let resources = DataArray::new();

// Add resources here

out.put_array("resources", resources);
out
}
