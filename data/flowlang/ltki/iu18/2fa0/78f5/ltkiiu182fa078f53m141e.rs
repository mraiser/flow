let mut file = File::create(path).unwrap();
for (k,v) in data.objects() {
  // One pair per line: a line break inside a key or value would start a new
  // line, which read_properties takes as another pair. Each becomes a space.
  let k = k.replace(&['\n', '\r'][..], " ");
  let v = Data::as_string(v).replace(&['\n', '\r'][..], " ");
  let s = format!("{}={}\n",k,v);
  file.write_all(s.as_bytes()).unwrap();
}
"OK".to_string()