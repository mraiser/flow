use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &[], || {
        list_prompts()
    })
}

pub fn list_prompts() -> DataObject {
let mut out = DataObject::new();
let prompts = DataArray::new();

// Add prompts here

out.put_array("prompts", prompts);
out
}
