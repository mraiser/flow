use ndata::dataobject::DataObject;
use crate::flowlang::http::listen::*;

pub fn execute(o: DataObject) -> DataObject {
    use std::panic;
    for p in ["stream_id", "msg"] {
        if !o.has(p) {
            let mut e = DataObject::new();
            e.put_string("status", "err");
            e.put_string("msg", &format!("missing required parameter: {}", p));
            let mut result_obj = DataObject::new();
            result_obj.put_object("a", e);
            return result_obj;
        }
    }
    let ax = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        let arg_0: i64 = o.get_int("stream_id");
        let arg_1: String = o.get_string("msg");
        websocket_write(arg_0, arg_1)
    }));
    match ax {
        Ok(ax) => {
            let mut result_obj = DataObject::new();
    result_obj.put_int("a", ax);
            result_obj
        }
        Err(err) => {
            let mut err_obj = DataObject::new();
            err_obj.put_string("status", "err");

            let msg = if let Some(s) = err.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = err.downcast_ref::<String>() {
                s.clone()
            } else {
                "Unknown panic occurred".to_string()
            };

            err_obj.put_string("msg", &msg);
            // Wrapped in the same `a` envelope a successful return uses.
            // Unwrapped, callers that unpack the envelope (newbound's
            // format_result, for one) report an opaque 500 — "Not an object:
            // DString(\"err\")" — instead of this message.
            let mut result_obj = DataObject::new();
            result_obj.put_object("a", err_obj);
            result_obj
        }
    }
}

pub fn websocket_write(stream_id: i64, msg: String) -> i64 {
// One FIN text frame, written whole under the frame-write lock so it never
// interleaves with another frame - and without holding the socket table.
let mut stream = websocket_stream(stream_id);
if !websocket_send(&mut stream, 1, msg.as_bytes()) { panic!("Websocket write failed"); }
msg.len() as i64

}
