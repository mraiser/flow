use ndata::dataobject::DataObject;
use std::io::prelude::*;
use std::net::TcpListener;
use std::thread;
use std::panic;
use std::fs;
use ndata::dataarray::*;
use std::sync::RwLock;
use std::sync::Once;
use std::net::TcpStream;
use ndata::heap::Heap;
use ndata::data::Data;

use crate::command::*;
use crate::datastore::*;
use crate::rfc2822date::*;

use crate::flowlang::http::hex_decode::hex_decode;
use crate::flowlang::system::time::time;
use crate::flowlang::file::mime_type::*;
pub fn execute(o: DataObject) -> DataObject {
    use std::panic;
    for p in ["socket_address", "library", "control", "command"] {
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
        let arg_0: String = o.get_string("socket_address");
        let arg_1: String = o.get_string("library");
        let arg_2: String = o.get_string("control");
        let arg_3: String = o.get_string("command");
        listen(arg_0, arg_1, arg_2, arg_3)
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

pub fn listen(socket_address: String, library: String, control: String, command: String) -> String {
START.call_once(|| {
  //WEBSOCKS.set(RwLock::new(Heap::new()));
  *WEBSOCKS.write().unwrap() = Some(Heap::new());
});

let listener = TcpListener::bind(socket_address).unwrap();
for stream in listener.incoming() {
  let cmd_path = [library.to_owned(), control.to_owned(), command.to_owned()];
  let mut stream = stream.unwrap();
  thread::spawn(move || {
    let remote_addr = stream.peer_addr().unwrap();
    let mut reader = stream.try_clone().unwrap();
    let mut line = match read_line_capped(&mut reader, MAX_REQUEST_LINE) {
      Ok(l) => l,
      Err(_) => { refuse_head(&mut stream, "414 URI Too Long"); return; }
    };
    let mut count = line.len();
    if count > 2 {
      if line.ends_with("\r\n") { line.truncate(count-2); }
      count = match line.find(" ") {
        Some(i) => i,
        None => { refuse_head(&mut stream, "400 Bad Request"); return; }
      };
      let method = (&line[0..count]).to_string();
      line = (&line[count+1..]).to_string();
      count = match line.find(" ") {
        Some(i) => i,
        None => { refuse_head(&mut stream, "400 Bad Request"); return; }
      };
      let protocol = (&line[count+1..]).to_string();
      let path = (&line[0..count]).to_string();

      let mut headers = DataObject::new();
      let mut last = "".to_string();
      let mut header_count = 0usize;
      let mut header_bytes = 0usize;
      loop {
        let line = match read_line_capped(&mut reader, MAX_HEADER_LINE) {
          Ok(l) => l,
          Err(_) => { refuse_head(&mut stream, "431 Request Header Fields Too Large"); return; }
        };
        let mut count = line.len();
        if count <= 2 {
          break;
        }
        // Folded continuation lines count too.
        header_count += 1;
        header_bytes += count;
        if header_count > MAX_HEADER_COUNT || header_bytes > MAX_HEADER_BYTES {
          refuse_head(&mut stream, "431 Request Header Fields Too Large");
          return;
        }
        if !line.starts_with(' ') {
          count = match line.find(":") {
            Some(i) => i,
            None => { refuse_head(&mut stream, "400 Bad Request"); return; }
          };
          let mut key = (&line[0..count]).to_string();
          key = key.to_uppercase();
          let mut val = (&line[count+1..]).to_string();
          val = val.trim().to_string();
          if !headers.has(&key) {
            headers.put_string(&key, &val);
          }
          else {
            let d = headers.get_property(&key);
            if d.is_array() {
              d.array().push_string(&val);
            }
            else {
              let old = d.string();
              let mut v = DataArray::new();
              v.push_string(&old);
              v.push_string(&val);
              headers.put_array(&key, v);
            }
          }
          last = key;
        }
        else {
          if last.is_empty() { refuse_head(&mut stream, "400 Bad Request"); return; }
          let d = headers.get_property(&last);
          if d.is_array(){
            let mut v = d.array();
            let n = v.len() - 1;
            let mut old = v.get_string(n);
            v.remove_property(n);
            old = old + "\r\n" + line.trim_end();
            v.push_string(&old);
          }
          else {
            let mut old = d.string();
            old = old + "\r\n" + line.trim_end();
            headers.put_string(&last, &old);
          }
        }
      }

      let mut querystring = "".to_string();
      let mut params = DataObject::new();

      if method == "POST" {
        // extractPOSTParams
        // The form body is read whole - exactly Content-Length bytes, capped
        // at MAX_FORM_BODY - and parsed from that buffer. The parser never
        // reads the socket, so it cannot run past the declared length, wait
        // on the last value for the client to hang up, or swallow a
        // pipelined next request. No Content-Length means an empty body.
        let max: usize = if headers.has("CONTENT-LENGTH") {
          let d = headers.get_property("CONTENT-LENGTH");
          let n = if d.is_string() { d.string().trim().parse::<usize>().ok() } else { None };
          match n {
            Some(n) => n,
            None => { refuse_head(&mut stream, "400 Bad Request"); return; }
          }
        }
        else { 0 };
        if max > MAX_FORM_BODY {
          refuse_head(&mut stream, "413 Payload Too Large");
          return;
        }

        let ctstr = if headers.has("CONTENT-TYPE") && headers.get_property("CONTENT-TYPE").is_string() { headers.get_string("CONTENT-TYPE") } else { "".to_string() };
        let s = ctstr.to_lowercase();
        if s.starts_with("multipart/") {
          // MULTIPART is not supported by this listener.
          refuse_head(&mut stream, "415 Unsupported Media Type");
          return;
        }
        else if max > 0 {
          let mut body = vec![0u8; max];
          if reader.read_exact(&mut body).is_err() {
            refuse_head(&mut stream, "400 Bad Request");
            return;
          }
          parse_urlencoded(&body, &mut params);
        }
      }
    
      // The WEBSOCKS guard must drop at the end of this block. Bound as
      // `&mut WEBSOCKS.write().unwrap()` it lived to the end of the request:
      // the handler ran under the lock, websocket/websocket_read/
      // websocket_write could never take it, and the decr below deadlocked.
      let stream_id;
      {
        let mut x = WEBSOCKS.write().unwrap_or_else(|e| e.into_inner());
        stream_id = x.as_mut().unwrap().push((stream.try_clone().unwrap(), reader));
      }
      
      let cmd:String;
      if path.contains("?"){
        let i = path.find("?").unwrap();
        cmd = path[0..i].to_string();
        querystring = path[i+1..].to_string();
        let mut oneline = querystring.to_owned();
        let mut oneparam:String;
        while oneline.len() > 0 {
          if oneline.contains("&")  {
            let i = oneline.find("&").unwrap();
            oneparam = oneline[0..i].to_string();
            oneline = oneline[i+1..].to_string();
          }
          else {
            oneparam = oneline;
            oneline = "".to_string();
          }

          if oneparam.contains("=") {
            let i = oneparam.find("=").unwrap();
            let key = oneparam[0..i].to_string();
            let value = oneparam[i+1..].to_string();
            params.put_string(&key, &value);
          }
        }
      }
      else {
        cmd = path;
      }
      let loc = remote_addr.to_string();
      headers.put_string("nn-userlocation", &loc);
      let mut request = DataObject::new();

      // FIXME - Is this necessary?
      if headers.has("ACCEPT-LANGUAGE"){ 
        let lang = headers.get_string("ACCEPT-LANGUAGE");
        request.put_string("language", &lang);
      }
      else {
        request.put_string("language", "*");
      }

      // FIXME - Is this necessary?
      if headers.has("HOST"){ 
        let h = headers.get_string("HOST");
        request.put_string("host", &h);
      }

      // FIXME - Is this necessary?
      if headers.has("REFERER"){ 
        let h = headers.get_string("REFERER");
        request.put_string("referer", &h);
      }

      request.put_string("protocol", &protocol);
      request.put_string("path", &cmd);
      request.put_string("loc", &loc);
      request.put_string("method", &method);
      request.put_string("querystring", &querystring);
      request.put_object("headers", headers.clone());
      request.put_object("params", params);
      request.put_int("timestamp", time());
      request.put_int("stream_id", stream_id as i64);

      // FIXME
  //		CONTAINER.getDefault().fireEvent("HTTP_BEGIN", log);

      // FIXME - implement or remove
      if headers.has("TRANSFER-ENCODING"){
        let trenc = headers.get_string("TRANSFER-ENCODING");
        if trenc.to_uppercase() == "CHUNKED" {
          // CHUNKED
        }
      }

      
      // FIXME - Implement keep-alive
//      let mut ka = "close".to_string();
//      if headers.has("CONNECTION") { ka = headers.get_string("CONNECTION"); }

      // FIXME - origin is never used
//      let mut origin = "null".to_string();
//      if headers.has("ORIGIN") { origin = headers.get_string("ORIGIN"); }

      // FIXME
//			setRequestParameters(params);

      let command = Command::lookup(&cmd_path[0], &cmd_path[1], &cmd_path[2]);
      let mut response = DataObject::new();
      let dataref = response.data_ref;

      let result = panic::catch_unwind(|| {
        let mut p = DataObject::get(dataref);
        let o = match command.execute(request) {
          Ok(o) => o,
          Err(e) => {
            let mut o = DataObject::new();
            o.put_string("body", &e.to_envelope().to_string());
            o.put_int("code", 500);
            o.put_string("mimetype", "application/json");
            o
          }
        };
        p.put_object("a", o);
      });
      
      match result {
        Ok(_x) => (),
        Err(e) => {
          
          let s = match e.downcast::<String>() {
            Ok(panic_msg) => format!("{}", panic_msg),
            Err(_) => "unknown error".to_string()
          };        
          
          let mut o = DataObject::new();
          let s = format!("<html><head><title>500 - Server Error</title></head><body><h2>500</h2>Server Error: {}</body></html>", s);
          o.put_string("body", &s);
          o.put_int("code", 500);
          o.put_string("mimetype", "text/html");
          response.put_object("a", o);
        }
      }

      //unsafe 
      {
        let mut x = WEBSOCKS.write().unwrap_or_else(|e| e.into_inner());
        let x = x.as_mut().unwrap();
        x.decr(stream_id);
      }
        
      if !headers.has("SEC-WEBSOCKET-KEY") {
        let response = response.get_object("a").clone();

        let body:String;
        let mimetype:String;
        let len:i64;
        let code:u16;
        let msg:String;
        let mut headers:DataObject;
        
        let isfile = response.has("file") && response.get_property("file").is_string();
        
        if isfile { body = response.get_string("file"); }
        else if response.has("body") && response.get_property("body").is_string() { body = response.get_string("body"); }
        else { body = "".to_owned(); }

        if response.has("code") && response.get_property("code").is_int() { code = response.get_int("code") as u16; }
        else { code = 200; }

        if response.has("msg") && response.get_property("msg").is_string() { msg = response.get_string("msg"); }
        else { 
          if code < 200 { msg = "INFO".to_string(); }
          else if code < 300 { msg = "OK".to_string(); }
          else if code < 400 { msg = "REDIRECT".to_string(); }
          else if code < 500 { msg = "CLIENT ERROR".to_string(); }
          else { msg = "SERVER ERROR".to_string(); }
        }

        if response.has("headers") && response.get_property("headers").is_object() { headers = response.get_object("headers"); }
        else { headers = DataObject::new(); }

        if response.has("mimetype") && response.get_property("mimetype").is_string() { mimetype = response.get_string("mimetype"); }
        else if headers.has("Content-Type") { mimetype = headers.get_string("Content-Type"); }
        else if isfile { mimetype = mime_type(cmd); }
        else { mimetype = "text/plain".to_string(); }

        if response.has("len") && response.get_property("len").is_int() { len = response.get_int("len"); }
        else if headers.has("Content-Length") { len = headers.get_int("Content-Length"); }
        else if isfile { len = fs::metadata(&body).unwrap().len() as i64; }
        else { len = body.len() as i64; }

        //FIXME
  //		int[] range = extractRange(len, h);
  //		if (range[1] != -1) len = range[1] - range[0] + 1;
  //		String res = range[0] == -1 ? "200 OK" : "206 Partial Content";

        let date = RFC2822Date::now().to_string();

        headers.put_string("Date", &date);
        headers.put_string("Content-Type", &mimetype);
        if len != -1 { headers.put_string("Content-Length", &len.to_string()); }
        // FIXME
  //      if (acceptRanges != null) h.put("Accept-Ranges", acceptRanges);
  //      if (range != null && range[0] != -1) h.put("Content-Range","bytes "+range[0]+"-"+range[1]+"/"+range[2]);
  //      if (expires != -1) h.put("Expires", toHTTPDate(new Date(expires)));

  //      let later = now.add(Duration::weeks(52));
  //      let cookie = "sessionid=".to_string()+&sid+"; Path=/; Expires="+&later.to_rfc2822();
  //      headers.put_string("Set-Cookie", &cookie);

        // FIXME
  //		if (origin != null)
  //		{
  //			String cors = getCORS(name, origin);
  //			if (cors != null)
  //			{
  //				h.put("Access-Control-Allow-Origin", cors);
  //				if (!cors.equals("*")) h.put("Vary", "Origin");
  //			}
  //		}

        let mut reshead = "HTTP/1.1 ".to_string()+&code.to_string()+" "+&msg+"\r\n";
        for (k,v) in headers.objects() {
          reshead = reshead +&k + ": "+&Data::as_string(v)+"\r\n";
        }
        reshead = reshead + "\r\n";
        
        if isfile {
          stream.write(reshead.as_bytes()).unwrap();
          let mut file = fs::File::open(&body).unwrap();
          let chunk_size = 0x4000;
          loop {
            let mut chunk = Vec::with_capacity(chunk_size);
            let n = std::io::Read::by_ref(&mut file).take(chunk_size as u64).read_to_end(&mut chunk).unwrap();
            if n == 0 { break; }
            stream.write(&chunk).unwrap();
            if n < chunk_size { break; }
          }
        }
        else {
          let response = reshead + &body;
          //println!("{}\r\n", &response);
          stream.write(response.as_bytes()).unwrap();
        }
        stream.flush().unwrap();
      }
        // FIXME
  //				clearRequestParameters();

      
    }
    // FIXME
//				CONTAINER.getDefault().fireEvent("HTTP_END", log);

    DataStore::gc();
  });
}
"OK".to_string()
}

static START: Once = Once::new();
pub static WEBSOCKS:RwLock<Option<Heap<(TcpStream, TcpStream)>>> = RwLock::new(None);

// Largest message websocket_read assembles from one frame or a run of
// fragments - the 16 MiB newbound's own listener allows. The length comes
// straight off the wire (up to 2^64), so a frame whose declared length would
// pass the cap is refused with close code 1009 before anything is allocated.
pub const MAX_WEBSOCKET_MESSAGE: usize = 16 * 1024 * 1024;

// Held while one websocket frame is written, so frames from different threads
// (websocket_write callers, websocket_read's pongs) never interleave on the
// wire. Separate from WEBSOCKS: a slow client can hold up other websocket
// writers, but never the listener or the socket table.
static WEBSOCKET_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());

// A handle on websocket stream_id. The WEBSOCKS lock is held only for the
// lookup, and a lock poisoned by an earlier panic is still used.
pub fn websocket_stream(stream_id: i64) -> TcpStream {
  let mut heap = WEBSOCKS.write().unwrap_or_else(|e| e.into_inner());
  let heap = heap.as_mut().expect("HTTP listener not started");
  heap.get(stream_id as usize).0.try_clone().expect("Websocket stream unavailable")
}

// Write one FIN frame (opcode + unmasked payload) whole. False if the socket failed.
pub fn websocket_send(stream: &mut TcpStream, opcode: u8, payload: &[u8]) -> bool {
  let n = payload.len();
  let mut frame: Vec<u8> = Vec::with_capacity(n + 10);
  frame.push(0x80 | (opcode & 0x0f));
  if n < 126 { frame.push(n as u8); }
  else if n < 65536 { frame.push(126); frame.extend_from_slice(&(n as u16).to_be_bytes()); }
  else { frame.push(127); frame.extend_from_slice(&(n as u64).to_be_bytes()); }
  frame.extend_from_slice(payload);
  let _guard = WEBSOCKET_WRITE.lock().unwrap_or_else(|e| e.into_inner());
  stream.write_all(&frame).is_ok() && stream.flush().is_ok()
}

// Send a close frame with status code (1002 protocol error, 1009 too big) and drop the connection.
pub fn websocket_fail(stream: &mut TcpStream, code: u16) {
  let _ = websocket_send(stream, 8, &code.to_be_bytes());
  let _ = stream.shutdown(std::net::Shutdown::Both);
}

// Caps on the request head, which is read before anything else.
pub const MAX_REQUEST_LINE: usize = 1024 * 1024;
pub const MAX_HEADER_LINE: usize = 16 * 1024;
pub const MAX_HEADER_COUNT: usize = 100;
pub const MAX_HEADER_BYTES: usize = 128 * 1024;
// Cap on a buffered form (urlencoded) body.
pub const MAX_FORM_BODY: usize = 64 * 1024 * 1024;

// Read one CRLF-terminated line, line ending included. Err once `limit`
// bytes have been read without the line ending. Bytes map to chars one to
// one, so a non-UTF-8 byte cannot panic the reader.
fn read_line_capped<R: Read>(reader: &mut R, limit: usize) -> Result<String, ()> {
  let mut buf = [0];
  let mut line: String = "".to_string();
  let mut n = 0usize;
  loop {
    if n >= limit { return Err(()); }
    if reader.read_exact(&mut buf).is_err() { break; }
    n += 1;
    line.push(buf[0] as char);
    if buf[0] == b'\r' {
      if reader.read_exact(&mut buf).is_err() { break; }
      n += 1;
      line.push(buf[0] as char);
      if buf[0] == b'\n' {
        break;
      }
    }
  }
  Ok(line)
}

// Answer a request whose head or body was refused; the connection then closes.
fn refuse_head(stream: &mut TcpStream, status: &str) {
  let reply = format!("HTTP/1.1 {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", status);
  let _ = stream.write_all(reply.as_bytes());
  let _ = stream.flush();
}

// Parse an application/x-www-form-urlencoded body into params. '+' is a
// space and %XX escapes are decoded; a pair without '=' has an empty value.
fn parse_urlencoded(body: &[u8], params: &mut DataObject) {
  for pair in body.split(|b| *b == b'&') {
    if pair.is_empty() { continue; }
    let (k, v) = match pair.iter().position(|b| *b == b'=') {
      Some(i) => (&pair[..i], &pair[i+1..]),
      None => (pair, &pair[pair.len()..]),
    };
    let key = hex_decode(String::from_utf8_lossy(k).replace("+", " "));
    let value = hex_decode(String::from_utf8_lossy(v).replace("+", " "));
    params.put_string(&key, &value);
  }

}
