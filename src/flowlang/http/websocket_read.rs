use ndata::dataobject::DataObject;
use crate::flowlang::http::listen::*;
use std::io::Read;

pub fn execute(o: DataObject) -> DataObject {
    use std::panic;
    for p in ["stream_id"] {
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
        websocket_read(arg_0)
    }));
    match ax {
        Ok(ax) => {
            let mut result_obj = DataObject::new();
    result_obj.put_string("a", &ax);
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

pub fn websocket_read(stream_id: i64) -> String {
// Read one whole message - a text or binary frame and any continuation
// frames - and return it as text. Control frames are handled here and never
// become part of the message: a ping is answered with a pong, a pong is
// ignored, a close is answered and ends the read. Panics "Websocket closed"
// when the client closes or the socket fails, and closes the connection and
// panics on a protocol error (close code 1002) or a message that would pass
// MAX_WEBSOCKET_MESSAGE (1009). A frame's declared length is checked before
// anything is allocated, and its payload is read as it arrives.
let mut reader = websocket_stream(stream_id);

let mut msgopcode: u8 = 0; // opcode of the message being assembled; 0 = none yet
let mut msg: Vec<u8> = Vec::new();

loop {
  let mut head = [0u8; 2];
  if reader.read_exact(&mut head).is_err() { panic!("Websocket closed"); }
  let fin = head[0] & 0x80 != 0;
  let opcode = head[0] & 0x0f;
  if head[0] & 0x70 != 0 {
    websocket_fail(&mut reader, 1002);
    panic!("Websocket failed - reserved bits set");
  }
  if head[1] & 0x80 == 0 {
    websocket_fail(&mut reader, 1002);
    panic!("Websocket failed - Mask required");
  }

  let mut len = (head[1] & 0x7f) as u64;
  if len == 126 {
    let mut b = [0u8; 2];
    if reader.read_exact(&mut b).is_err() { panic!("Websocket closed"); }
    len = u16::from_be_bytes(b) as u64;
  }
  else if len == 127 {
    let mut b = [0u8; 8];
    if reader.read_exact(&mut b).is_err() { panic!("Websocket closed"); }
    len = u64::from_be_bytes(b);
  }

  let control = opcode >= 8;
  if control {
    // RFC 6455 5.5: control frames are never fragmented and carry at most 125 bytes.
    if !fin || len > 125 {
      websocket_fail(&mut reader, 1002);
      panic!("Websocket failed - invalid control frame");
    }
  }
  else if len > (MAX_WEBSOCKET_MESSAGE - msg.len()) as u64 {
    websocket_fail(&mut reader, 1009);
    panic!("Websocket message too long ({} + {} bytes, limit {})", msg.len(), len, MAX_WEBSOCKET_MESSAGE);
  }

  let mut maskkey = [0u8; 4];
  if reader.read_exact(&mut maskkey).is_err() { panic!("Websocket closed"); }

  let mut payload: Vec<u8> = Vec::new();
  match (&mut reader).take(len).read_to_end(&mut payload) {
    Ok(n) if n as u64 == len => (),
    _ => panic!("Websocket closed"),
  }
  for (i, b) in payload.iter_mut().enumerate() { *b ^= maskkey[i % 4]; }

  match opcode {
    0 => {
      if msgopcode == 0 {
        websocket_fail(&mut reader, 1002);
        panic!("Websocket failed - continuation frame without a message");
      }
      msg.extend_from_slice(&payload);
    }
    1 | 2 => {
      if msgopcode != 0 {
        websocket_fail(&mut reader, 1002);
        panic!("Websocket failed - new message inside a fragmented one");
      }
      msgopcode = opcode;
      msg.extend_from_slice(&payload);
    }
    8 => {
      // Answer the close with its status code, then drop the connection.
      let code = if payload.len() >= 2 { &payload[..2] } else { &payload[..0] };
      let _ = websocket_send(&mut reader, 8, code);
      let _ = reader.shutdown(std::net::Shutdown::Both);
      panic!("Websocket closed");
    }
    9 => { let _ = websocket_send(&mut reader, 10, &payload); }
    10 => (),
    _ => {
      websocket_fail(&mut reader, 1002);
      panic!("Websocket failed - unknown opcode {}", opcode);
    }
  }

  if fin && !control { break; }
}

// Binary messages come back as text too, as before; bytes that are not
// UTF-8 become U+FFFD instead of panicking.
String::from_utf8_lossy(&msg).into_owned()

}
