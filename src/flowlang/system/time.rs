use ndata::dataobject::DataObject;
use std::time::UNIX_EPOCH;
use std::time::SystemTime;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &[], || {
        time()
    })
}

pub fn time() -> i64 {
SystemTime::now().duration_since(UNIX_EPOCH).expect("error").as_millis().try_into().unwrap()
}
