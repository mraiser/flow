use ndata::dataobject::DataObject;
use crate::flowlang::http::listen::*;

pub fn execute(o: DataObject) -> DataObject {
    crate::rustcmd::guard(&o, &["stream_id", "msg"], || {
        let arg_0: i64 = o.get_int("stream_id");
        let arg_1: String = o.get_string("msg");
        websocket_write(arg_0, arg_1)
    })
}

pub fn websocket_write(stream_id: i64, msg: String) -> i64 {
// One FIN text frame, written whole under the frame-write lock so it never
// interleaves with another frame - and without holding the socket table.
let mut stream = websocket_stream(stream_id);
if !websocket_send(&mut stream, 1, msg.as_bytes()) { panic!("Websocket write failed"); }
msg.len() as i64

}
