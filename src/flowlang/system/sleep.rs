use ndata::dataobject::DataObject;
use std::thread;
use std::time::Duration;
pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["millis"], || {
        let arg_0: i64 = o.get_int("millis");
        sleep(arg_0)
    })
}

pub fn sleep(millis: i64) -> String {
let dur = Duration::from_millis(millis as u64);
thread::sleep(dur);
"OK".to_string()
}
