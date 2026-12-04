// One FIN text frame, written whole under the frame-write lock so it never
// interleaves with another frame - and without holding the socket table.
let mut stream = websocket_stream(stream_id);
if !websocket_send(&mut stream, 1, msg.as_bytes()) { panic!("Websocket write failed"); }
msg.len() as i64
